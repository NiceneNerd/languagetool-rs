//! Word tokenizing for English.
//!
//! Port of `org.languagetool.tokenizers.en.EnglishWordTokenizer`, with the
//! email/URL joining of `org.languagetool.tokenizers.WordTokenizer`
//! (LanguageTool, LGPL-2.1-or-later).
//!
//! English tokenizes with a character-class pattern over the text (after
//! hiding apostrophes in placeholders so they survive inside words), then
//! splits contractions, and words with hyphens or apostrophes that the
//! dictionary does not know.

use super::tokenize::{join_emails_and_urls, WordTokenizer};

/// `EnglishWordTokenizer.wordCharacters`.
const WORD_CHARACTERS: &str = "±§©@€£¥\\$\\p{L}\\d\\-\u{300}-\u{36F}\u{A8}°%‰‱&\u{FFFD}\u{AD}\u{AC}\u{FF0C}\u{FF1F}";

/// `EnglishWordTokenizer.tokenizerPattern`.
fn tokenizer_pattern() -> super::super::re::Regex {
    super::super::re::Regex::new(
        &format!("[{WORD_CHARACTERS}]+|[^{WORD_CHARACTERS}]"),
        super::super::re::Flags::default(),
    )
    .expect("valid tokenizer pattern")
}

/// The contraction patterns, `EnglishWordTokenizer.patternList`.
fn pattern_list() -> Vec<super::super::re::Regex> {
    let flags = super::super::re::Flags::IGNORE_CASE;
    [
        "^(fo['’]c['’]sle|rec['’][ds]|OK['’]d|cc['’][ds]|DJ['’][d]|[pd]m['’]d|rsvp['’]d)$",
        "^(['’]?)(are|is|were|was|do|does|did|have|has|had|wo|would|ca|could|sha|should|must|ai|ought|might|need|may|am|dare|das|dass|hai|used|use)(n['’]t)$",
        "^(.+)(['’]m|['’]re|['’]ll|['’]ve|['’]d|['’]s)(['’-]?)$",
        "^(['’]t)(was|were|is)$",
    ]
    .iter()
    .map(|src| super::super::re::Regex::new(src, flags).expect("valid contraction pattern"))
    .collect()
}

/// `EnglishWordTokenizer.getTokenizingCharacters`: the base characters plus
/// the underscore.
pub fn tokenizing_characters() -> String {
    format!("{}_", WordTokenizer.tokenizing_characters())
}

/// `EnglishWordTokenizer`, over a callback that tells whether a word is in
/// the dictionary (what `wordsToAdd` asks).
pub struct EnglishWordTokenizer {
    is_tagged: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pattern: super::super::re::Regex,
    patterns: Vec<super::super::re::Regex>,
}

impl EnglishWordTokenizer {
    pub fn new(is_tagged: impl Fn(&str) -> bool + Send + Sync + 'static) -> EnglishWordTokenizer {
        EnglishWordTokenizer {
            is_tagged: Box::new(is_tagged),
            pattern: tokenizer_pattern(),
            patterns: pattern_list(),
        }
    }

    /// `EnglishWordTokenizer.tokenize(text)`.
    pub fn tokenize(&self, text: &str) -> Vec<String> {
        let aux_text = text.replace('\'', "xxAPOSTYPEWxx").replace('’', "xxAPOSTYPOGxx");
        let chars: Vec<char> = aux_text.chars().collect();
        let mut l: Vec<String> = Vec::new();
        let mut at = 0;
        while let Some(m) = self.pattern.find_chars(&chars, at) {
            let (start, end) = m.spans[0].expect("whole match");
            at = end;
            let s: String = chars[start..end].iter().collect();
            if !l.is_empty() && s.chars().count() == 1 {
                let c = s.chars().next().unwrap();
                if ('\u{fe00}'..='\u{fe0f}').contains(&c) {
                    if let Some(last) = l.last_mut() {
                        last.push(c);
                    }
                    continue;
                }
            }
            let s = s.replace("xxAPOSTYPEWxx", "'").replace("xxAPOSTYPOGxx", "’");
            let mut match_found = false;
            let mut groups: Vec<String> = Vec::new();
            if s.contains('\'') || s.contains('’') {
                let s_chars: Vec<char> = s.chars().collect();
                for pattern in &self.patterns {
                    if let Some(caps) = pattern.full_match_chars(&s_chars) {
                        match_found = true;
                        for g in 1..=pattern.group_count() {
                            if let Some(text) = caps.get(&s_chars, g) {
                                groups.push(text);
                            }
                        }
                        break;
                    }
                }
            }
            if match_found {
                for group in groups {
                    l.extend(self.words_to_add(&group));
                }
            } else {
                l.extend(self.words_to_add(&s));
            }
        }
        join_emails_and_urls(l)
    }

    /// `EnglishWordTokenizer.wordsToAdd`: splits a word containing a hyphen,
    /// apostrophe or typographic apostrophe when the dictionary does not
    /// know it.
    fn words_to_add(&self, s: &str) -> Vec<String> {
        let mut l: Vec<String> = Vec::new();
        let mut word = s;
        let mut hyphens_at_end = 0;
        if !word.is_empty() {
            while word.starts_with('-') {
                l.push("-".to_string());
                word = &word[1..];
            }
            while word.ends_with('-') {
                word = &word[..word.len() - 1];
                hyphens_at_end += 1;
            }
            if !word.is_empty() {
                if !word.contains('-') && !word.contains('\'') && !word.contains('’') {
                    l.push(word.to_string());
                } else {
                    let normalized = word.replace('\u{ad}', "").replace('’', "'");
                    if (self.is_tagged)(&normalized) {
                        l.push(word.to_string());
                    } else if [
                        "mers-cov",
                        "mcgraw-hill",
                        "sars-cov-2",
                        "sars-cov",
                        "ph-metre",
                        "ph-metres",
                        "anti-ivg",
                        "anti-uv",
                        "anti-vih",
                        "al-qaida",
                    ]
                    .iter()
                    .any(|w| word.eq_ignore_ascii_case(w))
                    {
                        // some camel-case words containing hyphen (is there any better fix?)
                        l.push(word.to_string());
                    } else {
                        // if not found, the word is split
                        for part in split_keep_delimiters(word, &['’', '\'']) {
                            l.push(part);
                        }
                    }
                }
            }
        }
        for _ in 0..hyphens_at_end {
            l.push("-".to_string());
        }
        l
    }
}

/// Java's `new StringTokenizer(s, "’'", true)`: the runs between the
/// delimiters, and each delimiter as its own token.
fn split_keep_delimiters(s: &str, delimiters: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in s.chars() {
        if delimiters.contains(&c) {
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            out.push(c.to_string());
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}
