//! Port of `org.languagetool.rules.DateRangeChecker` (LanguageTool,
//! LGPL-2.1-or-later): keeps the match when the first number of a date
//! range is not before the second one.

use std::collections::HashMap;

use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};

pub(crate) struct DateRangeChecker;

impl RuleFilter for DateRangeChecker {
    fn accept(
        &self,
        m: RuleMatch,
        args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        _pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        _sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        // if something's fishy with the number – ignore it silently, it's
        // not a date range
        let x = args.get("x")?.trim().parse::<i64>().ok()?;
        let y = args.get("y")?.trim().parse::<i64>().ok()?;
        if x >= y {
            return Some(m);
        }
        None
    }
}
