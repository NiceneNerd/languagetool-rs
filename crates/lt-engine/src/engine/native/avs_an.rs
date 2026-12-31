//! Port of `org.languagetool.rules.en.AvsAnRule`: `a` used where `an`
//! belongs (or the other way round), decided by `AvsAnData`'s word lists
//! (LanguageTool, LGPL-2.1-or-later).

use std::sync::Arc;

use super::super::checker::NativeRule;
use super::super::rule::{RuleContext, RuleInfo, RuleMatch};
use super::super::strtools;
use super::super::token::Sentence;
use super::{rule_info, rule_match, MISC_EN};
use crate::re::{self, Flags, Regex};

const DESC: &str = "Use of 'a' vs. 'an'";
const SHORT: &str = "Wrong article";

/// `AvsAnRule`'s patterns.
const DASH_QUOTE: &str = "[-']";
const CLEANUP: &str = "[^αa-zA-Z0-9.;,:']";
const DELIM: &str = "[-\"“'‘()\\[\\]]+";
const AN_PREFIXES: &str = "^(unidentif|uni[mn])[a-z]+$";
const AN_EXCEPTION_PREFIXES: &str = "^(eu|one|uni|u[rst][aeiou])[a-z]*$";

pub struct AvsAnRule {
    info: RuleInfo,
    requires_a: Vec<String>,
    requires_an: Vec<String>,
    dash_quote: Arc<Regex>,
    cleanup: Arc<Regex>,
    delim: Arc<Regex>,
    an_prefixes: Arc<Regex>,
    an_exception_prefixes: Arc<Regex>,
}

fn load_set(content: &str) -> Vec<String> {
    // `AvsAnData.loadWords`: `*word` is case-sensitive, the rest lowercase.
    let mut set = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('*') {
            set.push(rest.to_string());
        } else {
            set.push(line.to_lowercase());
        }
    }
    set
}

impl AvsAnRule {
    pub fn new(dir: &std::path::Path) -> std::io::Result<AvsAnRule> {
        let det_a = std::fs::read_to_string(dir.join("det_a.txt"))?;
        let det_an = std::fs::read_to_string(dir.join("det_an.txt"))?;
        let pattern = |src: &str| re::compile(src, Flags::default()).expect("valid pattern");
        // `AvsAnRule`: `setCategory(MISC)`, `setLocQualityIssueType(Misspelling)`.
        let mut info = rule_info("EN_A_VS_AN", DESC, &MISC_EN, "misspelling");
        // `AvsAnRule.estimateContextForSureMatch`.
        info.context_estimate = Some(1);
        // `AvsAnRule`: `setUrl(Tools.getUrl(...))`.
        info.url = Some("https://languagetool.org/insights/post/indefinite-articles/".to_string());
        Ok(AvsAnRule {
            info,
            requires_a: load_set(&det_a),
            requires_an: load_set(&det_an),
            dash_quote: pattern(DASH_QUOTE),
            cleanup: pattern(CLEANUP),
            delim: pattern(DELIM),
            an_prefixes: pattern(AN_PREFIXES),
            an_exception_prefixes: pattern(AN_EXCEPTION_PREFIXES),
        })
    }

    /// `AvsAnRule.getCorrectDeterminerFor`. `(word, whitespace_before)` in
    /// the place of the `AnalyzedTokenReadings`.
    fn determiner_for(&self, orig_word: &str, whitespace_before: bool) -> Determiner {
        let mut determiner = Determiner::Unknown;
        // dashQuotePattern.split(word): for "one-way" only "one" is relevant
        let parts: Vec<&str> = orig_word.split(['-', '\'']).collect();
        let mut word = if !parts.is_empty() && !parts[0].eq_ignore_ascii_case("a") {
            parts[0].to_string()
        } else {
            orig_word.to_string()
        };
        let an_prefix_hit = {
            let chars: Vec<char> = orig_word.chars().collect();
            self.an_prefixes.full_match_chars(&chars).is_some()
        };
        let an_exception_hit = {
            let chars: Vec<char> = orig_word.chars().collect();
            self.an_exception_prefixes.full_match_chars(&chars).is_some()
        };
        // e.g. 'a- or anti- are prefixes'; >>an "industry party"<<
        if whitespace_before || word != "-" {
            let chars: Vec<char> = word.chars().collect();
            let cleaned: String = if self.cleanup.full_match_chars(&chars).is_some() {
                String::new()
            } else {
                chars
                    .iter()
                    .copied()
                    .filter(|c| {
                        *c == 'α'
                            || c.is_ascii_alphanumeric()
                            || matches!(c, '.' | ';' | ',' | ':' | '\'')
                    })
                    .collect()
            };
            word = cleaned;
            if word.is_empty() {
                return Determiner::Unknown;
            }
        }
        let lower = word.to_lowercase();
        if self.requires_a.iter().any(|w| *w == lower || *w == word) {
            determiner = Determiner::A;
        }
        if self.requires_an.iter().any(|w| *w == lower || *w == word) {
            determiner = match determiner {
                Determiner::A => Determiner::AOrAn,
                _ => Determiner::An,
            };
        }
        if let Determiner::Unknown = determiner {
            let first = word.chars().next().unwrap_or(' ');
            let chars: Vec<char> = word.chars().collect();
            if strtools::is_all_uppercase(&word) || strtools::is_mixed_case(&word) {
                // we don't know how all-uppercase words (often abbreviations)
                // are pronounced
                Determiner::Unknown
            } else if an_prefix_hit {
                Determiner::An
            } else if is_vowel(first) && !an_exception_hit {
                Determiner::An
            } else {
                Determiner::A
            }
        } else {
            determiner
        }
    }
}

enum Determiner {
    Unknown,
    A,
    An,
    AOrAn,
}

fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}

impl NativeRule for AvsAnRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn match_sentence(
        &self,
        rule: usize,
        sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        {
            let mut matches = Vec::new();
            // `sentence.getTokensWithoutWhitespace()`, token 0 = SENT_START.
            let tokens = sentence.non_ws_tokens();
            let mut prev_token_index = 0usize;
            for i in 1..tokens.len() {
                let token = tokens[i];
                let prev_token_str = if prev_token_index > 0 {
                    Some(&*tokens[prev_token_index].token)
                } else {
                    None
                };
                let is_sentence_start = prev_token_index == 1;
                let (equals_a, equals_an) = match prev_token_str {
                    None => (false, false),
                    Some(prev) => {
                        if is_sentence_start {
                            ("a".eq_ignore_ascii_case(prev), "an".eq_ignore_ascii_case(prev))
                        } else {
                            (prev == "a", prev == "an")
                        }
                    }
                };
                if equals_a || equals_an {
                    let determiner = self.determiner_for(&token.token, token.whitespace_before);
                    let mut msg = None;
                    if let Some(prev) = prev_token_str {
                        if equals_a && matches!(determiner, Determiner::An) {
                            let replacement = if strtools::starts_with_uppercase(prev) {
                                "An"
                            } else {
                                "an"
                            };
                            msg = Some(format!(
                                "Use <suggestion>{replacement}</suggestion> instead of '{prev}' \
if the following word starts with a vowel sound, e.g. 'an article', 'an hour'."
                            ));
                        } else if equals_an && matches!(determiner, Determiner::A) {
                            let replacement = if strtools::starts_with_uppercase(prev) {
                                "A"
                            } else {
                                "a"
                            };
                            msg = Some(format!(
                                "Use <suggestion>{replacement}</suggestion> instead of '{prev}' \
if the following word doesn't start with a vowel sound, e.g. 'a sentence', 'a university'."
                            ));
                        }
                    }
                    if let Some(msg) = msg {
                        let replacement = if equals_a { "an" } else { "a" };
                        matches.extend(rule_match(
                            rule,
                            tokens[prev_token_index].start_pos,
                            tokens[prev_token_index].end_pos(),
                            &msg,
                            SHORT,
                            vec![replacement.to_string()],
                        ));
                    }
                }
                let next_token = tokens.get(i + 1).map(|t| &*t.token).unwrap_or("");
                if token.has_pos_tag("DT") {
                    prev_token_index = i;
                } else if next_token.chars().count() > 1
                    && self.delim.is_full_match(&token.token)
                {
                    // skip e.g. the quote in >>an "industry party"<<
                } else {
                    prev_token_index = 0;
                }
            }
            matches
        }
    }
}
