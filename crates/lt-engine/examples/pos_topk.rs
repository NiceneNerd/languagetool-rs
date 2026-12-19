//! Top-10 POS sequences per input line.
use lt_engine::engine::opennlp::{beam_best_sequences, GisModel, PosTagger, TagDictionary};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let models = std::env::args().nth(1).unwrap();
    let pos = Arc::new(GisModel::read(&std::fs::read(format!("{models}/pos.model")).unwrap()).unwrap());
    let tagdict = TagDictionary::parse(&std::fs::read_to_string(format!("{models}/tags.tagdict")).unwrap()).ok();
    let tagger = PosTagger::new(pos, 3, tagdict);
    let stdin = std::io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let toks: Vec<String> = line.split(' ').map(str::to_string).collect();
        let model = tagger.model();
        for (score, outcomes) in beam_best_sequences(3, 3, toks.len(), model, &|i, prior| {
            lt_engine::engine::opennlp::pos_context(i, &toks, prior)
        }, &|i, _prior, out| {
            match tagger.tagdict() {
                None => true,
                Some(dict) => match dict.get_tags(&toks[i]) {
                    None => true,
                    Some(tags) => tags.iter().any(|t| t == out),
                },
            }
        }) {
            println!("{score}\t{}", outcomes.join(" "));
        }
        println!("----");
    }
}
