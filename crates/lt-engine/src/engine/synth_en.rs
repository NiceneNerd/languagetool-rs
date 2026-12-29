//! Inflection for English.
//!
//! Port of `org.languagetool.synthesis.en.EnglishSynthesizer`, with what it
//! uses of `BaseSynthesizer` and the `AvsAnRule` a/an decision (LanguageTool,
//! LGPL-2.1-or-later).
//!
//! The forms come from `english_synth.dict` (keyed by `lemma|tag`), plus
//! `added.txt`, minus `removed.txt`. `+DT` / `+INDT` tags add determiners
//! (`a`/`an` from the AvsAn data, `the`), and a small exception list is
//! removed from the results.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::pattern::Synthesizer;
use super::strtools;
use super::soros::Soros;
use super::synth::Manual;
use super::token::Reading;
use crate::morfologik::{Dictionary, WordData};
use crate::re::{self, Flags};

const SPELLNUMBER_TAG: &str = "_spell_number_";
const ADD_DETERMINER: &str = "+DT";
const ADD_IND_DETERMINER: &str = "+INDT";

const EXCEPTIONS: [&str; 7] = ["ne'er", "e'er", "o'er", "ol'", "ma'am", "n't", "informations"];

/// `AvsAnRule`: the a/an decision, over `det_a.txt` and `det_an.txt`.
pub struct AvsAn {
    requires_a: Vec<String>,
    requires_an: Vec<String>,
    an_prefixes: re::Regex,
    an_exception_prefixes: re::Regex,
    dash_quote: re::Regex,
    cleanup: re::Regex,
}

enum Determiner {
    Unknown,
    A,
    An,
    AOrAn,
}

impl AvsAn {
    /// `AvsAnData`: `*word` entries are case-sensitive, the rest lowercase.
    fn load_set(content: &str) -> Vec<String> {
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

    pub fn load(dir: &Path) -> std::io::Result<AvsAn> {
        let det_a = std::fs::read_to_string(dir.join("det_a.txt"))?;
        let det_an = std::fs::read_to_string(dir.join("det_an.txt"))?;
        Ok(AvsAn {
            requires_a: Self::load_set(&det_a),
            requires_an: Self::load_set(&det_an),
            an_prefixes: re::Regex::new("^(unidentif|uni[mn])[a-z]+$", Flags::IGNORE_CASE)
                .expect("valid pattern"),
            an_exception_prefixes: re::Regex::new(
                "^(eu|one|uni|u[rst][aeiou])[a-z]*$",
                Flags::IGNORE_CASE,
            )
            .expect("valid pattern"),
            dash_quote: re::Regex::new("[-']", Flags::default()).expect("valid pattern"),
            cleanup: re::Regex::new("[^αa-zA-Z0-9.;,:']", Flags::default()).expect("valid pattern"),
        })
    }

    /// `AvsAnRule.suggestAorAn`: `a x` / `an x` / `x`.
    pub fn suggest_a_or_an(&self, orig_word: &str) -> String {
        match self.determiner_for(orig_word, true) {
            Determiner::A | Determiner::AOrAn => {
                format!("a {}", strtools::lowercase_first_char_if_capitalized(orig_word))
            }
            Determiner::An => {
                format!("an {}", strtools::lowercase_first_char_if_capitalized(orig_word))
            }
            Determiner::Unknown => orig_word.to_string(),
        }
    }

    /// `AvsAnRule.getCorrectDeterminerFor`, for one word (not a reading
    /// sequence; the whitespace-before condition holds for synthesis).
    fn determiner_for(&self, word: &str, whitespace_before: bool) -> Determiner {
        let mut determiner = Determiner::Unknown;
        // dashQuotePattern.split(word): for "one-way" only "one" is relevant
        let parts: Vec<&str> = word.split(['-', '\'']).collect();
        let mut word = if !parts.is_empty() && !parts[0].eq_ignore_ascii_case("a") {
            parts[0]
        } else {
            word
        };
        // e.g. >>an "industry party"<<
        let word_owned;
        if whitespace_before || word != "-" {
            let chars: Vec<char> = word.chars().collect();
            let cleaned: String = match self.cleanup.full_match_chars(&chars) {
                Some(_) => String::new(),
                None => {
                    // replaceAll of [^αa-zA-Z0-9.;,:'] with ""
                    chars
                        .iter()
                        .copied()
                        .filter(|c| {
                            *c == 'α'
                                || c.is_ascii_alphanumeric()
                                || matches!(c, '.' | ';' | ',' | ':' | '\'')
                        })
                        .collect()
                }
            };
            word_owned = cleaned;
            word = &word_owned;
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
            if strtools::is_all_uppercase(word) || strtools::is_mixed_case(word) {
                // we don't know how all-uppercase words (often abbreviations)
                // are pronounced
                determiner = Determiner::Unknown;
            } else if self.an_prefixes.full_match_chars(&chars).is_some() {
                determiner = Determiner::An;
            } else if is_vowel(first) && self.an_exception_prefixes.full_match_chars(&chars).is_none()
            {
                determiner = Determiner::An;
            } else {
                determiner = Determiner::A;
            }
        }
        determiner
    }
}

fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}

/// `EnglishSynthesizer`.
pub struct EnglishSynthesizer {
    dict: Dictionary,
    manual: Option<Manual>,
    removal: Option<Manual>,
    tags: Vec<String>,
    by_regex: Mutex<HashMap<String, Arc<Vec<usize>>>>,
    number_speller: Option<Soros>,
    roman_numberer: Option<Soros>,
    avs_an: AvsAn,
}

impl EnglishSynthesizer {
    /// Loads `english_synth.dict`, `english_tags.txt`, `en.sor`,
    /// `added.txt` and `removed.txt` from LanguageTool's English resource
    /// directory.
    pub fn load(dir: &Path) -> std::io::Result<EnglishSynthesizer> {
        let dict = Dictionary::load(dir.join("english_synth.dict"), dir.join("english_synth.info"))?;
        let manual = std::fs::read_to_string(dir.join("added.txt"))
            .ok()
            .map(|c| Manual::parse(&c));
        let removal = std::fs::read_to_string(dir.join("removed.txt"))
            .ok()
            .map(|c| Manual::parse(&c));
        let mut tags: Vec<String> = std::fs::read_to_string(dir.join("english_tags.txt"))?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect();
        if let Some(m) = &manual {
            for t in &m.tags {
                if !tags.contains(t) {
                    tags.push(t.clone());
                }
            }
        }
        let number_speller = std::fs::read_to_string(dir.join("en.sor"))
            .ok()
            .map(|source| Soros::new(&source, "en"));
        let roman_numberer = std::fs::read_to_string(dir.join("Roman.sor"))
            .ok()
            .map(|source| Soros::new(&source, "en"));
        let avs_an = AvsAn::load(dir)?;
        Ok(EnglishSynthesizer {
            dict,
            manual,
            removal,
            tags,
            by_regex: Mutex::new(HashMap::new()),
            number_speller,
            roman_numberer,
            avs_an,
        })
    }

    /// `BaseSynthesizer.lookup`, with the determiner prefix the English
    /// synthesizer passes (`lookup(lemma, tag, results, det)`).
    fn lookup_det(&self, lemma: &str, tag: &str, det: &str, results: &mut Vec<String>) {
        let start = results.len();
        let mut found: Vec<WordData> = Vec::new();
        self.dict.lookup(&format!("{lemma}|{tag}"), &mut found);
        results.extend(found.into_iter().map(|w| det.to_string() + &w.stem));
        if let Some(forms) = self.manual.as_ref().and_then(|m| m.lookup(lemma, tag)) {
            results.extend(forms.iter().map(|f| format!("{det}{f}")));
        }
        if let Some(removed) = self.removal.as_ref().and_then(|m| m.lookup(lemma, tag)) {
            results.retain(|r| !removed.contains(r));
        }
        let _ = start;
    }

    /// `EnglishSynthesizer.isException`: drop contractions like 've, 's, 're…
    fn is_exception(w: &str) -> bool {
        w.starts_with('\'') || EXCEPTIONS.contains(&w)
    }

    fn remove_exceptions(results: &mut Vec<String>) {
        results.retain(|w| !Self::is_exception(w));
    }

    fn lowercase_first_char_if_capitalized(s: &str) -> String {
        let mut chars = s.chars();
        match chars.next() {
            Some(first) if first.is_uppercase() => {
                let lower: String = first.to_lowercase().collect();
                format!("{lower}{}", chars.as_str())
            }
            _ => s.to_string(),
        }
    }
}

impl Synthesizer for EnglishSynthesizer {
    fn synthesize(&self, token: &Reading, pos_tag: &str) -> Vec<String> {
        if pos_tag.starts_with(SPELLNUMBER_TAG) {
            return match &self.number_speller {
                Some(s) => vec![s.run(&token.token)],
                None => vec![token.token.to_string()],
            };
        }
        let a_or_an = self.avs_an.suggest_a_or_an(&token.token);
        if pos_tag == ADD_DETERMINER {
            return vec![
                a_or_an,
                format!(
                    "the {}",
                    Self::lowercase_first_char_if_capitalized(&token.token)
                ),
            ];
        } else if pos_tag == ADD_IND_DETERMINER {
            return vec![a_or_an];
        }
        let Some(lemma) = token.lemma.as_deref() else {
            return Vec::new();
        };
        let mut results: Vec<String> = Vec::new();
        self.lookup_det(lemma, pos_tag, "", &mut results);
        Self::remove_exceptions(&mut results);
        results
    }

    fn synthesize_regexp(
        &self,
        token: &Reading,
        pos_tag: &str,
        pos_tag_regexp: bool,
    ) -> Vec<String> {
        if pos_tag.starts_with(SPELLNUMBER_TAG) {
            return self.synthesize(token, pos_tag);
        }
        if pos_tag_regexp {
            let mut my_pos_tag = pos_tag.to_string();
            let mut det = String::new();
            if let Some(at) = pos_tag.rfind("\\+INDT") {
                my_pos_tag = pos_tag[..at].to_string();
                let suggestion = self.avs_an.suggest_a_or_an(token.lemma.as_deref().unwrap_or(""));
                // `det.substring(0, det.indexOf(' ') + 1)`: "a " / "an " / the
                // word itself when unknown
                det = match suggestion.find(' ') {
                    Some(sp) => suggestion[..sp + 1].to_string(),
                    None => String::new(),
                };
            } else if let Some(at) = pos_tag.rfind("\\+DT") {
                my_pos_tag = pos_tag[..at].to_string();
                det = "the ".to_string();
            }
            let accepted = {
                let mut cache = self.by_regex.lock().unwrap();
                match cache.get(&my_pos_tag) {
                    Some(a) => a.clone(),
                    None => {
                        let list: Vec<usize> = match re::Regex::new(&my_pos_tag, re::Flags::default())
                        {
                            Ok(regex) => (0..self.tags.len())
                                .filter(|&i| regex.is_full_match(&self.tags[i]))
                                .collect(),
                            Err(_) => Vec::new(),
                        };
                        let list = Arc::new(list);
                        cache.insert(my_pos_tag.clone(), list.clone());
                        list
                    }
                }
            };
            let Some(lemma) = token.lemma.as_deref() else {
                return Vec::new();
            };
            let mut results: Vec<String> = Vec::new();
            for &i in accepted.iter() {
                self.lookup_det(lemma, &self.tags[i], &det, &mut results);
            }
            Self::remove_exceptions(&mut results);
            return results;
        }
        self.synthesize(token, pos_tag)
    }
}
