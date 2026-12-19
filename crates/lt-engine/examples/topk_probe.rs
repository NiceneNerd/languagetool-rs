//! Top-10 chunk sequences per input (tokens line, tags line).
use lt_engine::engine::opennlp::{beam_best_sequences, Chunker, GisModel};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let models = std::env::args().nth(1).unwrap();
    let chunk = Arc::new(GisModel::read(&std::fs::read(format!("{models}/chunker.model")).unwrap()).unwrap());
    let chunker = Chunker::new(chunk, 10);
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    while let Some(Ok(line)) = lines.next() {
        let toks: Vec<String> = line.split(' ').map(str::to_string).collect();
        let tags: Vec<String> = lines.next().unwrap().unwrap().split(' ').map(str::to_string).collect();
        for (score, outcomes) in beam_best_sequences(10, 10, toks.len(), chunker.model(), &|i, prior| {
            lt_engine::engine::opennlp::chunk_context(i, &toks, &tags, prior)
        }, &|_i, prior, out| lt_engine::engine::opennlp::chunk_valid_outcome(out, prior)) {
            println!("{score}\t{}", outcomes.join(" "));
        }
        println!("----");
    }
}
