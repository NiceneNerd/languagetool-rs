//! Port of `org.languagetool.rules.PartialPosTagFilter` and the English
//! `NoDisambiguationEnglishPartialPosTagFilter` (LanguageTool,
//! LGPL-2.1-or-later): a disambiguation-rule filter that re-tags part of a
//! token and keeps the rule when the partial token has a required tag.

use std::collections::HashMap;
use std::sync::Arc;

use super::FilterEnv;
use crate::engine::rule::{RuleContext, RuleFilter, RuleMatch};
use crate::engine::token::{Readings, Sentence};
use crate::re::{self, Flags};

pub(crate) struct NoDisambiguationPartialPosTagFilter {
    env: Arc<FilterEnv>,
}

impl NoDisambiguationPartialPosTagFilter {
    pub(crate) fn new(env: Arc<FilterEnv>) -> NoDisambiguationPartialPosTagFilter {
        NoDisambiguationPartialPosTagFilter { env }
    }
}

impl RuleFilter for NoDisambiguationPartialPosTagFilter {
    fn accept(
        &self,
        m: RuleMatch,
        args: &HashMap<String, String>,
        _pattern_token_pos: usize,
        pattern_tokens: &[&Readings],
        _token_positions: &[usize],
        _sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Option<RuleMatch> {
        let no = super::parse_int(args.get("no")?)?;
        let pattern_src = args.get("regexp")?;
        let required = args.get("postag_regexp")?;
        let negate_pos = args.contains_key("negate_pos");
        let two_groups = args.contains_key("two_groups_regexp");
        let prefix = args.get("prefix").map(String::as_str).unwrap_or("");
        let suffix = args.get("suffix").map(String::as_str).unwrap_or("");

        if no == 0 {
            return None; // Java: ArrayIndexOutOfBounds → rule misconfigured
        }
        let index = usize::try_from(no - 1).ok()?;
        let token_text = &pattern_tokens.get(index)?.token;
        let token = format!("{prefix}{token_text}{suffix}");

        let pattern = re::compile(pattern_src, Flags::default()).ok()?;
        let chars: Vec<char> = token.chars().collect();
        let matcher = pattern.full_match_chars(&chars)?;
        if !two_groups && pattern.group_count() != 1 {
            return None; // Java throws; the rule is misconfigured
        }
        if two_groups && pattern.group_count() != 2 {
            return None;
        }
        let mut partial = matcher.get(&chars, 1).unwrap_or_default();
        if two_groups {
            partial.push_str(&matcher.get(&chars, 2).unwrap_or_default());
        }

        // NoDisambiguationEnglishPartialPosTagFilter.tag: the tagger only.
        let tags: Readings = self.env.english_tagger()?.tag_word(&partial);
        if partial_tag_has_required_tag(&tags, required, negate_pos) {
            Some(m)
        } else {
            None
        }
    }
}

/// `PartialPosTagFilter.partialTagHasRequiredTag` (Java's `matches()`: a
/// full match).
fn partial_tag_has_required_tag(tags: &Readings, required: &str, negate_pos: bool) -> bool {
    let pattern = match re::compile(required, Flags::default()) {
        Ok(p) => p,
        Err(_) => return false,
    };
    let mut postag_count = 0;
    for reading in &tags.readings {
        if let Some(postag) = reading.pos() {
            if negate_pos {
                postag_count += 1;
                if pattern.is_full_match(postag) {
                    return false;
                }
            } else if pattern.is_full_match(postag) {
                return true;
            }
        }
    }
    postag_count != 0 && negate_pos
}
