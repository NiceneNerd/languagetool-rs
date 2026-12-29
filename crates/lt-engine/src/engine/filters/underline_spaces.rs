//! Port of `org.languagetool.rules.UnderlineSpacesFilter` (LanguageTool,
//! LGPL-2.1-or-later): extends the match over the whitespace next to it, so
//! the reported span covers the space the rule complains about.

use std::collections::HashMap;

use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};

pub(crate) struct UnderlineSpacesFilter;

impl RuleFilter for UnderlineSpacesFilter {
    fn accept(
        &self,
        mut m: RuleMatch,
        args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        _pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        let underline_spaces = args.get("underlineSpaces")?;
        let text: &str = &sentence.text;
        let is_whitespace = |at: usize| -> bool {
            text[at..].chars().next().is_some_and(char::is_whitespace)
        };
        // `setOffsetPosition`: only the reported offsets change.
        if underline_spaces == "before" || underline_spaces == "both" {
            if m.from_pos >= 1 && is_whitespace(m.from_pos - 1) {
                m.from_pos -= 1;
            }
        }
        if underline_spaces == "after" || underline_spaces == "both" {
            if m.to_pos < text.len() && is_whitespace(m.to_pos) {
                m.to_pos += 1;
            }
        }
        Some(m)
    }
}
