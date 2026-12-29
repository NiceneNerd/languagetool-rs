//! Port of `org.languagetool.rules.en.EnglishSuppressMisspelledSuggestionsFilter`
//! (`org.languagetool.rules.AbstractSuppressMisspelledSuggestionsFilter`,
//! LanguageTool, LGPL-2.1-or-later): drops the match's suggestions that the
//! speller does not know, and the match itself when none is left and
//! `suppressMatch` is not "false".

use std::collections::HashMap;
use std::sync::Arc;

use super::FilterEnv;
use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};

pub(crate) struct EnglishSuppressMisspelledSuggestionsFilter {
    env: Arc<FilterEnv>,
}

impl EnglishSuppressMisspelledSuggestionsFilter {
    pub(crate) fn new(env: Arc<FilterEnv>) -> Self {
        Self { env }
    }

    /// `isMisspelled`: any token of the replacement, cut by the language's
    /// word tokenizer, is misspelled.
    fn is_misspelled(&self, replacement: &str, ctx: &RuleContext) -> bool {
        let Some(speller) = self.env.speller() else {
            return false;
        };
        match self.env.tokenize(replacement) {
            Some(tokens) => tokens.iter().any(|token| speller.is_misspelled(token)),
            None => speller.is_misspelled(replacement),
        }
    }
}

impl RuleFilter for EnglishSuppressMisspelledSuggestionsFilter {
    fn accept(
        &self,
        mut m: RuleMatch,
        args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        _pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        _sentence: &Sentence,
        ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        let suppress_postag = args.get("SuppressPostag");
        let filter_postag = args.get("FilterPostag");
        let check_postag = suppress_postag.is_some() || filter_postag.is_some();
        let mut new_replacements = Vec::with_capacity(m.suggestions.len());
        for replacement in &m.suggestions {
            if self.is_misspelled(replacement, ctx) {
                continue;
            }
            // Tag only replacements that are not misspelled.
            let mut add = true;
            if check_postag {
                if let Some(tagger) = self.env.english_tagger() {
                    let pos = tagger
                        .tag_word(replacement)
                        .readings
                        .iter()
                        .filter_map(|r| r.pos())
                        .collect::<Vec<_>>();
                    if let Some(suppress) = suppress_postag {
                        if pos.iter().any(|p| suppress_matches(suppress, p)) {
                            add = false;
                        }
                    }
                    if let Some(filter) = filter_postag {
                        if !pos.is_empty() && !pos.iter().any(|p| suppress_matches(filter, p)) {
                            add = false;
                        }
                    }
                }
            }
            if add {
                new_replacements.push(replacement.clone());
            }
        }
        let suppress_match = !args
            .get("suppressMatch")
            .is_some_and(|v| v.eq_ignore_ascii_case("false"));
        if new_replacements.is_empty() && suppress_match {
            return None;
        }
        m.suggestions = new_replacements;
        Some(m)
    }
}

/// `AnalyzedTokenReadings.matchesPosTagRegex`: any reading's tag fully
/// matches the regular expression.
fn suppress_matches(regex: &str, pos: &str) -> bool {
    crate::re::compile(regex, crate::re::Flags::default())
        .map(|r| r.is_full_match(pos))
        .unwrap_or(false)
}
