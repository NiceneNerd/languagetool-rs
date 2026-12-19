//! Probe: print tokenizer/POS/chunker output per input line, like OnlpProbe.
use lt_engine::engine::opennlp::{Chunker, GisModel, PosTagger, TagDictionary, TokenizerMe};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let models = std::env::args().nth(1).unwrap();
    let read = |n: &str| Arc::new(GisModel::read(&std::fs::read(format!("{models}/{n}")).unwrap()).unwrap());
    let token = read("token.model");
    let pos = read("pos.model");
    let chunk = read("chunker.model");
    let tagdict = TagDictionary::parse(&std::fs::read_to_string(format!("{models}/tags.tagdict")).unwrap()).ok();
    let tokenizer = TokenizerMe::new(token, true);
    let tagger = PosTagger::new(pos, 3, tagdict);
    let chunker = Chunker::new(chunk, 10);
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.is_empty() { continue; }
        let clean = line.replace('’', "'");
        let tokens: Vec<String> = tokenizer.tokenize_pos(&clean).iter().map(|s| {
            let units: Vec<u16> = clean.encode_utf16().collect();
            String::from_utf16_lossy(&units[s.start..s.end])
        }).collect();
        let pos_tags = tagger.tag(&tokens);
        let chunk_tags = chunker.chunk(&tokens, &pos_tags);
        let out: Vec<String> = tokens.iter().zip(&pos_tags).zip(&chunk_tags)
            .map(|((t, p), c)| format!("{t}|{p}|{c}")).collect();
        println!("{}", out.join(" "));
    }
}
