//! The `/v2/check` response, shaped like `RuleMatchesAsJsonSerializer` and
//! `ApiV2` produce it: the envelope (`software`, `language`, `warnings`),
//! the matches (offsets in UTF-16 code units, the `context` window of
//! `ContextTools`, the `contextForSureMatch` estimate) and the empty
//! `sentenceRanges`/`extendedSentenceRanges` arrays the Java server writes.

use lt_engine::api::{json_escape, Language, Match};

/// `V2TextChecker.CONTEXT_SIZE`.
const CONTEXT_SIZE: usize = 40;

/// UTF-16 code units of `s`.
fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// The text as UTF-16 units, with the byte offset each unit starts at (and
/// one past the last): Java positions are UTF-16 code units, the engine's
/// are UTF-8 bytes.
struct Units {
    byte_at: Vec<usize>,
}

impl Units {
    fn of(text: &str) -> Units {
        let mut byte_at = Vec::with_capacity(text.len() + 1);
        for (i, _) in text.char_indices() {
            byte_at.push(i);
        }
        byte_at.push(text.len());
        Units { byte_at }
    }

    fn len(&self) -> usize {
        self.byte_at.len() - 1
    }

    /// The unit index of a byte offset, rounded down to a char boundary.
    fn unit_of(&self, byte: usize) -> usize {
        let byte = byte.min(*self.byte_at.last().unwrap_or(&0));
        match self.byte_at.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    fn byte_of(&self, unit: usize) -> usize {
        self.byte_at[unit.min(self.len())]
    }
}

/// `ContextTools.getContext` with the error marker taken out again
/// (`RuleMatchesAsJsonSerializer.writeContext`): the text around the match,
/// `...`-padded, with the match's start reported as `offset`.
/// Returns `(text, offset, length)` in UTF-16 units.
pub fn context(text: &str, from_byte: usize, to_byte: usize) -> (String, usize, usize) {
    let units = Units::of(text);
    let from = units.unit_of(from_byte);
    let to = units.unit_of(to_byte).max(from + 1);

    let mut start = from.saturating_sub(CONTEXT_SIZE);
    let mut prefix = "...";
    if from < CONTEXT_SIZE {
        prefix = "";
        start = 0;
    }
    let mut end = (to + CONTEXT_SIZE).min(units.len());
    let mut postfix = "...";
    if to + CONTEXT_SIZE > units.len() {
        postfix = "";
        end = units.len();
    }

    let inner = text[units.byte_of(start)..units.byte_of(end)].replace('\n', " ");
    // The marker sits where the error starts: after the prefix and the text
    // before the match. It is removed from `text` again; its position is
    // what `context.offset` reports.
    let offset = prefix.len() + (from - start);
    let length = to - from;
    (format!("{prefix}{inner}{postfix}"), offset, length)
}

/// One entry of the `matches` array.
fn match_json(text: &str, m: &Match, language: Language) -> String {
    let units = Units::of(text);
    let from = units.unit_of(m.offset);
    let to = units.unit_of(m.offset + m.length).max(from + 1);
    let (ctx, ctx_offset, ctx_len) = context(text, m.offset, m.offset + m.length);

    let mut out = format!(
        "{{\"message\":\"{}\"",
        json_escape(&lt_engine::typography::clean_suggestion(&m.message, language))
    );
    // Java writes the short message whenever it is set, and the rules set
    // it to "" by default: the field is always there.
    out.push_str(&format!(
        ",\"shortMessage\":\"{}\"",
        json_escape(&lt_engine::typography::clean_suggestion(&m.short_message, language))
    ));
    out.push_str(",\"replacements\":[");
    out.push_str(
        &m.suggestions
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let meta = m.suggestion_meta.get(i);
                let description = meta.and_then(|m| m.short_description.as_deref());
                // `type` only when not `Default` (the curated top suggestions).
                let kind = meta.and_then(|m| m.curated.then_some("Curated"));
                let confidence = meta.and_then(|m| m.confidence);
                let mut entry = format!("{{\"value\":\"{}\"", json_escape(s));
                if let Some(desc) = description {
                    entry.push_str(&format!(",\"shortDescription\":\"{}\"", json_escape(desc)));
                }
                if let Some(kind) = kind {
                    entry.push_str(&format!(",\"type\":\"{kind}\""));
                }
                if let Some(c) = confidence {
                    // Java writes the float without a trailing `.0`: 0.99.
                    let mut text = format!("{c}");
                    if text.ends_with(".0") {
                        text.truncate(text.len() - 2);
                    }
                    entry.push_str(&format!(",\"confidence\":{text}"));
                }
                entry.push('}');
                entry
            })
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str(&format!("],\"offset\":{from},\"length\":{}", to - from));
    out.push_str(&format!(
        ",\"context\":{{\"text\":\"{}\",\"offset\":{ctx_offset},\"length\":{ctx_len}}}",
        json_escape(&ctx)
    ));
    if !m.sentence.is_empty() {
        out.push_str(&format!(",\"sentence\":\"{}\"", json_escape(&m.sentence)));
    }
    out.push_str(&format!(",\"type\":{{\"typeName\":\"{}\"}}", m.type_name));
    // `getSpecificRuleId`: the rule's plain id (sub-rule numbers stay out).
    out.push_str(&format!(",\"rule\":{{\"id\":\"{}\"", json_escape(&m.rule_id)));
    if let Some(sub) = &m.sub_id {
        out.push_str(&format!(",\"subId\":\"{}\"", json_escape(sub)));
    }
    // `ANYTHING_SLASH_PATTERN` strips the resource path from `sourceFile`.
    if !m.source_file.is_empty() {
        let base = m.source_file.rsplit('/').next().unwrap_or(&m.source_file);
        out.push_str(&format!(",\"sourceFile\":\"{}\"", json_escape(base)));
    }
    out.push_str(&format!(
        ",\"description\":\"{}\",\"issueType\":\"{}\"",
        json_escape(&m.description),
        json_escape(&m.issue_type)
    ));
    if m.temp_off {
        out.push_str(",\"tempOff\":true");
    }
    if let Some(url) = &m.url {
        out.push_str(&format!(",\"urls\":[{{\"value\":\"{}\"}}]", json_escape(url)));
    }
    out.push_str(&format!(
        ",\"category\":{{\"id\":\"{}\",\"name\":\"{}\"}}",
        json_escape(&m.category_id),
        json_escape(&m.category_name)
    ));
    if !m.tags.is_empty() {
        out.push_str(",\"tags\":[");
        out.push_str(&m.tags.iter().map(|t| format!("\"{}\"", json_escape(t))).collect::<Vec<_>>().join(","));
        out.push(']');
    }
    out.push_str(&format!(
        "}},\"ignoreForIncompleteSentence\":{},\"contextForSureMatch\":{}}}",
        m.context_for_sure_match == -1 || m.context_for_sure_match > 3,
        m.context_for_sure_match
    ));
    out
}

/// The display name and code of a language, as `Languages.getLanguageForShortCode`
/// resolves it: the English data is the `en-US` variant.
pub fn language_name_code(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::English => ("English (US)", "en-US"),
        Language::French => ("French", "fr"),
    }
}

/// The whole `/v2/check` response body.
pub fn check_response(engine: &lt_engine::api::Engine, text: &str, matches: &[Match]) -> String {
    let language = engine.language();
    let (name, code) = language_name_code(language);
    let mut out = String::from(
        "{\"software\":{\"name\":\"LanguageTool\",\"version\":\"",
    );
    out.push_str(env!("CARGO_PKG_VERSION"));
    out.push_str(
        "\",\"buildDate\":\"\",\"apiVersion\":1,\"premium\":false,\"status\":\"\"}",
    );
    out.push_str(",\"warnings\":{\"incompleteResults\":false}");
    out.push_str(&format!(
        ",\"language\":{{\"name\":\"{name}\",\"code\":\"{code}\",\"detectedLanguage\":{{\"name\":\"{name}\",\"code\":\"{code}\",\"confidence\":1.0,\"source\":\"given\"}}}}"
    ));
    out.push_str(",\"matches\":[");
    for (i, m) in matches.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&match_json(text, m, language));
    }
    out.push_str("],\"sentenceRanges\":[],\"extendedSentenceRanges\":[]}");
    out
}

/// The `/v2/languages` response.
pub fn languages_json(languages: &[Language]) -> String {
    let entries: Vec<String> = languages
        .iter()
        .map(|l| {
            let (name, long) = language_name_code(*l);
            let short = long.split('-').next().unwrap_or(long);
            format!("{{\"code\":\"{short}\",\"name\":\"{name}\",\"longCode\":\"{long}\"}}")
        })
        .collect();
    format!("[{}]", entries.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_pads_with_dots_and_reports_the_error_position() {
        let text = "one two three four five";
        // "three" at units 14..19; 40 units of context reach past both ends.
        let (ctx, offset, length) = context(text, 14, 19);
        assert_eq!(ctx, text);
        assert_eq!(offset, 14);
        assert_eq!(length, 5);
    }

    #[test]
    fn context_truncates_with_dots() {
        let text = "x".repeat(100);
        // 40 units fit before the error, 39 after: the start keeps its
        // "...", the end is clamped and gets none (Java's rule).
        let (ctx, offset, length) = context(&text, 60, 61);
        assert!(ctx.starts_with("...") && !ctx.ends_with("..."));
        assert_eq!(offset, 3 + 40);
        assert_eq!(length, 1);
    }

    #[test]
    fn utf16_units_count_emojis_double() {
        let text = "é 😀 x";
        let units = Units::of(text);
        assert_eq!(units.len(), 5);
        assert_eq!(units.unit_of(text.find('x').unwrap()), 4);
        assert_eq!(units.byte_of(4), text.find('x').unwrap());
    }
}
