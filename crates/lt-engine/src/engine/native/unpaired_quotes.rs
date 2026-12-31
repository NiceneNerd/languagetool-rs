//! Port of `org.languagetool.rules.GenericUnpairedQuotesRule` and the
//! English `EnglishUnpairedQuotesRule` (LanguageTool, LGPL-2.1-or-later):
//! quotation marks (and apostrophes) that have no counterpart.

use std::sync::Arc;

use super::super::checker::NativeRule;
use super::super::rule::{RuleContext, RuleInfo, RuleMatch};
use super::super::token::{Sentence, Readings};
use super::{messages, rule_info, PUNCTUATION_EN};
use crate::re::{self, Flags, Regex};

pub struct GenericUnpairedQuotesRule {
    info: RuleInfo,
    start_symbols: Vec<String>,
    end_symbols: Vec<String>,
    possible_apostrophe: Arc<Regex>,
    inch: Arc<Regex>,
    punctuation: Arc<Regex>,
    punct_marks: Arc<Regex>,
    /// `EnglishUnpairedQuotesRule.isNotBeginningApostrophe`: with the
    /// English override, a possible apostrophe with these tags is one.
    english_apostrophe_tags: bool,
}

struct SymbolLocator {
    symbol: String,
    start_pos: usize,
}

enum Kind {
    Opening,
    Closing,
}

impl GenericUnpairedQuotesRule {
    fn with_symbols(
        rule_id: &str,
        start_symbols: &[&str],
        end_symbols: &[&str],
        english_apostrophe_tags: bool,
    ) -> GenericUnpairedQuotesRule {
        let pattern = |src: &str| re::compile(src, Flags::default()).expect("valid pattern");
        let mut info = rule_info(
            rule_id,
            messages::DESC_UNPAIRED_BRACKETS_EN,
            &PUNCTUATION_EN,
            "typographical",
        );
        info.context_estimate = Some(-1);
        GenericUnpairedQuotesRule {
            info,
            start_symbols: start_symbols.iter().map(|s| s.to_string()).collect(),
            end_symbols: end_symbols.iter().map(|s| s.to_string()).collect(),
            possible_apostrophe: pattern("['’']"),
            inch: pattern(".*\\d\".*"),
            punctuation: pattern("[\\p{Punct}…–—&&[^\"'_]]"),
            punct_marks: pattern("[\\?\\.!,]"),
            english_apostrophe_tags,
        }
    }

    /// `EnglishUnpairedQuotesRule`: its own id and apostrophe handling.
    pub fn english() -> GenericUnpairedQuotesRule {
        let mut rule = Self::with_symbols(
            "EN_UNPAIRED_QUOTES",
            &["“", "\"", "'", "‘"],
            &["”", "\"", "'", "’"],
            true,
        );
        // `EnglishUnpairedQuotesRule`: its own description and URL.
        rule.info.description = messages::DESC_UNPAIRED_QUOTES_EN.to_string();
        rule.info.url = Some(
            "https://languagetool.org/insights/post/punctuation-guide/#what-are-quotation-marks"
                .to_string(),
        );
        rule
    }

    fn find_corresponding(&self, symbol: &str) -> String {
        if let Some(i) = self.start_symbols.iter().position(|s| s == symbol) {
            return self.end_symbols[i].clone();
        }
        if let Some(i) = self.end_symbols.iter().position(|s| s == symbol) {
            return self.start_symbols[i].clone();
        }
        symbol.to_string()
    }

    /// `isNotBeginningApostrophe` / `isNotEndingApostrophe`, by kind.
    fn is_not_apostrophe(&self, tokens: &[&Readings], i: usize, kind: Kind) -> bool {
        let token = tokens[i];
        let possible = {
            let chars: Vec<char> = token.token.chars().collect();
            self.possible_apostrophe.full_match_chars(&chars).is_some()
        };
        if self.english_apostrophe_tags {
            if token.has_pos_tag("_apostrophe_contraction_")
                || token.has_pos_tag("POS")
                || token.has_pos_tag("NNP")
            {
                return false;
            }
            return true;
        }
        match kind {
            Kind::Opening => {
                !possible || i >= tokens.len() - 1 || tokens[i + 1].is_non_word()
                    || tokens[i + 1].whitespace_before
            }
            Kind::Closing => {
                !possible || token.whitespace_before || tokens[i - 1].is_non_word()
            }
        }
    }

    fn is_not_quote(&self, tokens: &[&Readings], i: usize, j: usize) -> bool {
        if (tokens[i - 1].is_sent_start || tokens[i].whitespace_before)
            && (i >= tokens.len() - 1 || tokens[i + 1].whitespace_before)
        {
            return true;
        }
        if self.end_symbols[j] == self.start_symbols[j] {
            if i < tokens.len() - 1
                && !tokens[i].whitespace_before
                && !tokens[i + 1].whitespace_before
                && self.punctuation.is_full_match(&tokens[i - 1].token)
                && tokens[i + 1].token.as_ref() != "."
                && self.punctuation.is_full_match(&tokens[i + 1].token)
            {
                return true;
            }
        }
        false
    }

    fn is_not_open_symbol(&self, j: usize, opening: &[SymbolLocator]) -> bool {
        if self.end_symbols[j] == self.start_symbols[j] {
            for quote in opening {
                if self.end_symbols[j] == quote.symbol {
                    return false;
                }
            }
        }
        true
    }

    fn is_start_symbol_before(&self, tokens: &[&Readings], i: usize) -> bool {
        for j in (1..i).rev() {
            if tokens[i].token != tokens[j].token
                && self.start_symbols.iter().any(|s| s.as_str() == &*tokens[j].token)
            {
                if tokens[j - 1].is_sent_start || tokens[j].whitespace_before {
                    return true;
                }
            } else {
                return false;
            }
        }
        true
    }

    fn is_opening_quote(&self, tokens: &[&Readings], i: usize) -> bool {
        for (j, start) in self.start_symbols.iter().enumerate() {
            if *start == &*tokens[i].token {
                if self.is_not_quote(&tokens, i, j) {
                    return false;
                }
                if self.end_symbols.contains(start) {
                    return tokens[i - 1].is_sent_start
                        || tokens[i].whitespace_before
                        || (i < tokens.len() - 1
                            && !tokens[i + 1].whitespace_before
                            && ((!self.punct_marks.is_full_match(&tokens[i + 1].token)
                                && self.punctuation.is_full_match(&tokens[i - 1].token))
                                || tokens[i - 1].token.ends_with('-')))
                        || self.is_start_symbol_before(&tokens, i);
                }
                return true;
            }
        }
        false
    }

    fn is_closing_quote(&self, tokens: &[&Readings], i: usize, opening: &[SymbolLocator]) -> bool {
        for (j, end) in self.end_symbols.iter().enumerate() {
            if *end == &*tokens[i].token {
                if self.is_not_quote(&tokens, i, j) && self.is_not_open_symbol(j, opening) {
                    return false;
                }
                return true;
            }
        }
        false
    }

    fn is_inch_quote(&self, text: &str) -> bool {
        self.inch.is_full_match(text)
    }
}

impl NativeRule for GenericUnpairedQuotesRule {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn is_text_level(&self) -> bool {
        true
    }

    fn match_text(
        &self,
        rule: usize,
        sentences: &[Sentence],
        _ctx: &RuleContext,
    ) -> Vec<RuleMatch> {
        let mut opening_quotes: Vec<SymbolLocator> = Vec::new();
        let mut matches: Vec<RuleMatch> = Vec::new();
        let mut last_apostrophe_symbol: Option<String> = None;
        let mut was_inch = false;
        let mut start_pos_base = 0usize;
        let mut add_match = |quote: SymbolLocator, matches: &mut Vec<RuleMatch>| {
            if std::env::var_os("LT_DEBUG_QUOTES").is_some() {
                eprintln!("add_match at {} symbol {:?}", quote.start_pos, quote.symbol);
            }
            let counterpart = self.find_corresponding(&quote.symbol);
            let message = messages::UNPAIRED_BRACKETS_EN.replace("{0}", &counterpart);
            // Java constructs the match without a short message.
            matches.extend(super::rule_match(
                rule,
                quote.start_pos,
                quote.start_pos + quote.symbol.len(),
                &message,
                "",
                Vec::new(),
            ));
        };
        for sentence in sentences {
            let tokens = sentence.non_ws_tokens();
            for i in 1..tokens.len() {
                let opening = self.is_opening_quote(&tokens, i);
                let closing = !opening && self.is_closing_quote(&tokens, i, &opening_quotes);
                if std::env::var_os("LT_DEBUG_QUOTES").is_some() {
                    eprintln!("i={i} tok={:?} opening={opening} closing={closing} wb={}", tokens[i].token, tokens[i].whitespace_before);
                }
                if opening {
                    let symbol = tokens[i].token.to_string();
                    if !self.is_not_apostrophe(&tokens, i, Kind::Opening) {
                        last_apostrophe_symbol = Some(symbol);
                        continue;
                    }
                    if symbol == "\"" {
                        was_inch = false;
                    }
                    if last_apostrophe_symbol.as_deref() == Some(symbol.as_str()) {
                        last_apostrophe_symbol = None;
                    }
                    let index = opening_quotes
                        .iter()
                        .position(|q| q.symbol == symbol)
                        .map(|x| x as i64)
                        .unwrap_or(-1);
                    if index >= 0 {
                        // removeAllOpenInnerQuotes(index - 1, ...)
                        let cut = (index - 1).max(-1);
                        while (opening_quotes.len() as i64 - 1) > cut {
                            let q = opening_quotes.pop().unwrap();
                            add_match(q, &mut matches);
                        }
                    }
                    opening_quotes.push(SymbolLocator {
                        symbol,
                        start_pos: tokens[i].start_pos + start_pos_base,
                    });
                } else if closing {
                    let symbol = tokens[i].token.to_string();
                    if std::env::var_os("LT_DEBUG_QUOTES").is_some() {
                        eprintln!("closing branch at {i} sym={symbol:?} notApo={} inch_symb={}", self.is_not_apostrophe(&tokens, i, Kind::Closing), symbol == "\"");
                    }
                    if !self.is_not_apostrophe(&tokens, i, Kind::Closing) {
                        last_apostrophe_symbol = Some(symbol);
                        continue;
                    }
                    let is_inch_symb = symbol == "\"";
                    let is_inch = if is_inch_symb {
                        self.is_inch_quote(&sentence.text)
                    } else {
                        false
                    };
                    let start_symbol = self.find_corresponding(&symbol);
                    let index = opening_quotes
                        .iter()
                        .position(|q| q.symbol == start_symbol)
                        .map(|x| x as i64)
                        .unwrap_or(-1);
                    if std::env::var_os("LT_DEBUG_QUOTES").is_some() {
                        eprintln!("start_symbol={start_symbol:?} index={index} open_len={}", opening_quotes.len());
                    }
                    if index >= 0 {
                        // removeAllOpenInnerQuotes(index, ...): the inner
                        // quotes only; the matched opening is removed silently.
                        while (opening_quotes.len() as i64 - 1) > index {
                            let q = opening_quotes.pop().unwrap();
                            add_match(q, &mut matches);
                        }
                        if opening_quotes.len() as i64 == index + 1 {
                            opening_quotes.pop();
                        }
                        if last_apostrophe_symbol.as_deref() == Some(start_symbol.as_str()) {
                            last_apostrophe_symbol = None;
                        }
                        if is_inch {
                            was_inch = true;
                        }
                    } else if self.is_not_apostrophe(&tokens, i, Kind::Closing) {
                        if !is_inch && (!is_inch_symb || !was_inch) {
                            if last_apostrophe_symbol.as_deref() != Some(symbol.as_str()) {
                                add_match(
                                    SymbolLocator {
                                        symbol,
                                        start_pos: tokens[i].start_pos + start_pos_base,
                                    },
                                    &mut matches,
                                );
                            } else {
                                last_apostrophe_symbol = None;
                            }
                        } else {
                            was_inch = false;
                        }
                    }
                }
            }
            start_pos_base += sentence.text.len();
        }
        // removeAllOpenInnerQuotes(-1, ...)
        while let Some(q) = opening_quotes.pop() {
            add_match(q, &mut matches);
        }
        matches
    }
}
