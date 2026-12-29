//! Port of `org.languagetool.rules.en.OrdinalSuffixFilter` (LanguageTool,
//! LGPL-2.1-or-later): the ordinal suffix that matches the number.

use std::collections::HashMap;

use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};

pub(crate) struct OrdinalSuffixFilter;

impl RuleFilter for OrdinalSuffixFilter {
    fn accept(
        &self,
        mut m: RuleMatch,
        _args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        _pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        _sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        let ordinal: String = m
            .suggestions
            .first()
            .map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect())
            .unwrap_or_default();
        let suffix = if ordinal.ends_with("11") || ordinal.ends_with("12") || ordinal.ends_with("13")
        {
            "th"
        } else if ordinal.ends_with('1') {
            "st"
        } else if ordinal.ends_with('2') {
            "nd"
        } else if ordinal.ends_with('3') {
            "rd"
        } else {
            "th"
        };
        m.suggestions = vec![format!("{ordinal}{suffix}")];
        Some(m)
    }
}
