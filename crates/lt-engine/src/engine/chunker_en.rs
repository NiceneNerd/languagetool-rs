//! Port of `org.languagetool.chunking.EnglishChunker` and
//! `EnglishChunkFilter` (LanguageTool, LGPL-2.1-or-later): OpenNLP tokenize →
//! OpenNLP POS tags → OpenNLP chunk tags, mapped back to the analyzed
//! tokens, with noun phrases refined to singular/plural.

use std::sync::Arc;

use super::opennlp::{Chunker, PosTagger, Span, TokenizerMe};
use super::token::Readings;

pub struct EnglishChunker {
    tokenizer: TokenizerMe,
    pos: PosTagger,
    chunker: Chunker,
}

impl EnglishChunker {
    pub fn new(tokenizer: TokenizerMe, pos: PosTagger, chunker: Chunker) -> EnglishChunker {
        EnglishChunker {
            tokenizer,
            pos,
            chunker,
        }
    }

    /// `EnglishChunker.addChunkTags`: sets the chunk tags of every token.
    pub fn add_chunk_tags(&self, token_readings: &mut [Readings]) {
        // getSentence: the sentence as the tokens' concatenation
        let sentence: String = token_readings.iter().map(|t| t.token.to_string()).collect();
        // tokenize: OpenNLP, with the typographic apostrophe normalized
        let clean = sentence.replace('’', "'");
        let mut tokens: Vec<String> = self
            .tokenizer
            .tokenize_pos(&clean)
            .iter()
            .map(|s: &Span| {
                // spans are UTF-16 positions in `clean`
                let units: Vec<u16> = clean.encode_utf16().collect();
                String::from_utf16_lossy(&units[s.start..s.end])
            })
            .collect();
        // cleanZeroWidthWhitespaces: split each token on U+FEFF
        let mut cleaned: Vec<String> = Vec::with_capacity(tokens.len());
        for token in &tokens {
            for split in token.split('\u{feff}') {
                cleaned.push(split.to_string());
            }
        }
        tokens = cleaned;
        let pos_tags = self.pos.tag(&tokens);
        let chunk_tags = self.chunker.chunk(&tokens, &pos_tags);
        if tokens.len() != pos_tags.len() || tokens.len() != chunk_tags.len() {
            panic!("OpenNLP produced different lengths");
        }
        // getTokensWithTokenReadings: map OpenNLP token spans (UTF-16) to
        // the readings they belong to
        let units_of = |s: &str| s.encode_utf16().count();
        let mut chunked: Vec<(String, String, Option<usize>)> = Vec::new();
        let mut pos16 = 0usize;
        for (i, chunk_tag) in chunk_tags.iter().enumerate() {
            let start = pos16;
            let end = start + units_of(&tokens[i]);
            let readings = reading_for(start, end, token_readings);
            chunked.push((tokens[i].clone(), chunk_tag.clone(), readings));
            pos16 = end;
        }
        // EnglishChunkFilter: refine noun phrases
        let refined = chunk_filter(&chunked, token_readings);
        // assignChunksToReadings
        for (tag, reading) in refined {
            if let Some(r) = reading {
                token_readings[r].chunk_tags = tag;
            }
        }
    }
}

/// `getAnalyzedTokenReadingsFor`: the index of the reading exactly covering
/// the UTF-16 span `[start, end)`, whitespace readings skipped.
fn reading_for(start: usize, end: usize, token_readings: &[Readings]) -> Option<usize> {
    let mut pos = 0usize;
    for (i, reading) in token_readings.iter().enumerate() {
        let token = &reading.token;
        if token.trim().is_empty()
            || (token.chars().count() == 1 && is_space_char(token.chars().next().unwrap()))
        {
            continue; // the OpenNLP result has no whitespace, so skip it
        }
        let token_start = pos;
        let token_end = pos + token.encode_utf16().count();
        if token_start == start && token_end == end {
            return Some(i);
        }
        pos = token_end;
    }
    None
}

/// Java's `Character.isSpaceChar` (Zs, Zl, Zp).
fn is_space_char(c: char) -> bool {
    matches!(c,
        '\u{20}' | '\u{a0}' | '\u{1680}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        | '\u{2028}' | '\u{2029}')
        || ('\u{2000}'..='\u{200a}').contains(&c)
}

type TaggedToken = (String, String, Option<usize>);

/// `EnglishChunkFilter.filter`: `B-NP` runs become
/// `B/I/E-NP-singular|plural` tags; other OpenNLP tags are kept as they are.
fn chunk_filter(tokens: &[TaggedToken], readings: &[Readings]) -> Vec<(Vec<Arc<str>>, Option<usize>)> {
    const BEGIN_NP: &str = "B-NP";
    const IN_NP: &str = "I-NP";
    let mut result: Vec<(Vec<Arc<str>>, Option<usize>)> = Vec::with_capacity(tokens.len());
    let mut new_chunk_tag: Option<&str> = None;
    for (i, (token, raw_tag, reading)) in tokens.iter().enumerate() {
        let mut chunk_tags: Vec<Arc<str>> = Vec::new();
        if raw_tag == BEGIN_NP {
            let singular = get_chunk_type(tokens, i, readings) == ChunkType::Singular
                || end_of_np_is_singular(tokens, i, readings);
            if singular {
                chunk_tags.push(Arc::from("B-NP-singular"));
                new_chunk_tag = Some("NP-singular");
            } else {
                chunk_tags.push(Arc::from("B-NP-plural"));
                new_chunk_tag = Some("NP-plural");
            }
        }
        if let Some(kind) = new_chunk_tag {
            if is_end_of_np(tokens, i) {
                chunk_tags.push(Arc::from(format!("E-{kind}").as_str()));
                new_chunk_tag = None;
            }
        }
        if let Some(kind) = new_chunk_tag {
            if raw_tag == IN_NP {
                chunk_tags.push(Arc::from(format!("I-{kind}").as_str()));
            }
        }
        if chunk_tags.is_empty() {
            // keep the OpenNLP tag as it is
            result.push((vec![Arc::from(raw_tag.as_str())], *reading));
        } else {
            result.push((chunk_tags, *reading));
        }
    }
    result
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChunkType {
    Singular,
    Plural,
}

/// `getChunkType`: a noun phrase is plural when one of its members has an
/// `NNS` reading.
fn get_chunk_type(tokens: &[TaggedToken], chunk_start: usize, readings: &[Readings]) -> ChunkType {
    let mut is_plural = false;
    for (_token, raw_tag, reading) in tokens.iter().skip(chunk_start) {
        if raw_tag != BEGIN_NP_TOKEN && raw_tag != IN_NP_TOKEN {
            break;
        }
        if let Some(r) = reading {
            if has_nns_reading(&readings[*r]) {
                is_plural = true;
            }
        }
    }
    if is_plural {
        ChunkType::Plural
    } else {
        ChunkType::Singular
    }
}

const BEGIN_NP_TOKEN: &str = "B-NP";
const IN_NP_TOKEN: &str = "I-NP";

/// `hasNounWithPluralReading`: any reading tagged exactly `NNS`.
fn has_nns_reading(r: &Readings) -> bool {
    r.readings.iter().any(|reading| {
        reading
            .pos()
            .is_some_and(|pos| pos == "NNS")
    })
}

/// `endOfNounPhraseIsSingular`.
fn end_of_np_is_singular(tokens: &[TaggedToken], i: usize, readings: &[Readings]) -> bool {
    for j in i..tokens.len() {
        if is_end_of_np(tokens, j) {
            return get_chunk_type(tokens, j, readings) == ChunkType::Singular;
        }
    }
    false
}

/// `isEndOfNounPhrase`.
fn is_end_of_np(tokens: &[TaggedToken], i: usize) -> bool {
    if i + 2 > tokens.len() {
        return true;
    }
    tokens[i + 1].1 != IN_NP_TOKEN
}
