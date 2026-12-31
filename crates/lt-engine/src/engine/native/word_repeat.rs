//! Port of `org.languagetool.rules.en.EnglishWordRepeatRule`
//! (`org.languagetool.rules.WordRepeatRule`, LanguageTool,
//! LGPL-2.1-or-later): the same word twice in a row, with the English
//! exceptions ("that that is a problem", "please pass her her phone", …).

use super::super::checker::NativeRule;
use super::super::rule::{RuleContext, RuleInfo, RuleMatch};
use super::super::strtools;
use super::super::token::Sentence;
use super::{is_java_digit, rule_info, rule_match, MISC_EN};
use crate::re::{self, Flags};

pub struct WordRepeatRule {
    info: RuleInfo,
}

impl WordRepeatRule {
    pub fn english() -> WordRepeatRule {
        // `WordRepeatRule.getDescription`: `desc_repetition` (English).
        let mut info = rule_info(
            "ENGLISH_WORD_REPEAT_RULE",
            "Word repetition (e.g. 'will will')",
            &MISC_EN,
            "duplication",
        );
        // `WordRepeatRule.estimateContextForSureMatch`.
        info.context_estimate = Some(1);
        WordRepeatRule { info }
    }

    /// `WordRepeatRule.isWord`.
    fn is_word(token: &str) -> bool {
        if strtools::is_emoji(token) {
            return false;
        }
        // `StringUtils.isNumericSpace`: empty or only digits and spaces.
        if token.is_empty()
            || token
                .chars()
                .all(|c| is_java_digit(c) || c == ' ')
        {
            return false;
        }
        if strtools::utf16_len(token) == 1 {
            return token.chars().next().is_some_and(char::is_alphabetic);
        }
        true
    }

    /// `AnalyzedTokenReadings.hasPartialPosTag`: any reading's tag contains
    /// the given part.
    fn has_partial_pos_tag(token: &super::super::token::Readings, pos_tag: &str) -> bool {
        token
            .readings
            .iter()
            .any(|r| r.pos().is_some_and(|p| p.contains(pos_tag)))
    }

    /// `EnglishWordRepeatRule.ignore`.
    fn ignore(&self, tokens: &[&super::super::token::Readings], position: usize) -> bool {
        if position == 0 {
            return false;
        }
        let word: &str = &tokens[position].token;
        let at = |i: i64| -> Option<&super::super::token::Readings> {
            if i >= 0 && (i as usize) < tokens.len() {
                Some(tokens[i as usize])
            } else {
                None
            }
        };
        let prev = |i: usize| -> &str { &tokens[i - 1].token };
        let next = |i: usize| -> Option<&str> { tokens.get(i + 1).map(|t| t.token.as_ref()) };
        let repetition_of = |w: &str| {
            position > 0
                && prev(position).eq_ignore_ascii_case(w)
                && word.eq_ignore_ascii_case(w)
        };
        let pos_is_in = |i: i64, tags: &[&str]| {
            at(i).is_some_and(|t| tags.iter().any(|tag| Self::has_partial_pos_tag(t, tag)))
        };
        let full_match = |regex: &str, s: &str| {
            re::compile(regex, Flags::default())
                .map(|r| r.is_full_match(s))
                .unwrap_or(false)
        };
        let single_char = |s: &str| full_match("(?i)^[a-z]$", s);
        let matches = |regex: &str, s: &str| full_match(regex, s);

        if (repetition_of("did") || repetition_of("do") || repetition_of("does"))
            && next(position).is_some_and(|n| n.eq_ignore_ascii_case("n't"))
        {
            return true;
        } else if repetition_of("her")
            && pos_is_in(position as i64 - 2, &["VB", "VBP", "VBZ", "VBG", "VBD", "VBN"])
            && pos_is_in(position as i64 + 1, &["NN", "NNS", "NN:U", "NN:UN", "NNP"])
        {
            return true; // "Please pass her her phone."
        } else if repetition_of("had") && pos_is_in(position as i64 - 2, &["PRP", "NN"]) {
            return true; // "If I had had time, ..."
        } else if repetition_of("that")
            && pos_is_in(position as i64 + 1, &["MD", "NN", "PRP$", "JJ", "VBZ", "VBD"])
        {
            return true; // "I don't think that that is a problem."
        } else if repetition_of("can") && pos_is_in(position as i64 - 1, &["NN"]) {
            return true; // "The can can hold the water."
        } else if repetition_of("hip") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("hooray")) {
            return true;
        } else if repetition_of("bam") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("bigelow")) {
            return true;
        } else if repetition_of("wild") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("west")) {
            return true; // In the wild wild west
        } else if repetition_of("far") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("away")) {
            return true;
        } else if repetition_of("so") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("much")) {
            return true;
        } else if repetition_of("so") && next(position).is_some_and(|n| n.eq_ignore_ascii_case("many")) {
            return true;
        } else if repetition_of("s") && position > 1 && matches("['’`´‘]", prev(position - 1)) {
            return true; // It's S.T.E.A.M.
        } else if repetition_of("in")
            && position > 2
            && matches("log(ged|s)?|sign(ed|s)?", prev(position - 2))
        {
            return true; // log them in in the
        } else if repetition_of("in")
            && position > 1
            && matches("log(ged|s)?|sign(ed|s)?", prev(position - 1))
        {
            return true; // log in in the
        } else if repetition_of("a") && position > 1 && prev(position - 1) == "." {
            return true; // "a.k.a a"
        } else if repetition_of("on") && position > 1 && prev(position - 1) == "." {
            return true; // "You can contact E.ON on Instagram"
        } else if next(position).is_some_and(|n| n.eq_ignore_ascii_case(word))
            || (position > 1 && prev(position - 1).eq_ignore_ascii_case(word))
        {
            // three time word repetition
            return true;
        } else if single_char(word)
            && position > 1
            && single_char(prev(position - 1))
            && next(position).is_some_and(single_char)
        {
            // spelling with spaces in between: "b a s i c a l l y"
            return true;
        }
        const REDUPLICATIONS: [&str; 71] = [
            "aye", "blah", "mau", "uh", "paw", "cha", "yum", "wop", "woop", "fnarr", "fnar",
            "ha", "omg", "boo", "tick", "twinkle", "ta", "la", "x", "hi", "ho", "heh", "jay",
            "walla", "sri", "hey", "hah", "heh", "oh", "ouh", "chop", "ring", "beep", "bleep",
            "yeah", "gout", "quack", "meow", "squawk", "whoa", "si", "honk", "brum", "chi",
            "santorio", "lapu", "chow", "beep", "shh", "yummy", "boom", "bye", "ah", "aah",
            "bang", "woof", "wink", "yes", "tsk", "hush", "ding", "choo", "miu", "tuk",
            "yadda", "walla", "doo", "sapiens", "tse", "no", "Bora",
        ];
        if REDUPLICATIONS.iter().any(|w| repetition_of(w)) {
            return true;
        }
        if repetition_of("wait") && position == 2 {
            return true;
        }
        if word.ends_with("ay") {
            if prev(position) == "may" && word == "May" {
                return true; // "may May"
            }
            if prev(position) == "May" && word == "may" {
                return true; // "May may"
            }
            if tokens.len() > 2 && tokens[1].token.as_ref() == "May" && tokens[2].token.as_ref() == "May" {
                return true; // "May May" SENT_START
            }
        } else if word.ends_with("ill") {
            return (position > 0 && prev(position) == "will" && word == "Will")
                || (prev(position) == "Will" && word == "will")
                || (tokens.len() > 2
                    && tokens[1].token.as_ref() == "Will"
                    && tokens[2].token.as_ref() == "Will");
        }
        // `WordRepeatRule.ignore`: names that occur twice ("Duran Duran"),
        // case-sensitively.
        const NAMES: [&str; 9] = [
            "Phi", "Li", "Xiao", "Duran", "Wagga", "Abdullah", "Nwe", "Pago", "Cao",
        ];
        NAMES.iter().any(|w| {
            position > 0 && prev(position) == *w && word == *w
        })
    }
}

impl NativeRule for WordRepeatRule {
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
        let mut prev_token = "";
        // we start from token 1, token no. 0 is guaranteed to be SENT_START
        for i in 1..tokens.len() {
            let token: &str = &tokens[i].token;
            if tokens[i].immunized {
                prev_token = "";
                continue;
            }
            if Self::is_word(token)
                && prev_token.eq_ignore_ascii_case(token)
                && !self.ignore(&tokens, i)
            {
                let from = tokens[i - 1].start_pos;
                let to = tokens[i].start_pos + prev_token.len();
                matches.extend(rule_match(
                    rule,
                    from,
                    to,
                    "Possible typo: you repeated a word.",
                    "Word repetition",
                    vec![prev_token.to_string()],
                ));
            }
            prev_token = token;
        }
        matches
    }
}
