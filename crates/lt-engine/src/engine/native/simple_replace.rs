//! Port of `org.languagetool.rules.AbstractSimpleReplaceRule` with its data
//! loader (`SimpleReplaceDataLoader`) and of the French
//! `org.languagetool.rules.fr.SimpleReplaceRule`: unknown words with a
//! listed replacement (`replace.txt`).
//!
//! The French rule ignores the case of the word, skips the words the tagger
//! knows and does not look at lemmas (`setCheckLemmas(false)`: that branch
//! of the Java class is not ported). Each match is reported under an id of
//! its own, `FR_SIMPLE_REPLACE_SIMPLE_JAI` ([`SpecificIdRule`]); the id and
//! the description are built from the entry of `replace.txt`, where Java
//! uses the word as written in the text (the id is the same, the description
//! may differ by its case).

use std::collections::HashMap;

use super::super::checker::NativeRule;
use super::super::rule::{RuleContext, RuleInfo, RuleMatch};
use super::super::strtools;
use super::super::token::{Sentence, SENTENCE_START, Readings};
use super::{
    java_split, java_trim, rule_info, rule_match, to_id, Category, SpecificIdRule, SpecificIds,
    TYPOS, TYPOS_EN,
};

pub struct SimpleReplaceRule {
    info: RuleInfo,
    /// Wrong word -> replacements.
    wrong_words: HashMap<String, Vec<String>>,
    ids: SpecificIds,
    /// The match message: `$match` (the wrong word) and `$suggestions`
    /// (joined suggestions) are replaced.
    message_template: String,
    /// Joiner before the last suggestion.
    separator: String,
    /// The short message.
    short_message: String,
    /// `AbstractSimpleReplaceRule2` semantics: multi-word entries matched
    /// across tokens, case-insensitive keys, no is-tagged skip.
    multitoken_matching: bool,
    /// `isCaseSensitive` (the single-token path): keys match exactly and
    /// the suggestions keep the case of the data.
    case_sensitive: bool,
    /// `ignoreTaggedWords` (the single-token path).
    ignore_tagged_words: bool,
    /// `mStartSpace`: first word of a multi-word entry → its token count.
    start_space: HashMap<String, usize>,
    /// `mFullSpace`: multi-word key (lower-cased) → replacements.
    full_space: HashMap<String, Vec<String>>,
    /// `mStartNoSpace`: first character of a single-word entry → its
    /// character count.
    start_no_space: HashMap<char, usize>,
    /// `mFullNoSpace`: single-word key (lower-cased) → replacements.
    full_no_space: HashMap<String, Vec<String>>,
}

/// `SimpleReplaceDataLoader.loadWords`: lines `wrong|forms=replacement|other`,
/// added to `map` (a later file overrides an earlier one).
fn load_words(
    text: &str,
    map: &mut HashMap<String, Vec<String>>,
    order: &mut Vec<String>,
) -> Result<(), String> {
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts = java_split(line, '=');
        if parts.len() != 2 {
            return Err(format!(
                "Error in line '{line}', expected format 'word=replacement'"
            ));
        }
        if java_trim(parts[1]).is_empty() {
            return Err(format!(
                "Error in line '{line}', replacement cannot be empty"
            ));
        }
        let replacements: Vec<String> = java_split(parts[1], '|')
            .into_iter()
            .map(str::to_string)
            .collect();
        for wrong_form in java_split(parts[0], '|') {
            if map
                .insert(wrong_form.to_string(), replacements.clone())
                .is_none()
            {
                order.push(wrong_form.to_string());
            }
        }
    }
    Ok(())
}

impl SimpleReplaceRule {
    /// A rule over `files` reported under `id` (e.g. `EN_SIMPLE_REPLACE`),
    /// one [`SpecificIdRule`] per wrong word, `$match` in the description.
    #[allow(clippy::too_many_arguments)]
    pub fn new_specific(
        id: &str,
        description: &str,
        short_message: &str,
        category: &'static Category,
        issue_type: &str,
        files: &[&str],
        message_template: &str,
        separator: &str,
    ) -> Result<(SimpleReplaceRule, Vec<SpecificIdRule>), String> {
        let mut wrong_words = HashMap::new();
        let mut order = Vec::new();
        for text in files {
            load_words(text, &mut wrong_words, &mut order)?;
        }
        let info = rule_info(id, description, category, issue_type);
        let keys = order.into_iter().map(|word| {
            let sid = to_id(&format!("{}_{}", id, word));
            // `AbstractSimpleReplaceRule2`: `getDescription().replace("$match", word)`.
            let desc = description.replace("$match", &word);
            (word, sid, desc)
        });
        let (ids, rules) = SpecificIds::new(keys, &info);
        // `fillMaps`: the entries split into the space and no-space maps,
        // keyed lower-cased (`CaseSensitivy.CI`).
        let mut start_space = HashMap::new();
        let mut full_space = HashMap::new();
        let mut start_no_space = HashMap::new();
        let mut full_no_space = HashMap::new();
        for (wrong, replacements) in &wrong_words {
            let search_key = wrong.to_lowercase();
            if wrong.contains(' ') {
                let tokens = search_key.split(' ').count();
                let first = search_key.split(' ').next().unwrap_or("").to_string();
                let slot = start_space.entry(first).or_insert(0);
                if *slot < tokens {
                    *slot = tokens;
                }
                full_space.insert(search_key, replacements.clone());
            } else {
                if let Some(c) = search_key.chars().next() {
                    let slot = start_no_space.entry(c).or_insert(0);
                    if *slot < search_key.len() {
                        *slot = search_key.len();
                    }
                }
                full_no_space.insert(search_key, replacements.clone());
            }
        }
        Ok((
            SimpleReplaceRule {
                info,
                wrong_words,
                ids,
                message_template: message_template.to_string(),
                separator: separator.to_string(),
                short_message: short_message.to_string(),
                multitoken_matching: true,
                case_sensitive: false,
                ignore_tagged_words: false,
                start_space,
                full_space,
                start_no_space,
                full_no_space,
            },
            rules,
        ))
    }

    /// The English contraction spelling rule (`EN_CONTRACTION_SPELLING`)
    /// over `contractions.txt` (`ContractionSpellingRule`): the old
    /// single-token `AbstractSimpleReplaceRule`, case-sensitive, lemmas not
    /// checked, tagged words not skipped.
    #[allow(clippy::too_many_arguments)]
    pub fn new_contraction(
        files: &[&str],
    ) -> Result<(SimpleReplaceRule, Vec<SpecificIdRule>), String> {
        let mut wrong_words = HashMap::new();
        let mut order = Vec::new();
        for text in files {
            load_words(text, &mut wrong_words, &mut order)?;
        }
        let mut info = rule_info(
            "EN_CONTRACTION_SPELLING",
            "Spelling of English contractions",
            &TYPOS_EN,
            "misspelling",
        );
        info.url =
            Some("https://languagetool.org/insights/post/grammar-contractions/".to_string());
        // No sub-rule ids: `ContractionSpellingRule` does not call
        // `useSubRuleSpecificIds`.
        let _ = order;
        let ids = SpecificIds {
            by_key: HashMap::new(),
        };
        let rules = Vec::new();
        Ok((
            SimpleReplaceRule {
                info,
                wrong_words,
                ids,
                message_template: "Possible spelling mistake found.".to_string(),
                separator: ", ".to_string(),
                short_message: "Spelling mistake".to_string(),
                multitoken_matching: false,
                case_sensitive: true,
                ignore_tagged_words: false,
                start_space: HashMap::new(),
                full_space: HashMap::new(),
                start_no_space: HashMap::new(),
                full_no_space: HashMap::new(),
            },
            rules,
        ))
    }

    /// The French rule (`FR_SIMPLE_REPLACE_SIMPLE`) over the texts of
    /// `replace.txt` and `replace_custom.txt`, and the rules its matches are
    /// reported under.
    pub fn french(files: &[&str]) -> Result<(SimpleReplaceRule, Vec<SpecificIdRule>), String> {
        let mut wrong_words = HashMap::new();
        let mut order = Vec::new();
        for text in files {
            load_words(text, &mut wrong_words, &mut order)?;
        }
        // `$match` stands for the word in the description of each id.
        let info = rule_info(
            "FR_SIMPLE_REPLACE_SIMPLE",
            "Mot incorrect : $match",
            &TYPOS,
            "misspelling",
        );
        let keys = order.into_iter().map(|word| {
            let id = to_id(&format!("{}_{}", info.id, word));
            let description = info.description.replace("$match", &word);
            (word, id, description)
        });
        let (ids, rules) = SpecificIds::new(keys, &info);
        Ok((
            SimpleReplaceRule {
                info,
                wrong_words,
                ids,
                message_template: "Vouliez-vous dire « $suggestions » ?".to_string(),
                separator: ", ".to_string(),
                short_message: "Mot incorrect".to_string(),
                multitoken_matching: false,
                case_sensitive: false,
                ignore_tagged_words: true,
                start_space: HashMap::new(),
                full_space: HashMap::new(),
                start_no_space: HashMap::new(),
                full_no_space: HashMap::new(),
            },
            rules,
        ))
    }
}

impl NativeRule for SimpleReplaceRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn match_sentence(
        &self,
        rule: usize,
        sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        if !self.multitoken_matching {
            return Self::match_sentence_single_impl(self, rule, sentence);
        }
        self.match_sentence_multitoken(rule, sentence)
    }

}

impl SimpleReplaceRule {
    /// The single-token path (`AbstractSimpleReplaceRule`): the French rule
    /// skips tagged tokens, the English contraction rule does not.
    fn match_sentence_single_impl(&self, rule: usize, sentence: &Sentence) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for i in 0..sentence.len() {
            let token = sentence.tok(i);
            if token.readings[0].pos() == Some(SENTENCE_START)
                || token.immunized
                || token.ignored_by_speller
                || (self.ignore_tagged_words && token.is_tagged())
            {
                continue;
            }
            let original: &str = &token.token;
            let (key, possible_replacements) = match self.wrong_words.get_key_value(original) {
                Some(found) => found,
                None if !self.case_sensitive => {
                    match self.wrong_words.get_key_value(&original.to_lowercase()) {
                        Some(found) => found,
                        None => continue,
                    }
                }
                None => continue,
            };
            let mut replacements: Vec<String> = if strtools::is_all_uppercase(original) {
                possible_replacements
                    .iter()
                    .map(|s| s.to_uppercase())
                    .collect()
            } else {
                possible_replacements.clone()
            };
            if let Some(same) = replacements.iter().position(|r| r == original) {
                replacements.remove(same);
            }
            if replacements.is_empty() {
                continue;
            }
            // The message quotes the suggestions; the case of the
            // replacements follows the wrong word's (case-insensitive
            // rules only).
            if !self.case_sensitive && strtools::starts_with_uppercase(original) {
                for replacement in &mut replacements {
                    *replacement = strtools::uppercase_first_char(replacement);
                }
            }
            let mut suggestions = String::new();
            for (k, replacement) in replacements.iter().enumerate() {
                if k > 0 {
                    suggestions += if k == replacements.len() - 1 {
                        &self.separator
                    } else {
                        ", "
                    };
                }
                suggestions
                    .push_str(&format!("<suggestion>{replacement}</suggestion>"));
            }
            let message = self
                .message_template
                .replace("$match", original)
                .replace("$suggestions", &suggestions);
            let _ = key;
            matches.extend(rule_match(
                self.ids.rule_index(rule, &to_id(original)),
                token.start_pos,
                token.end_pos(),
                &message,
                &self.short_message,
                replacements,
            ).map(|mut m| {
                // `AbstractSimpleReplaceRule2`: the description carries the
                // matched text as written.
                m.description = Some(self.info.description.replace("$match", original));
                m
            }));
        }
        matches
    }

    /// `AbstractSimpleReplaceRule2.match` (`CaseSensitivy.CI`,
    /// `isCheckingCase` false, `isTokenException` false): multi-word entries
    /// are matched across tokens, and glued tokens are joined for the
    /// no-space lookups.
    fn match_sentence_multitoken(
        &self,
        rule: usize,
        sentence: &Sentence,
    ) -> Vec<RuleMatch> {
        let tokens = sentence.non_ws_tokens();
        let mut matches: Vec<RuleMatch> = Vec::new();
        // `sentStart`: skip punctuation-start tokens at the beginning.
        let mut sent_start = 1;
        while sent_start < tokens.len() && is_punctuation_start(&tokens[sent_start].token) {
            sent_start += 1;
        }
        for start_index in sent_start..tokens.len() {
            let tok = &*tokens[start_index].token;
            if tok.is_empty() {
                continue;
            }
            // If there is no whitespace to the next token, concatenate.
            let mut glued = tok.to_string();
            let mut k = start_index + 1;
            while k < tokens.len() && !tokens[k].whitespace_before {
                glued.push_str(&tokens[k].token);
                k += 1;
            }
            let ci_tok = glued.to_lowercase();
            // The space path: entries whose first word is `tok`.
            if let Some(max_token_len) = self.start_space.get(&ci_tok.split(' ').next().unwrap_or("").to_string()) {
                if *max_token_len > 1 || self.full_space.contains_key(&ci_tok) {
                    let mut end_index = start_index;
                    let mut key_builder = String::new();
                    let mut number_of_spaces = 0;
                    while end_index < tokens.len()
                        && end_index - start_index < MAX_TOKENS_IN_MULTIWORD
                    {
                        if end_index > start_index && tokens[end_index].whitespace_before {
                            key_builder.push(' ');
                            number_of_spaces += 1;
                        }
                        key_builder.push_str(&tokens[end_index].token);
                        if number_of_spaces + 1 > *max_token_len {
                            break;
                        }
                        if number_of_spaces > 0 {
                            let original_str = key_builder.clone();
                            let key = original_str.to_lowercase();
                            if let Some(replacements) = self.full_space.get(&key) {
                                self.create_match(
                                    rule, &mut matches, replacements, sent_start, start_index,
                                    end_index, &original_str, sentence, &tokens,
                                );
                            }
                        }
                        end_index += 1;
                    }
                }
            }
            // The no-space path: glued tokens against single-word entries.
            if let Some(first_char) = ci_tok.chars().next() {
                if let Some(max_len) = self.start_no_space.get(&first_char) {
                    let mut end_index = start_index;
                    let mut key_builder = String::new();
                    while end_index < tokens.len()
                        && end_index - start_index < MAX_TOKENS_IN_MULTIWORD
                    {
                        if end_index > start_index && tokens[end_index].whitespace_before {
                            break;
                        }
                        key_builder.push_str(&tokens[end_index].token);
                        let original_str = key_builder.clone();
                        let key = original_str.to_lowercase();
                        if let Some(replacements) = self.full_no_space.get(&key) {
                            self.create_match(
                                rule, &mut matches, replacements, sent_start, start_index,
                                end_index, &original_str, sentence, &tokens,
                            );
                        }
                        end_index += 1;
                    }
                    let _ = max_len;
                }
            }
        }
        matches
    }

    /// `createMatch` (without the case-checking branch, which is off).
    #[allow(clippy::too_many_arguments)]
    fn create_match(
        &self,
        rule: usize,
        matches: &mut Vec<RuleMatch>,
        replacements: &[String],
        sent_start: usize,
        start_index: usize,
        end_index: usize,
        original_str: &str,
        sentence: &Sentence,
        tokens: &[&Readings],
    ) {
        // keep only the longest match
        if let Some(last) = matches.last() {
            if last.from_pos <= tokens[start_index].start_pos
                && last.to_pos >= tokens[end_index].end_pos()
            {
                return;
            }
        }
        let first_word_in_sugg_is_camel_case = replacements
            .iter()
            .any(|k| strtools::is_camel_case(k.split(' ').next().unwrap_or("")));
        let is_all_uppercase = strtools::is_all_uppercase(original_str);
        let is_capitalized = strtools::is_capitalized_word(
            original_str.split(' ').next().unwrap_or(""),
        );
        let mut final_replacements: Vec<String> = Vec::new();
        for repl in replacements {
            let mut final_repl = repl.clone();
            if !first_word_in_sugg_is_camel_case
                && (sent_start == start_index || is_capitalized)
            {
                // `sentStart == startIndex`: the sentence's first word
                final_repl = strtools::uppercase_first_char(repl);
            }
            if is_all_uppercase {
                final_repl = repl.to_uppercase();
            }
            if *repl != original_str
                && final_repl != original_str
                && !final_replacements.contains(&final_repl)
            {
                final_replacements.push(final_repl.clone());
            }
            if final_repl == original_str {
                // the original is correct, no need to fix anything
                final_replacements.clear();
                break;
            }
        }
        if final_replacements.is_empty() {
            return;
        }
        let original_for_msg = original_str.to_string();
        let mut suggestions = String::new();
        for (k, replacement) in final_replacements.iter().enumerate() {
            if k > 0 {
                suggestions += if k == final_replacements.len() - 1 {
                    &self.separator
                } else {
                    ", "
                };
            }
            suggestions.push_str(&format!("<suggestion>{replacement}</suggestion>"));
        }
        let message = self
            .message_template
            .replace("$match", &original_for_msg)
            .replace("$suggestions", &suggestions);
        matches.extend(rule_match(
            self.ids.rule_index(rule, &to_id(&original_for_msg)),
            tokens[start_index].start_pos,
            tokens[end_index].end_pos(),
            &message,
            &self.short_message,
            final_replacements,
        ).map(|mut m| {
            m.description = Some(
                self.info.description.replace("$match", &original_for_msg),
            );
            m
        }));
        let _ = sentence;
    }
}

/// `AbstractSimpleReplaceRule2.MAX_TOKENS_IN_MULTIWORD`.
const MAX_TOKENS_IN_MULTIWORD: usize = 20;

/// `AbstractSimpleReplaceRule2.isPunctuationStart`.
fn is_punctuation_start(token: &str) -> bool {
    token == "\u{201e}"
        || token == "\u{ab}"
        || token == "\u{2018}"
        || token == "\""
}


#[cfg(test)]
mod tests {
    use super::super::testing::{context, sentence};
    use super::*;

    const DATA: &str =
        "# comment\njai=j'ai\nca=ça|CA\nmalgrés=malgré\nlair|dair=l'air|air\nbon fin=bonne fin\n";

    fn check(tokens: &[&str]) -> Vec<(String, usize, usize, Vec<String>, String)> {
        let (rule, ids) = SimpleReplaceRule::french(&[DATA, "jai=j’ai\n"]).unwrap();
        rule.match_sentence(5, &sentence(tokens), &context())
            .into_iter()
            .map(|m| {
                (
                    ids[m.rule - 6].info().id.clone(),
                    m.from_pos,
                    m.to_pos,
                    m.suggestions,
                    m.message,
                )
            })
            .collect()
    }

    #[test]
    fn unknown_words_with_a_replacement() {
        assert_eq!(
            check(&["Il", " ", "vient", " ", "malgrés", " ", "tout", "."]),
            vec![(
                "FR_SIMPLE_REPLACE_SIMPLE_MALGRÉS".to_string(),
                9,
                17,
                vec!["malgré".to_string()],
                "Vouliez-vous dire « <suggestion>malgré</suggestion> » ?".to_string()
            )]
        );
        // The later file wins; the suggestion takes the capital of the word.
        assert_eq!(
            check(&["Jai", " ", "faim", "."]),
            vec![(
                "FR_SIMPLE_REPLACE_SIMPLE_JAI".to_string(),
                0,
                3,
                vec!["J’ai".to_string()],
                "Vouliez-vous dire « <suggestion>J’ai</suggestion> » ?".to_string()
            )]
        );
        // In capitals: the replacements too, the word itself excepted.
        assert_eq!(
            check(&["CA", " ", "alors", "."]),
            vec![(
                "FR_SIMPLE_REPLACE_SIMPLE_CA".to_string(),
                0,
                2,
                vec!["ÇA".to_string()],
                "Vouliez-vous dire « <suggestion>ÇA</suggestion> » ?".to_string()
            )]
        );
        let found = check(&["dair", " ", "pur", "."]);
        assert_eq!(found[0].0, "FR_SIMPLE_REPLACE_SIMPLE_DAIR");
        assert_eq!(found[0].3, vec!["l'air".to_string(), "air".to_string()]);
    }

    #[test]
    fn skipped_tokens() {
        // Tagged, immunized.
        assert!(check(&["ca/ça/R dem m s", " ", "va", "."]).is_empty());
        assert!(check(&["*jai", " ", "faim", "."]).is_empty());
        let mut s = sentence(&["jai", " ", "faim", "."]);
        s.tokens[1].ignored_by_speller = true;
        let (rule, _) = SimpleReplaceRule::french(&[DATA]).unwrap();
        assert!(rule.match_sentence(0, &s, &context()).is_empty());
    }

    #[test]
    fn data_errors() {
        assert!(SimpleReplaceRule::french(&["mot\n"]).is_err());
        assert!(SimpleReplaceRule::french(&["mot= \n"]).is_err());
        assert!(SimpleReplaceRule::french(&["a=b=c\n"]).is_err());
    }
}
