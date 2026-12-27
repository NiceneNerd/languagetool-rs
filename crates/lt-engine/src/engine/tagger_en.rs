//! Part-of-speech tagging for English.
//!
//! Port of `org.languagetool.tagging.en.EnglishTagger`, with what it uses of
//! `org.languagetool.tagging.BaseTagger`, `CombiningTagger` and
//! `ManualTagger` (LanguageTool, LGPL-2.1-or-later).
//!
//! EnglishTagger overrides `BaseTagger.tag` entirely: every token is looked
//! up as written, then (when not mixed case) in lower case, with fallbacks
//! for all-uppercase proper nouns (`FRANCE`) and gerunds written `in'`.

use std::collections::HashMap;

use std::io;
use std::path::Path;
use std::sync::{Arc, RwLock};

use super::strtools;
use super::tagger::{ManualTagger, WordDictionary};
use super::token::{Readings, Reading};

const CONTAINS_TYPEWRITER_APOSTROPHE: &str = "containsTypewriterApostrophe";
const CONTAINS_TYPOGRAPHIC_APOSTROPHE: &str = "containsTypographicApostrophe";

/// The cache: tagged tokens by surface form.
const SHARDS: usize = 16;
const SHARD_CAPACITY: usize = 1 << 16;
/// Only short tokens are kept in the cache.
const LONGEST_CACHED: usize = 32;

pub struct EnglishTagger {
    dictionary: Arc<dyn WordDictionary>,
    /// `added.txt` and `added_custom.txt`.
    manual: ManualTagger,
    /// `removed.txt` and `removed_custom.txt`.
    removal: ManualTagger,
    cache: Vec<RwLock<HashMap<Box<str>, Arc<Readings>>>>,
    chunk_typewriter: Arc<str>,
    chunk_typographic: Arc<str>,
}

/// The files of a tagger, read as one stream (`SequenceInputStream`); a
/// missing file is skipped.
fn read_all(dir: &Path, names: &[&str]) -> io::Result<String> {
    let mut text = String::new();
    for name in names {
        match std::fs::read_to_string(dir.join(name)) {
            Ok(content) => text.push_str(&content),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(text)
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// A [`WordDictionary`] with no entries.
struct EmptyDictionary;

impl WordDictionary for EmptyDictionary {
    fn lookup(&self, _word: &str, _out: &mut Vec<(String, String)>) {}
}

impl EnglishTagger {
    /// A tagger over `dictionary`, with the manual additions and removals
    /// found in `assets_dir` (`added.txt`, `added_custom.txt`, `removed.txt`,
    /// `removed_custom.txt`).
    pub fn new(dictionary: Arc<dyn WordDictionary>, assets_dir: &Path) -> io::Result<EnglishTagger> {
        let added = read_all(assets_dir, &["added.txt", "added_custom.txt"])?;
        let removed = read_all(assets_dir, &["removed.txt", "removed_custom.txt"])?;
        Ok(EnglishTagger {
            dictionary,
            manual: ManualTagger::parse(&added).map_err(invalid)?,
            removal: ManualTagger::parse(&removed).map_err(invalid)?,
            cache: (0..SHARDS).map(|_| RwLock::new(HashMap::default())).collect(),
            chunk_typewriter: Arc::from(CONTAINS_TYPEWRITER_APOSTROPHE),
            chunk_typographic: Arc::from(CONTAINS_TYPOGRAPHIC_APOSTROPHE),
        })
    }

    /// A tagger without dictionary: everything is untagged (used by the
    /// English speller, which does not consult the tagger).
    pub fn empty() -> EnglishTagger {
        EnglishTagger {
            dictionary: Arc::new(EmptyDictionary),
            manual: ManualTagger::parse("").unwrap(),
            removal: ManualTagger::parse("").unwrap(),
            cache: (0..SHARDS).map(|_| RwLock::new(HashMap::default())).collect(),
            chunk_typewriter: Arc::from(CONTAINS_TYPEWRITER_APOSTROPHE),
            chunk_typographic: Arc::from(CONTAINS_TYPOGRAPHIC_APOSTROPHE),
        }
    }

    /// `CombiningTagger.tag(word)`: the manual readings, then the
    /// dictionary's, without those `removed.txt` lists.
    pub fn word_tagger(&self, word: &str) -> Vec<(String, String)> {
        let mut result = self.manual.tag(word).to_vec();
        self.dictionary.lookup(word, &mut result);
        let removal = self.removal.tag(word);
        if !removal.is_empty() {
            result.retain(|r| !removal.contains(r));
        }
        result
    }

    /// Is `word` tagged, as a token of its own? (What
    /// `EnglishWordTokenizer.wordsToAdd` asks about a word with hyphens or
    /// apostrophes.)
    pub fn is_tagged(&self, word: &str) -> bool {
        self.cached(word).is_tagged()
    }

    /// The readings of one token (one step of `EnglishTagger.tag`), at
    /// position 0.
    pub fn tag_token(&self, word: &str) -> Readings {
        (*self.cached(word)).clone()
    }

    fn cached(&self, word: &str) -> Arc<Readings> {
        // Any spread will do for the shard; the map hashes the word itself.
        let bytes = word.as_bytes();
        let spread = bytes.len() * 31
            + bytes.first().map_or(0, |&b| b as usize) * 7
            + bytes.last().map_or(0, |&b| b as usize);
        let shard = &self.cache[spread % SHARDS];
        if let Some(hit) = shard.read().unwrap_or_else(|e| e.into_inner()).get(word) {
            return hit.clone();
        }
        let readings = Arc::new(self.tag_uncached(word));
        if word.len() > LONGEST_CACHED {
            return readings;
        }
        let mut map = shard.write().unwrap_or_else(|e| e.into_inner());
        if map.len() >= SHARD_CAPACITY {
            map.clear();
        }
        map.insert(Box::from(word), readings.clone());
        readings
    }

    /// `EnglishTagger.tag`, for one token of a sentence.
    fn tag_uncached(&self, token: &str) -> Readings {
        // This hack allows all rules and dictionary entries to work with
        // typewriter apostrophe
        let mut contains_typographic_apostrophe = false;
        let mut word = std::borrow::Cow::Borrowed(token);
        if strtools::utf16_len(token) > 1 && token.contains('’') {
            contains_typographic_apostrophe = true;
            word = std::borrow::Cow::Owned(token.replace('’', "'"));
        }
        let word: &str = &word;
        let lower_word = word.to_lowercase();
        let is_lowercase = word == lower_word;
        let is_mixed_case = strtools::is_mixed_case(word);
        let is_all_upper = strtools::is_all_uppercase(word);

        let mut l: Vec<Reading> = Vec::new();
        // normal case:
        self.add_tokens(word, self.word_tagger(word), &mut l);
        // tag non-lowercase (alluppercase or startuppercase), but not
        // mixed-case words with lowercase word tags:
        if !is_lowercase && !is_mixed_case {
            self.add_tokens(word, self.word_tagger(&lower_word), &mut l);
        }

        // tag all-uppercase proper nouns (ex. FRANCE)
        if l.is_empty() && is_all_upper {
            let first_upper = strtools::uppercase_first_char(&lower_word);
            self.add_tokens(word, self.word_tagger(&first_upper), &mut l);
        }

        // gerunds written `in'`
        if l.is_empty() && lower_word.ends_with("in'") {
            let corrected_word = if is_all_upper {
                format!("{}G", &word[..word.len() - 1])
            } else {
                format!("{}g", &word[..word.len() - 1])
            };
            self.add_tokens(word, self.word_tagger(&corrected_word), &mut l);
            if !is_lowercase && !is_mixed_case {
                self.add_tokens(word, self.word_tagger(&corrected_word.to_lowercase()), &mut l);
            }
        }

        if l.is_empty() {
            l.push(Reading::from_strs(word, None, None));
        }

        let mut atr = Readings::new(l, 0);
        if contains_typographic_apostrophe {
            atr.chunk_tags = vec![self.chunk_typographic.clone()];
        }
        atr
    }

    /// `asAnalyzedTokenListForTaggedWords` and `addTokens`.
    fn add_tokens(&self, token: &str, tagged: Vec<(String, String)>, l: &mut Vec<Reading>) {
        for (lemma, tag) in tagged {
            l.push(Reading::from_strs(token, Some(&tag), Some(&lemma)));
        }
    }
}
