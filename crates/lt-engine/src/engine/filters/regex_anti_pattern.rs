//! Port of `org.languagetool.rules.patterns.RegexAntiPatternFilter`
//! (LanguageTool, LGPL-2.1-or-later): drops the match when any of the
//! `|`-separated antipattern regexes matches the sentence with partial
//! overlap.

use std::collections::HashMap;

use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};
use crate::re::{self, Flags};

pub(crate) struct RegexAntiPatternFilter;

impl RuleFilter for RegexAntiPatternFilter {
    fn accept(
        &self,
        m: RuleMatch,
        args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        _pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        let anti_pattern_str = args.get("antipatterns")?;
        let text: &str = &sentence.text;
        let chars: Vec<char> = text.chars().collect();
        for anti_pattern in anti_pattern_str.split('|') {
            let Ok(pattern) = re::compile(anti_pattern, Flags::default()) else {
                continue;
            };
            let mut start = 0usize;
            while let Some(caps) = pattern.find_chars(&chars, start) {
                let Some((s, e)) = caps.spans[0] else {
                    break;
                };
                // char offsets -> the match's are byte offsets
                let byte_start = text.char_indices().nth(s).map(|(b, _)| b)?;
                let byte_end = if e >= chars.len() {
                    text.len()
                } else {
                    text.char_indices().nth(e).map(|(b, _)| b)?
                };
                // partial overlap is enough to filter out a match
                let overlaps = (byte_start <= m.to_pos && byte_end >= m.to_pos)
                    || (byte_start <= m.from_pos && byte_end >= m.from_pos);
                if overlaps {
                    return None;
                }
                start = if e > s { e } else { e + 1 };
            }
        }
        Some(m)
    }
}
