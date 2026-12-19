//! Print the chunk eval distribution at index 1 of a fixed context.
use lt_engine::engine::opennlp::{GisModel, Chunker};
use std::sync::Arc;
fn main() {
    let bytes = std::fs::read("../../data/models/chunker.model").unwrap();
    let model = Arc::new(GisModel::read(&bytes).unwrap());
    let chunker = Chunker::new(model.clone(), 10);
    let toks: Vec<String> = ["Second", "largest", "&", "busiest", "Railway", "station", "in", "Asia", "."].iter().map(|s| s.to_string()).collect();
    let tags: Vec<String> = ["RB", "JJS", "CC", "JJS", "NNP", "NN", "IN", "NNP", "."].iter().map(|s| s.to_string()).collect();
    let priors: Vec<String> = vec!["B-ADVP".to_string()];
    let _ = &chunker;
    // eval directly at index 1 with priors
    let ctx = lt_engine::engine::opennlp::chunk_context(1, &toks, &tags, &priors);
    println!("context: {}", ctx.join(" "));
    let mut outsums = vec![0.0; model.num_outcomes()];
    model.eval(&ctx, &mut outsums);
    let mut pairs: Vec<(String, f64)> = model.outcome_names.iter().cloned().zip(outsums).collect();
    pairs.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    for (name, p) in pairs.iter().rev().take(3) {
        println!("{name}={p:.17e}");
    }
}
