//! Embedding API: load the engine once, check many texts, and serialise the
//! matches in LanguageTool's JSON shape.
//!
//! This is what a host application uses (a server sidecar through
//! `grammaria serve`, or a Rust program linking the crate directly), as
//! opposed to the one-shot CLI in `main.rs`.

use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};

use crate::engine::rule::SuggestionMeta;

use crate::engine::pipeline::{load_french, French};
use crate::engine::token::Sentence;
use crate::notions::Notions;

/// Unit of the `offset`/`length` fields in the JSON output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffsetUnit {
    /// UTF-8 bytes, as Rust strings are indexed.
    Bytes,
    /// UTF-16 code units, as LanguageTool (Java) and JavaScript strings count.
    Utf16,
}

/// A problem found in a text.
#[derive(Clone, Debug)]
pub struct Match {
    /// Rule id (`ACCORD_SUJET_VERBE`), its number in the rule group, and
    /// both together (`ACCORD_SUJET_VERBE[3]`).
    pub rule_id: String,
    pub sub_id: Option<String>,
    pub full_rule_id: String,
    /// The rule's name, as its author described it.
    pub description: String,
    pub message: String,
    pub short_message: String,
    /// Proposed corrections, best first.
    pub suggestions: Vec<String>,
    /// Position in the text, in UTF-8 bytes.
    pub offset: usize,
    pub length: usize,
    pub category_id: String,
    pub category_name: String,
    /// `misspelling`, `grammar`, `typographical`, `style`, `uncategorized`...
    pub issue_type: String,
    /// The rule comes from a style rule file.
    pub is_style: bool,
    pub source_file: String,
    pub url: Option<String>,
    /// The sentence the problem is in.
    pub sentence: String,
    /// Pedagogical notion of the rule (`notions.tsv`); empty without a table.
    pub notion: String,
    /// `Rule.estimateContextForSureMatch`: how many tokens after the match
    /// are needed to be sure (`-1`: only a sentence end will do).
    pub context_for_sure_match: i32,
    /// The rule is off until the user enables it (`default="temp_off"`).
    pub temp_off: bool,
    /// `RuleMatch.getType().toString()`: `Other`, `Hint` or `UnknownWord`.
    pub type_name: &'static str,
    /// The rule's tags (`picky`, ...); reported in the API's `rule.tags`.
    pub tags: Vec<String>,
    /// Per-suggestion metadata, same length as `suggestions`: the rule-set
    /// description and whether the suggestion is curated.
    pub suggestion_meta: Vec<SuggestionMeta>,
}

/// A loaded checker: dictionaries, disambiguation and rules, for one
/// language.
pub struct Engine {
    backend: Backend,
    notions: Notions,
    /// `ShortDescriptionProvider`: the `<lang>/word_definitions.txt` table
    /// (word → short description) added to the suggestions of every match.
    definitions: HashMap<String, String>,
}

enum Backend {
    English(crate::engine::pipeline_en::English),
    French(French),
}

impl Backend {
    fn check_with_sentences(
        &self,
        text: &str,
        picky: bool,
    ) -> (Vec<Sentence>, Vec<crate::engine::checker::Found>) {
        match self {
            Backend::English(en) => en.check_with_sentences_level(text, picky),
            Backend::French(fr) => fr.check_with_sentences_level(text, picky),
        }
    }

    fn analyzer(&self) -> &std::sync::Arc<crate::engine::analysis::Analyzer> {
        match self {
            Backend::English(en) => &en.analyzer,
            Backend::French(fr) => &fr.analyzer,
        }
    }

    fn checker(&self) -> &crate::engine::checker::Checker {
        match self {
            Backend::English(en) => &en.checker,
            Backend::French(fr) => &fr.checker,
        }
    }
}

/// The language an [`Engine`] was loaded for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    English,
    French,
}

impl Language {
    /// The code the API reports (`en`, `fr`).
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
        }
    }

    /// LanguageTool's display name.
    pub fn name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::French => "French",
        }
    }
}

/// `ShortDescriptionProvider.init`: the tab-separated `word_definitions.txt`
/// next to the rule files; an unreadable or missing table is no table.
fn load_definitions(dir: &Path) -> HashMap<String, String> {
    let Ok(lines) = std::fs::read_to_string(dir.join("word_definitions.txt")) else {
        return HashMap::new();
    };
    lines
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| l.split_once('\t'))
        .map(|(word, def)| (word.to_string(), def.to_string()))
        .collect()
}

/// The directory of LanguageTool's French resources inside a data directory:
/// `DIR/lt` (with this project's own rules in `DIR/grammaria`), or `DIR`
/// itself when it holds the files directly.
pub fn resource_dir(dir: &Path) -> PathBuf {
    let lt = dir.join("lt");
    if lt.join("grammar.xml").exists() {
        lt
    } else {
        dir.to_path_buf()
    }
}

impl Engine {
    /// Load the engine from a data directory, detecting the language: a
    /// directory holding `english.dict` (LanguageTool's English resources,
    /// `en-US/` variants included) loads English, otherwise `lt/` — or the
    /// directory itself — holds LanguageTool's French resources
    /// (`french.dict`, `grammar.xml`, `disambiguation.xml`, ...) and
    /// `grammaria/` this project's own rule files.
    pub fn load(dir: &Path) -> std::io::Result<Engine> {
        if resource_dir(dir).join("english.dict").exists() {
            Engine::english(dir)
        } else {
            Engine::french(dir)
        }
    }

    /// Load the English engine from LanguageTool's resource directory
    /// (`english.dict`, `grammar.xml`, `en-US/grammar.xml`, ...).
    pub fn english(dir: &Path) -> std::io::Result<Engine> {
        let lt = resource_dir(dir);
        let own = lt.parent().map(|p| p.join("grammaria"));
        Ok(Engine {
            backend: Backend::English(crate::engine::pipeline_en::load_english_lt(&lt)?),
            notions: own.map_or(Ok(Notions::default()), |d| Notions::load(&d))?,
            definitions: load_definitions(&lt),
        })
    }

    /// Load the French engine from its data directory.
    pub fn french(dir: &Path) -> std::io::Result<Engine> {
        let lt = resource_dir(dir);
        let own = lt.parent().map(|p| p.join("grammaria"));
        Ok(Engine {
            backend: Backend::French(load_french(&lt)?),
            notions: own.map_or(Ok(Notions::default()), |d| Notions::load(&d))?,
            definitions: load_definitions(&lt),
        })
    }

    /// The language this engine checks.
    pub fn language(&self) -> Language {
        match self.backend {
            Backend::English(_) => Language::English,
            Backend::French(_) => Language::French,
        }
    }

    /// The notions table (rule → pedagogical notion).
    pub fn notions(&self) -> &Notions {
        &self.notions
    }

    /// The sentences of a text, tokenized, tagged and disambiguated.
    pub fn analyze(&self, text: &str) -> Vec<Sentence> {
        match &self.backend {
            Backend::English(en) => en.analyze(text),
            Backend::French(fr) => fr.analyze(text),
        }
    }

    /// Byte ranges of the sentences of `text`, before tokenization.
    pub fn sentence_ranges(&self, text: &str) -> Vec<(usize, usize)> {
        self.backend.analyzer().sentence_ranges(text)
    }

    /// Does the rule carry the `picky` tag (only active at the picky
    /// level)? `full_rule_id` as it appears on a [`Match`].
    pub fn is_picky(&self, full_rule_id: &str) -> bool {
        let checker = self.backend.checker();
        checker.rules.iter().enumerate().any(|(i, rule)| {
            rule.info().full_id() == full_rule_id && checker.is_picky(i)
        })
    }

    /// Check a document. `style` keeps the matches of the style rule file
    /// (wordiness, repetitions, register); LanguageTool reports them by
    /// default.
    pub fn check(&self, text: &str, style: bool) -> Vec<Match> {
        self.check_with_level(text, style, false)
    }

    /// Check a document at the default (`picky = false`) or the picky level
    /// (the rules tagged `picky` run too, as LanguageTool's `level=picky`).
    pub fn check_with_level(&self, text: &str, style: bool, picky: bool) -> Vec<Match> {
        let (sentences, found) = self.backend.check_with_sentences(text, picky);
        // Byte offset at which each sentence starts.
        // Positions in `Found` are UTF-16 code units into the sentence texts,
        // whose tokens cover the input character for character but may
        // normalise it (a typographic apostrophe read as "'"), so the byte
        // offsets `Match` reports are read off the original text.
        let mut unit_to_byte = Vec::with_capacity(text.len() + 1);
        for (i, c) in text.char_indices() {
            for _ in 0..c.len_utf16() {
                unit_to_byte.push(i);
            }
        }
        unit_to_byte.push(text.len());
        let byte_at = |unit: usize| -> usize {
            unit_to_byte.get(unit).copied().unwrap_or(text.len())
        };
        // Sentence starts in UTF-16 code units.
        let mut starts: Vec<usize> = Vec::with_capacity(sentences.len());
        let mut at = 0;
        for s in &sentences {
            starts.push(at);
            at += s.text.encode_utf16().count();
        }
        let mut matches = Vec::with_capacity(found.len());
        for f in found {
            let info = self.backend.checker().info(f.rule);
            if info.is_style_file && !style {
                continue;
            }
            let sentence = match starts.binary_search(&f.from) {
                Ok(i) => i,
                Err(i) => i.saturating_sub(1),
            };
            let from_byte = byte_at(f.from);
            let to_byte = byte_at(f.to).max(from_byte);
            // `JLanguageTool.extendSuggestions`: a description from
            // `word_definitions.txt` unless the rule set a more specific one.
            // Java runs the extension before the English contraction
            // whitespace fixer prepends a space, so for those suggestions
            // the description is looked up on the bare word.
            let contraction_space =
                f.original.starts_with('\'') || f.original.starts_with("n't");
            let suggestion_meta = f
                .suggestions
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let lookup_key = if contraction_space {
                        s.strip_prefix(' ').unwrap_or(s)
                    } else {
                        s.as_str()
                    };
                    SuggestionMeta {
                        short_description: f
                            .suggestion_meta
                            .get(i)
                            .and_then(|m| m.short_description.clone())
                            .or_else(|| self.definitions.get(lookup_key).cloned()),
                        curated: f.suggestion_meta.get(i).is_some_and(|m| m.curated),
                        confidence: f.suggestion_meta.get(i).and_then(|m| m.confidence),
                    }
                })
                .collect();
            matches.push(Match {
                rule_id: info.id.clone(),
                sub_id: info.sub_id.clone(),
                full_rule_id: info.full_id(),
                description: f
                    .description
                    .clone()
                    .unwrap_or_else(|| info.description.clone()),
                message: f.message,
                short_message: f.short_message,
                suggestions: f.suggestions,
                offset: from_byte,
                length: to_byte - from_byte,
                category_id: info.category_id.clone(),
                category_name: info.category_name.clone(),
                issue_type: info.issue_type.clone(),
                url: f.url.clone().or(info.url.clone()),
                is_style: info.is_style_file,
                source_file: info.source_file.clone(),
                sentence: sentences
                    .get(sentence)
                    .map(|s| s.text.trim().to_string())
                    .unwrap_or_default(),
                notion: self.notions.of(&info.id, &info.category_id).to_string(),
                context_for_sure_match: self
                    .backend
                    .checker()
                    .estimate_context_for_sure_match(f.rule),
                temp_off: info.default_temp_off,
                type_name: info.match_type.name(),
                tags: info.tags.clone(),
                suggestion_meta,
            });
        }
        matches
    }

    /// Check a document and return the `matches` JSON array.
    pub fn check_json(&self, text: &str, style: bool, unit: OffsetUnit) -> String {
        matches_json(text, &self.check(text, style), unit)
    }

    /// Serve check requests until `input` reaches end of file.
    ///
    /// Protocol, one request at a time:
    ///
    /// ```text
    /// -> <id> <byte length>\n<that many bytes of UTF-8 text>
    /// <- {"id":<id>,"matches":[...]}\n        (offsets in UTF-16 code units)
    /// <- {"id":<id>,"error":"..."}\n          (text is not valid UTF-8)
    /// ```
    ///
    /// A `{"ready":true}` line is written first, once the data is loaded. A
    /// malformed header ends the loop: the stream can no longer be framed.
    pub fn serve<R: BufRead, W: Write>(
        &self,
        mut input: R,
        mut output: W,
        style: bool,
    ) -> std::io::Result<()> {
        writeln!(output, "{{\"ready\":true}}")?;
        output.flush()?;
        let mut header = String::new();
        loop {
            header.clear();
            if input.read_line(&mut header)? == 0 {
                return Ok(());
            }
            let line = header.trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.split(' ');
            let (id, len) = match (
                parts.next().and_then(|s| s.parse::<u64>().ok()),
                parts.next().and_then(|s| s.parse::<usize>().ok()),
            ) {
                (Some(id), Some(len)) => (id, len),
                _ => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("malformed request header: {line:?}"),
                    ))
                }
            };
            let mut buf = vec![0u8; len];
            input.read_exact(&mut buf)?;
            match String::from_utf8(buf) {
                Ok(text) => writeln!(
                    output,
                    "{{\"id\":{id},\"matches\":{}}}",
                    self.check_json(&text, style, OffsetUnit::Utf16)
                )?,
                Err(_) => writeln!(
                    output,
                    "{{\"id\":{id},\"error\":\"text is not valid UTF-8\"}}"
                )?,
            }
            output.flush()?;
        }
    }
}

/// A rule message as a reader sees it: the `<suggestion>` markup the engine
/// keeps internally becomes French quotation marks (with no-break spaces, so
/// a quote never dangles at a line end). Every message leaving the engine for
/// a display goes through here.
pub fn plain_message(message: &str) -> String {
    message
        .replace("<suggestion>", "«\u{a0}")
        .replace("</suggestion>", "\u{a0}»")
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Number of UTF-16 code units in `s`.
fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Largest char boundary of `text` that is `<= i`.
fn floor_boundary(text: &str, i: usize) -> usize {
    let mut i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// The `matches` array of LanguageTool's `--json` response: each match carries
/// its `context`, `sentence`, `type` and full `rule` descriptor.
pub fn matches_json(text: &str, matches: &[Match], unit: OffsetUnit) -> String {
    let mut out = String::from("[");
    // Matches come sorted by offset: convert byte offsets to UTF-16 units
    // incrementally instead of rescanning the document for each match.
    let mut seen_bytes = 0usize;
    let mut seen_units = 0usize;
    for (i, m) in matches.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let start = floor_boundary(text, m.offset);
        let end = floor_boundary(text, m.offset + m.length).max(start);
        let (offset, length) = match unit {
            OffsetUnit::Bytes => (m.offset, m.length),
            OffsetUnit::Utf16 => {
                if start < seen_bytes {
                    seen_bytes = 0;
                    seen_units = 0;
                }
                seen_units += utf16_len(&text[seen_bytes..start]);
                seen_bytes = start;
                (seen_units, utf16_len(&text[start..end]))
            }
        };
        // `context` is a window around the match: LanguageTool pads it with the
        // surrounding sentence; we use the containing sentence, clamped to a
        // reasonable window so long sentences do not dominate the payload.
        let (ctx_start, ctx_end) = context_window(text, start);
        let ctx_text = text.get(ctx_start..ctx_end).unwrap_or("");
        let ctx_offset = match unit {
            OffsetUnit::Bytes => start.saturating_sub(ctx_start),
            OffsetUnit::Utf16 => utf16_len(text.get(ctx_start..start).unwrap_or("")),
        };
        let mut url = match &m.url {
            Some(u) => format!(",\"urls\":[{{\"value\":\"{}\"}}]", json_escape(u)),
            None => String::new(),
        };
        if !m.notion.is_empty() {
            url.push_str(&format!(",\"notion\":\"{}\"", json_escape(&m.notion)));
        }
        out.push_str(&format!(
            "{{\"message\":\"{}\",\"shortMessage\":\"{}\",\"replacements\":[{}],\"offset\":{},\"length\":{},\"context\":{{\"text\":\"{}\",\"offset\":{},\"length\":{}}},\"sentence\":\"{}\",\"type\":{{\"typeName\":\"{}\"}},\"rule\":{{\"id\":\"{}\",\"subId\":\"{}\",\"sourceFile\":\"{}\",\"description\":\"{}\",\"issueType\":\"{}\"{},\"category\":{{\"id\":\"{}\",\"name\":\"{}\"}}}}}}",
            json_escape(&plain_message(&m.message)),
            json_escape(&plain_message(&m.short_message)),
            m.suggestions.iter().map(|s| format!("{{\"value\":\"{}\"}}", json_escape(s))).collect::<Vec<_>>().join(","),
            offset,
            length,
            json_escape(ctx_text),
            ctx_offset,
            length,
            json_escape(&m.sentence),
            if m.issue_type == "misspelling" { "UnknownWord" } else { "Other" },
            json_escape(&m.rule_id),
            json_escape(m.sub_id.as_deref().unwrap_or("")),
            json_escape(&m.source_file),
            json_escape(&m.description),
            json_escape(&m.issue_type),
            url,
            json_escape(&m.category_id),
            json_escape(&m.category_name)
        ));
    }
    out.push(']');
    out
}

/// Context window used in the JSON `context` field: the containing sentence,
/// trimmed when it is longer than `CONTEXT_MAX` bytes.
fn context_window(text: &str, offset: usize) -> (usize, usize) {
    const CONTEXT_MAX: usize = 120;
    let bytes = text.as_bytes();
    let offset = offset.min(text.len());
    // Sentence start: after the previous terminal punctuation.
    let mut start = 0;
    for i in (0..offset).rev() {
        if matches!(bytes[i], b'.' | b'!' | b'?' | b'\n') {
            start = i + 1;
            break;
        }
    }
    while start < offset && bytes[start] == b' ' {
        start += 1;
    }
    let mut end = text.len();
    for (i, c) in text.bytes().enumerate().skip(offset) {
        if matches!(c, b'.' | b'!' | b'?' | b'\n') {
            end = i + 1;
            break;
        }
    }
    if end - start > CONTEXT_MAX {
        start = offset.saturating_sub(CONTEXT_MAX / 3);
        end = (start + CONTEXT_MAX).min(end);
        while start < offset && !text.is_char_boundary(start) {
            start += 1;
        }
        while end > offset && !text.is_char_boundary(end) {
            end -= 1;
        }
    }
    (start, end)
}

/// Read a whole stream as text (stdin for `grammaria check -`).
pub fn read_all<R: Read>(mut input: R) -> String {
    let mut s = String::new();
    input.read_to_string(&mut s).ok();
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_engine_is_shareable_between_threads() {
        // What the HTTP server and the Python module rely on: one engine
        // behind an `Arc`, checked from several threads at once.
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Engine>();
        assert_send_sync::<Match>();
        assert_send_sync::<Language>();
    }

    #[test]
    fn plain_message_turns_suggestion_markup_into_quotes() {
        assert_eq!(
            super::plain_message("Écrivez <suggestion>Peut-être</suggestion>."),
            "Écrivez «\u{a0}Peut-être\u{a0}»."
        );
        assert_eq!(super::plain_message("Rien à changer."), "Rien à changer.");
    }

    use super::*;

    fn m(offset: usize, length: usize) -> Match {
        Match {
            rule_id: "R".into(),
            sub_id: Some("1".into()),
            full_rule_id: "R[1]".into(),
            description: "A rule".into(),
            message: "msg \"x\"".into(),
            short_message: String::new(),
            suggestions: vec!["a".into()],
            offset,
            length,
            category_id: "CAT".into(),
            category_name: "Cat".into(),
            issue_type: "grammar".into(),
            is_style: false,
            source_file: "grammar.xml".into(),
            url: None,
            sentence: String::new(),
            notion: "NOTION".into(),
            context_for_sure_match: 0,
            temp_off: false,
            type_name: "Other",
            tags: Vec::new(),
            suggestion_meta: Vec::new(),
        }
    }

    fn field(json: &str, name: &str, nth: usize) -> usize {
        let key = format!("\"{name}\":");
        let at = json.match_indices(&key).nth(nth).expect("field").0 + key.len();
        json[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap()
    }

    #[test]
    fn utf16_offsets_count_accents_as_one_and_emojis_as_two() {
        // "é" is 2 bytes / 1 unit, "😀" is 4 bytes / 2 units.
        let text = "é 😀 chère amie";
        let chere = text.find("chère").unwrap();
        let amie = text.find("amie").unwrap();
        let ms = [m(chere, "chère".len()), m(amie, 4)];

        let bytes = matches_json(text, &ms, OffsetUnit::Bytes);
        assert_eq!(field(&bytes, "offset", 0), 8);
        assert_eq!(field(&bytes, "length", 0), 6);

        let utf16 = matches_json(text, &ms, OffsetUnit::Utf16);
        assert_eq!(field(&utf16, "offset", 0), 5);
        assert_eq!(field(&utf16, "length", 0), 5);
        // Second match: offset, context.offset, then the next match's offset.
        assert_eq!(field(&utf16, "offset", 2), 11);
        assert_eq!(field(&utf16, "length", 2), 4);
    }

    #[test]
    fn unsorted_and_out_of_range_matches_do_not_panic() {
        let text = "été 😀";
        // "été" is 5 bytes; the emoji spans bytes 6..10. The last two matches
        // point past the end and inside the emoji.
        let ms = [m(6, 4), m(0, 3), m(400, 2), m(7, 1)];
        let json = matches_json(text, &ms, OffsetUnit::Utf16);
        assert_eq!(field(&json, "offset", 0), 4);
        assert_eq!(field(&json, "length", 0), 2);
        assert_eq!(field(&json, "offset", 2), 0);
        assert_eq!(field(&json, "length", 2), 2);
    }

    #[test]
    fn json_strings_are_escaped() {
        let json = matches_json("a", &[m(0, 1)], OffsetUnit::Bytes);
        assert!(json.contains("\"message\":\"msg \\\"x\\\"\""));
    }

    #[test]
    fn the_rule_carries_its_notion_when_known() {
        let json = matches_json("a", &[m(0, 1)], OffsetUnit::Bytes);
        assert!(json.contains("\"issueType\":\"grammar\",\"notion\":\"NOTION\",\"category\""));
        let sans = Match {
            notion: String::new(),
            ..m(0, 1)
        };
        assert!(!matches_json("a", &[sans], OffsetUnit::Bytes).contains("notion"));
    }
}
