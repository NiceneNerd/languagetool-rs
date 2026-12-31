//! Running the rules over analysed sentences and keeping the matches worth
//! showing: what `JLanguageTool.check` does after the analysis.
//!
//! * rules that are off by default, in a category that is off, tagged `picky`
//!   or reserved to a tone are not reported at the default level;
//! * rules with `min_prev_matches` only report from their n-th occurrence
//!   (`RepeatedPatternRuleTransformer`);
//! * of two overlapping matches of one rule group only the first is kept
//!   (`SameRuleGroupFilter`), and of two overlapping matches of different
//!   rules the one with the higher priority (`CleanOverlappingFilter`).

use std::collections::HashMap;

use super::french;
use super::fx::FxMap;
use super::rule::{PatternRule, RegexRule, RuleContext, RuleInfo, RuleMatch};
use super::token::{Sentence, SENTENCE_END};

/// A rule written in code rather than in the XML rule files.
pub trait NativeRule: Send + Sync {
    fn info(&self) -> &RuleInfo;

    /// Matches in one sentence, with byte positions relative to the sentence.
    fn match_sentence(
        &self,
        _rule: usize,
        _sentence: &Sentence,
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        Vec::new()
    }

    /// A `TextLevelRule` sees all the sentences at once and returns byte
    /// positions relative to the text (the sentences' texts joined).
    fn is_text_level(&self) -> bool {
        false
    }

    fn match_text(
        &self,
        _rule: usize,
        _sentences: &[Sentence],
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        Vec::new()
    }

    /// A rule that only lends its id to the matches of another rule
    /// (`SpecificIdRule`): it is never run.
    fn never_matches(&self) -> bool {
        false
    }
}

pub enum CheckRule {
    Pattern(PatternRule),
    Regex(RegexRule),
    Native(Box<dyn NativeRule>),
}

impl CheckRule {
    pub fn info(&self) -> &RuleInfo {
        match self {
            CheckRule::Pattern(r) => &r.info,
            CheckRule::Regex(r) => &r.info,
            CheckRule::Native(r) => r.info(),
        }
    }

    /// `Rule.estimateContextForSureMatch`: how many tokens after the match
    /// are needed to be sure (`-1`: only a sentence end will do). What the
    /// server reports as `contextForSureMatch`, and what makes a match
    /// ignorable in an incomplete sentence.
    pub fn estimate_context_for_sure_match(&self) -> i32 {
        match self {
            CheckRule::Pattern(r) => {
                let mut extend_after_marker = 0i32;
                let mut marker_seen = false;
                for token in &r.rule.pattern.tokens {
                    if marker_seen && !token.inside_marker {
                        extend_after_marker += 1;
                    }
                    if token
                        .pos
                        .as_ref()
                        .and_then(|p| p.pos_tag.as_deref())
                        .is_some_and(|tag| tag == SENTENCE_END)
                    {
                        // e.g. for DT_JJ_NO_NOUN and all rules that match the
                        // sentence end
                        extend_after_marker += 1;
                    }
                    if token.inside_marker {
                        marker_seen = true;
                    }
                    if token.skip == -1 {
                        return -1;
                    }
                    extend_after_marker += token.skip;
                }
                let mut longest_anti_pattern = 0i32;
                let mut longest_skip = 0i32;
                for anti in &r.anti_patterns {
                    longest_anti_pattern =
                        longest_anti_pattern.max(anti.rule.pattern.tokens.len() as i32);
                    for token in &anti.rule.pattern.tokens {
                        if token.skip == -1 {
                            return -1;
                        }
                        longest_skip = longest_skip.max(token.skip);
                    }
                }
                extend_after_marker + longest_anti_pattern.max(longest_anti_pattern + longest_skip)
            }
            // The native rules carry the estimate of their Java class (the
            // text-level rules: -1; the word repetition and a/an rules: 1).
            CheckRule::Native(r) => r.info().context_estimate.unwrap_or(0),
            // A regex rule (`RegexPatternRule`) can only be sure at the
            // sentence end.
            CheckRule::Regex(_) => -1,
        }
    }

    fn match_sentence(
        &self,
        index: usize,
        sentence: &Sentence,
        ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        match self {
            CheckRule::Pattern(r) => r.match_sentence(index, sentence, ctx),
            CheckRule::Regex(r) => r.match_sentence(index, sentence, ctx),
            CheckRule::Native(r) => r.match_sentence(index, sentence, ctx),
        }
    }
}

/// A match in the checked text. `from`/`to` are UTF-16 offsets, as in
/// LanguageTool (its filters compare lengths in these units).
#[derive(Clone, Debug)]
pub struct Found {
    pub rule: usize,
    pub from: usize,
    pub to: usize,
    pub from_byte: usize,
    pub to_byte: usize,
    pub message: String,
    pub short_message: String,
    pub suggestions: Vec<String>,
    pub original: String,
    /// `RuleMatch.getSpecificRuleId`: the id the rule overrides per match
    /// (`None`: the rule's own id).
    pub specific_id: Option<String>,
    /// Per-suggestion metadata; empty when the rule sets none.
    pub suggestion_meta: Vec<super::rule::SuggestionMeta>,
    /// The match's own URL, over the rule's (`RuleMatch.setUrl`).
    pub url: Option<String>,
    /// The match's own description, over the rule's.
    pub description: Option<String>,
}

/// How to walk the text-level rules, in LanguageTool's rule order.
enum TextRule {
    Native(usize),
    /// Rules of one group that share `min_prev_matches`.
    Repeated(Vec<usize>),
}

pub struct Checker {
    pub rules: Vec<CheckRule>,
    pub ctx: RuleContext,
    /// The rules run and reported at the default level.
    selection: Selection,
    /// The same at the `picky` level (the rules tagged `picky` run too).
    picky_selection: Option<Selection>,
    priority: Vec<i32>,
    picky: Vec<bool>,
    /// `English.filterRuleMatches` is applied after the rule-group filter.
    english: bool,
}

/// The part of a [`Checker`] that depends on the rule level: which rules
/// run, in what order, and the index that narrows the candidates.
#[derive(Default)]
struct Selection {
    /// Reported at this level.
    active: Vec<bool>,
    text_rules: Vec<TextRule>,
    sentence_rules: Vec<usize>,
    index: RuleIndex,
}

/// Which sentence rules can match a sentence at all (`RuleSet`): a rule
/// whose pattern requires one of a few words or lemmas is only tried on the
/// sentences that contain one of them.
#[derive(Default)]
struct RuleIndex {
    /// Positions in `sentence_rules` of the rules without such a requirement.
    unhinted: Vec<u32>,
    by_token: FxMap<Box<str>, Vec<u32>>,
    by_lemma: FxMap<Box<str>, Vec<u32>>,
}

impl RuleIndex {
    fn build(rules: &[CheckRule], sentence_rules: &[usize]) -> RuleIndex {
        let mut index = RuleIndex::default();
        for (position, &i) in sentence_rules.iter().enumerate() {
            let position = position as u32;
            let hint = match &rules[i] {
                // Any hint is a necessary condition: take the most selective.
                CheckRule::Pattern(r) => r
                    .rule
                    .pattern
                    .token_hints
                    .iter()
                    .min_by_key(|h| h.lower_case_values.len()),
                _ => None,
            };
            match hint {
                Some(h) => {
                    let map = if h.inflected {
                        &mut index.by_lemma
                    } else {
                        &mut index.by_token
                    };
                    for value in &h.lower_case_values {
                        map.entry(Box::from(value.as_str()))
                            .or_default()
                            .push(position);
                    }
                }
                None => index.unhinted.push(position),
            }
        }
        index
    }

    /// Positions in `sentence_rules` of the rules worth trying, in order.

    fn candidates(&self, sentence: &Sentence, n_rules: usize) -> Vec<u32> {
        let mut wanted = vec![false; n_rules];
        for &p in &self.unhinted {
            wanted[p as usize] = true;
        }
        for key in sentence.token_offsets.keys() {
            if let Some(list) = self.by_token.get(key.as_str()) {
                for &p in list {
                    wanted[p as usize] = true;
                }
            }
        }
        for key in sentence.lemma_offsets.keys() {
            if let Some(list) = self.by_lemma.get(key.as_str()) {
                for &p in list {
                    wanted[p as usize] = true;
                }
            }
        }
        (0..n_rules as u32)
            .filter(|&p| wanted[p as usize])
            .collect()
    }
}

/// `JLanguageTool.ignoreRule` with no user choice, then
/// `isRuleActiveForLevelAndToneTags` at the default level.
pub fn is_active_by_default(info: &RuleInfo) -> bool {
    if info.category_default_off || info.default_off || info.default_temp_off {
        return false;
    }
    if info.tags.iter().any(|t| t == "picky") {
        return false;
    }
    !(info.goal_specific && !info.tone_tags.is_empty())
}

impl Checker {
    /// Diagnostics: is the rule at this index active?
    pub fn is_active_pub(&self, index: usize) -> bool {
        self.selection.active.get(index).copied().unwrap_or(false)
    }

    /// Does the rule carry the `picky` tag (active only at the picky level)?
    pub fn is_picky(&self, index: usize) -> bool {
        self.picky.get(index).copied().unwrap_or(false)
    }

    /// `Rule.estimateContextForSureMatch` of the rule at this index.
    pub fn estimate_context_for_sure_match(&self, index: usize) -> i32 {
        self.rules
            .get(index)
            .map(|r| r.estimate_context_for_sure_match())
            .unwrap_or(0)
    }

    /// Diagnostics: the candidate sentence rules of one sentence.
    pub fn candidates_pub(&self, sentence: &Sentence) -> Vec<u32> {
        self.selection
            .index
            .candidates(sentence, self.selection.sentence_rules.len())
            .into_iter()
            .map(|p| self.selection.sentence_rules[p as usize] as u32)
            .collect()
    }

    /// The English checker: applies `English.filterRuleMatches` (the
    /// whitespace fix for contraction spans).
    pub fn new_english(rules: Vec<CheckRule>, ctx: RuleContext) -> Checker {
        let mut checker = Checker::new(rules, ctx);
        checker.english = true;
        checker
    }

    /// `rules` in LanguageTool's order: native rules, then the rule files.
    /// The rules LanguageTool runs at its default level are active.
    pub fn new(rules: Vec<CheckRule>, ctx: RuleContext) -> Checker {
        let priority: Vec<i32> = rules
            .iter()
            .map(|r| crate::engine::english_prio::rule_priority(r.info()))
            .collect();
        let picky: Vec<bool> = rules
            .iter()
            .map(|r| r.info().tags.iter().any(|t| t == "picky"))
            .collect();
        let mut checker = Checker {
            rules,
            ctx,
            selection: Selection::default(),
            picky_selection: None,
            priority,
            picky,
            english: false,
        };
        checker.select(|_, by_default| by_default);
        // `isRuleActiveForLevelAndToneTags` at the picky level: the rules
        // tagged `picky` run as well (the off switches still apply).
        checker.picky_selection = Some(Self::build_selection(&checker.rules, |info, _| {
            !(info.category_default_off || info.default_off || info.default_temp_off)
                && !(info.goal_specific && !info.tone_tags.is_empty())
        }));
        checker
    }

    /// Choose the rules that report: `keep(rule, active by default)`.
    pub fn select(&mut self, keep: impl Fn(&RuleInfo, bool) -> bool) {
        self.selection = Self::build_selection(&self.rules, keep);
    }

    fn build_selection(
        rules: &[CheckRule],
        keep: impl Fn(&RuleInfo, bool) -> bool,
    ) -> Selection {
        let active: Vec<bool> = rules
            .iter()
            .map(|r| keep(r.info(), is_active_by_default(r.info())))
            .collect();
        let mut text_rules: Vec<TextRule> = Vec::new();
        let mut repeated: Vec<(String, Vec<usize>)> = Vec::new();
        let mut group_of: HashMap<String, usize> = HashMap::new();
        let mut sentence_rules: Vec<usize> = Vec::new();
        for (i, rule) in rules.iter().enumerate() {
            match rule {
                CheckRule::Native(r) => {
                    if !active[i] || r.never_matches() {
                        continue;
                    }
                    if r.is_text_level() {
                        text_rules.push(TextRule::Native(i));
                    } else {
                        sentence_rules.push(i);
                    }
                }
                _ => {
                    if rule.info().min_prev_matches > 0 {
                        // A repeated rule runs even when off: its matches
                        // count, they are only not reported.
                        let id = rule.info().id.clone();
                        let g = *group_of.entry(id.clone()).or_insert_with(|| {
                            repeated.push((id, Vec::new()));
                            repeated.len() - 1
                        });
                        repeated[g].1.push(i);
                    } else if active[i] {
                        sentence_rules.push(i);
                    }
                }
            }
        }
        text_rules.extend(
            repeated
                .into_iter()
                .map(|(_, members)| TextRule::Repeated(members)),
        );
        let index = RuleIndex::build(rules, &sentence_rules);
        Selection {
            active,
            text_rules,
            sentence_rules,
            index,
        }
    }

    pub fn info(&self, rule: usize) -> &RuleInfo {
        self.rules[rule].info()
    }

    /// All the matches of a text given as analysed sentences, filtered as
    /// LanguageTool does at the default level.
    pub fn check(&self, sentences: &[Sentence]) -> Vec<Found> {
        self.check_selection(sentences, &self.selection)
    }

    /// The same at the default (`picky = false`) or the picky level.
    pub fn check_level(&self, sentences: &[Sentence], picky: bool) -> Vec<Found> {
        match (&self.picky_selection, picky) {
            (Some(selection), true) => self.check_selection(sentences, selection),
            _ => self.check(sentences),
        }
    }

    fn check_selection(&self, sentences: &[Sentence], selection: &Selection) -> Vec<Found> {
        // Sentence start offsets, in bytes and in UTF-16 units.
        let mut starts: Vec<(usize, usize)> = Vec::with_capacity(sentences.len() + 1);
        let (mut b, mut u) = (0usize, 0usize);
        for s in sentences {
            starts.push((b, u));
            b += s.text.len();
            u += s.text.encode_utf16().count();
        }
        starts.push((b, u));

        let found_in = |m: RuleMatch, si: usize| -> Found {
            let text: &str = &sentences[si].text;
            let (sb, su) = starts[si];
            let from16 = text[..m.from_pos].encode_utf16().count();
            let len16 = text[m.from_pos..m.to_pos].encode_utf16().count();
            Found {
                rule: m.rule,
                from: su + from16,
                to: su + from16 + len16,
                from_byte: sb + m.from_pos,
                to_byte: sb + m.to_pos,
                message: m.message,
                short_message: m.short_message,
                suggestions: m.suggestions,
                original: m.original_error_str,
                specific_id: m.specific_id,
                suggestion_meta: m.suggestion_meta,
                url: m.url,
                description: m.description,
            }
        };
        // A text-relative byte position -> (sentence, sentence-relative).
        let locate = |pos: usize| -> (usize, usize) {
            let si = match starts.binary_search_by(|(sb, _)| sb.cmp(&pos)) {
                Ok(i) => i.min(sentences.len().saturating_sub(1)),
                Err(i) => i.saturating_sub(1),
            };
            (si, pos - starts[si].0)
        };

        let mut all: Vec<Found> = Vec::new();
        for text_rule in &selection.text_rules {
            match text_rule {
                TextRule::Native(i) => {
                    let CheckRule::Native(rule) = &self.rules[*i] else {
                        continue;
                    };
                    for m in rule.match_text(*i, sentences, &self.ctx) {
                        if sentences.is_empty() {
                            continue;
                        }
                        let (si, from) = locate(m.from_pos);
                        let (sb, su) = starts[si];
                        let text: &str = &sentences[si].text;
                        // A text-level match may run over several sentences.
                        let from16 = su + text[..from.min(text.len())].encode_utf16().count();
                        let mut to16 = from16;
                        let mut pos = m.from_pos;
                        let mut sj = si;
                        while pos < m.to_pos && sj < sentences.len() {
                            let t: &str = &sentences[sj].text;
                            let a = pos - starts[sj].0;
                            let z = (m.to_pos - starts[sj].0).min(t.len());
                            to16 += t[a..z].encode_utf16().count();
                            pos = starts[sj].0 + z;
                            sj += 1;
                        }
                        let _ = sb;
                        all.push(Found {
                            rule: m.rule,
                            from: from16,
                            to: to16,
                            from_byte: m.from_pos,
                            to_byte: m.to_pos,
                            message: m.message,
                            short_message: m.short_message,
                            suggestions: m.suggestions,
                            original: m.original_error_str,
                            specific_id: m.specific_id,
                            suggestion_meta: m.suggestion_meta,
                            url: m.url,
                            description: m.description,
                        });
                    }
                }
                TextRule::Repeated(members) => {
                    self.repeated(members, sentences, &found_in, &mut all)
                }
            }
        }
        for (si, sentence) in sentences.iter().enumerate() {
            let mut matches: Vec<RuleMatch> = Vec::new();
            for p in selection.index.candidates(sentence, selection.sentence_rules.len()) {
                let i = selection.sentence_rules[p as usize];
                matches.extend(self.rules[i].match_sentence(i, sentence, &self.ctx));
            }
            if matches.is_empty() {
                continue;
            }
            let found: Vec<Found> = matches.into_iter().map(|m| found_in(m, si)).collect();
            all.extend(self.same_rule_group_filter(found));
        }
        if all.is_empty() {
            return all;
        }
        all.retain(|m| selection.active[m.rule]);
        let all = self.same_rule_group_filter(all);
        if self.english {
            let all = self.fix_contraction_whitespace(all);
            self.clean_overlapping(all)
        } else {
            self.clean_overlapping(all)
        }
    }

    /// `English.filterRuleMatches`: a suggestion for a contraction span
    /// that drops the apostrophe part gets the leading whitespace back.
    fn fix_contraction_whitespace(&self, mut matches: Vec<Found>) -> Vec<Found> {
        for m in &mut matches {
            let error_str = m.original.clone();
            if error_str.encode_utf16().count() <= 2 {
                continue;
            }
            let mut replacement = std::mem::take(&mut m.suggestions);
            for s in &mut replacement {
                if error_str.starts_with('\'')
                    && !s.starts_with('\'')
                    && !s.starts_with('’')
                    && !s.starts_with(' ')
                {
                    *s = format!(" {s}");
                }
                if error_str.starts_with("n't")
                    && !s.starts_with("n't")
                    && !s.starts_with("n’t")
                {
                    *s = format!(" {s}");
                }
            }
            m.suggestions = replacement;
        }
        matches
    }

    /// `RepeatedPatternRule.match`.
    fn repeated(
        &self,
        members: &[usize],
        sentences: &[Sentence],
        found_in: &dyn Fn(RuleMatch, usize) -> Found,
        out: &mut Vec<Found>,
    ) {
        const DEFAULT_MAX_DISTANCE_TOKENS: i32 = 60;
        let mut offset_tokens = 0usize;
        let mut prev_from_token = 0usize;
        let mut prev_matches = 0i32;
        let mut distances: Vec<i64> = Vec::new();
        for (si, s) in sentences.iter().enumerate() {
            let mut sentence_matches: Vec<RuleMatch> = Vec::new();
            for &i in members {
                sentence_matches.extend(self.rules[i].match_sentence(i, s, &self.ctx));
            }
            // SameRuleGroupFilter, on sentence positions.
            sentence_matches.sort_by_key(|m| m.from_pos);
            let mut kept: Vec<RuleMatch> = Vec::new();
            let mut i = 0;
            while i < sentence_matches.len() {
                let m = sentence_matches[i].clone();
                while i + 1 < sentence_matches.len() && {
                    let next = &sentence_matches[i + 1];
                    m.from_pos <= next.to_pos
                        && m.to_pos >= next.from_pos
                        && self.info(m.rule).id == self.info(next.rule).id
                } {
                    i += 1;
                }
                kept.push(m);
                i += 1;
            }
            let n_tokens = s.len();
            for m in kept {
                let mut from_token = 0usize;
                while from_token < n_tokens && s.tok(from_token).start_pos < m.from_pos {
                    from_token += 1;
                }
                from_token += offset_tokens;
                let info = self.info(m.rule);
                let mut max_distance = info.distance_tokens;
                if max_distance < 1 {
                    max_distance = DEFAULT_MAX_DISTANCE_TOKENS * info.min_prev_matches;
                }
                distances.push(from_token as i64 - prev_from_token as i64);
                let min_prev = info.min_prev_matches;
                let distance_ok = {
                    let size = distances.len();
                    let mut distance = 0i64;
                    let mut k = 0usize;
                    while (k as i32) < min_prev && k < size {
                        distance += distances[size - 1 - k];
                        k += 1;
                    }
                    distance < max_distance as i64
                };
                if prev_matches >= min_prev && distance_ok {
                    out.push(found_in(m, si));
                }
                prev_from_token = from_token;
                prev_matches += 1;
            }
            offset_tokens += n_tokens.saturating_sub(1);
        }
    }

    /// `SameRuleGroupFilter`: sorted by start, a match swallows the following
    /// ones of its rule group that touch it.
    fn same_rule_group_filter(&self, mut matches: Vec<Found>) -> Vec<Found> {
        matches.sort_by_key(|m| m.from);
        let mut out: Vec<Found> = Vec::with_capacity(matches.len());
        let mut i = 0;
        while i < matches.len() {
            let m = &matches[i];
            let mut j = i;
            while j + 1 < matches.len() && {
                let next = &matches[j + 1];
                m.from <= next.to
                    && m.to >= next.from
                    && self.info(m.rule).id == self.info(next.rule).id
            } {
                j += 1;
            }
            out.push(matches[i].clone());
            i = j + 1;
        }
        out
    }

    /// `CleanOverlappingFilter`.
    fn clean_overlapping(&self, matches: Vec<Found>) -> Vec<Found> {
        const NEGATIVE_CONSTANT: i64 = i32::MIN as i64 + 10000;
        let mut clean: Vec<Found> = Vec::with_capacity(matches.len());
        let mut prev: Option<Found> = None;
        for m in matches {
            let Some(p) = prev.as_ref() else {
                prev = Some(m);
                continue;
            };
            let mut duplicate_suggestion = false;
            if let (Some(suggestion), Some(prev_suggestion)) =
                (m.suggestions.first(), p.suggestions.first())
            {
                if m.from == p.to && prev_suggestion.ends_with(',') && suggestion.starts_with(", ")
                {
                    duplicate_suggestion = true;
                }
                let inner_space = |s: &str| s.find(' ').is_some_and(|i| i > 0);
                if inner_space(suggestion) && inner_space(prev_suggestion) && m.from == p.to + 1 {
                    let parts: Vec<&str> = java_split_space(suggestion);
                    let parts_prev: Vec<&str> = java_split_space(prev_suggestion);
                    if parts_prev.len() > 1 && parts.len() > 1 && parts_prev[1] == parts[0] {
                        duplicate_suggestion = true;
                    }
                }
            }
            if m.from >= p.to && !duplicate_suggestion {
                clean.push(prev.take().unwrap());
                prev = Some(m);
                continue;
            }
            let mut current = self.priority[m.rule] as i64;
            if self.picky[m.rule] {
                current += NEGATIVE_CONSTANT;
            }
            let mut previous = self.priority[p.rule] as i64;
            if self.picky[p.rule] {
                previous += NEGATIVE_CONSTANT;
            }
            // If both matches only change punctuation, prefer the rule that
            // participates in "correct all errors at once".
            let current_punct_only = is_punctuation_only_change(&m);
            let prev_punct_only = is_punctuation_only_change(&p);
            if current_punct_only && prev_punct_only {
                let current_all_at_once = is_included_in_errors_corrected_all_at_once(self.info(m.rule).id.as_str());
                let prev_all_at_once = is_included_in_errors_corrected_all_at_once(self.info(p.rule).id.as_str());
                if current_all_at_once != prev_all_at_once {
                    if current_all_at_once {
                        if current < previous {
                            current = previous + 1;
                        }
                    } else if previous < current {
                        previous = current + 1;
                    }
                }
            }
            if current == previous {
                current = (m.to - m.from) as i64;
                previous = (p.to - p.from) as i64;
            }
            if current == previous {
                current += 1; // the later one wins
            }
            if current > previous {
                prev = Some(m);
            }
        }
        if let Some(p) = prev {
            clean.push(p);
        }
        clean
    }
}

/// Java's `String.split(" ")`: trailing empty strings are dropped.
fn java_split_space(s: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = s.split(' ').collect();
    while parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    parts
}

/// `CleanOverlappingFilter.isPunctuationOnlyChange`: the first suggestion
/// differs from the error only in non-letter characters.
fn is_punctuation_only_change(m: &Found) -> bool {
    let Some(replacement) = m.suggestions.first() else {
        return false;
    };
    let original = &m.original;
    if original.is_empty() || replacement == original {
        return false;
    }
    let keep = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect()
    };
    // Java's Character.isLetterOrDigit covers all scripts; the ASCII filter
    // is what the English rule set needs in practice.
    let normalized_original: String = original.chars().filter(|c| c.is_alphanumeric()).collect();
    let normalized_replacement: String = replacement.chars().filter(|c| c.is_alphanumeric()).collect();
    normalized_original == normalized_replacement
}

/// `Rule.isIncludedInErrorsCorrectedAllAtOnce`.
fn is_included_in_errors_corrected_all_at_once(rule_id: &str) -> bool {
    const ERRORS_CORRECTED_ALL_AT_ONCE: [&str; 15] = [
        "FALSCHES_ANFUEHRUNGSZEICHEN",
        "TYPOGRAFISCHE_ANFUEHRUNGSZEICHEN",
        "TYPOGRAFISCHE_ANFUEHRUNGSZEICHEN_CH",
        "TYPOGRAFISCHE_ANFUEHRUNGSZEICHEN_2",
        "TYPOGRAFISCHE_APOSTROPHE",
        "EN_QUOTES",
        "WRONG_APOSTROPHE",
        "PARAGRAF_LEERZEICHEN",
        "CONSISTENCYRULE_JE_F",
        "CONSISTENCYRULE_JE_M",
        "COMILLAS_TIPOGRAFICAS",
        "COMETES_TIPOGRAFIQUES",
        "TYPOGRAFISCHE_AANHALINGSTEKENS",
        "PT_SMART_QUOTES",
        "GL_SMART_QUOTES",
    ];
    ERRORS_CORRECTED_ALL_AT_ONCE.contains(&rule_id)
}
