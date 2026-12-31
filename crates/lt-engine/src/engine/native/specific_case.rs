//! Port of `org.languagetool.rules.en.EnglishSpecificCaseRule`
//! (`org.languagetool.rules.AbstractSpecificCaseRule`, LanguageTool,
//! LGPL-2.1-or-later): proper nouns that occur only in one upper/lower case
//! writing ("Harry potter" → "Harry Potter").

use std::collections::HashMap;
use std::path::Path;

use super::super::checker::NativeRule;
use super::super::rule::{RuleContext, RuleInfo, RuleMatch};
use super::super::strtools;
use super::super::token::Sentence;
use super::{rule_info, rule_match, CASING_EN};

/// `EnglishSpecificCaseRule`: id, description, messages.
pub struct SpecificCaseRule {
    info: RuleInfo,
    /// Lower-cased phrase → the phrase as it should be written.
    proper: HashMap<String, String>,
    /// `maxLen`: the most words any phrase has.
    max_len: usize,
}

impl SpecificCaseRule {
    /// Loads `specific_case.txt`.
    pub fn english(path: &Path) -> std::io::Result<SpecificCaseRule> {
        let text = std::fs::read_to_string(path)?;
        let mut proper = HashMap::new();
        let mut max_len = 0;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            max_len = max_len.max(line.split(' ').count());
            proper.insert(line.to_lowercase(), line.to_string());
        }
        let mut info = rule_info(
            "EN_SPECIFIC_CASE",
            "Checks upper/lower case spelling of some proper nouns",
            &CASING_EN,
            "misspelling",
        );
        info.url = Some(
            "https://languagetool.org/insights/post/spelling-capital-letters/".to_string(),
        );
        Ok(SpecificCaseRule {
            info,
            proper,
            max_len,
        })
    }

    /// `allWordsUppercase`: every word starts with an uppercase letter.
    fn all_words_uppercase(s: &str) -> bool {
        s.split(' ').all(strtools::starts_with_uppercase)
    }
}

impl NativeRule for SpecificCaseRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn match_sentence(
        &self,
        rule: usize,
        sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        let tokens = sentence.non_ws_tokens();
        let mut matches = Vec::new();
        for i in 0..tokens.len() {
            let mut words: Vec<&str> = Vec::new();
            let mut j = 0;
            while words.len() < self.max_len && i + j < tokens.len() {
                words.push(&tokens[i + j].token);
                j += 1;
                let phrase = words.join(" ");
                let Some(proper) = self.proper.get(&phrase.to_lowercase()) else {
                    continue;
                };
                if strtools::is_all_uppercase(&phrase) || phrase == *proper {
                    continue;
                }
                if i > 0
                    && tokens[i - 1].readings[0].pos() == Some(super::super::token::SENTENCE_START)
                    && !strtools::starts_with_uppercase(proper)
                {
                    // avoid suggesting e.g. "vitamin C" at sentence start
                    continue;
                }
                let message = if Self::all_words_uppercase(proper) {
                    "If the term is a proper noun, use initial capitals."
                } else {
                    "If the term is a proper noun, use the suggested capitalization."
                };
                let end = tokens[i + j - 1].end_pos();
                matches.extend(rule_match(
                    rule,
                    tokens[i].start_pos,
                    end,
                    message,
                    "Proper noun",
                    vec![proper.clone()],
                ));
            }
        }
        matches
    }
}
