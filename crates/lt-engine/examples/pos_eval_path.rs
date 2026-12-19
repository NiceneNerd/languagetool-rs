//! Walk a fixed prior path and print the top-4 POS outcomes per step.
use lt_engine::engine::opennlp::{GisModel, TagDictionary};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let models = std::env::args().nth(1).unwrap();
    let pos = Arc::new(GisModel::read(&std::fs::read(format!("{models}/pos.model")).unwrap()).unwrap());
    let tagdict = TagDictionary::parse(&std::fs::read_to_string(format!("{models}/tags.tagdict")).unwrap()).ok();
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let toks: Vec<String> = lines.next().unwrap().unwrap().split(' ').map(str::to_string).collect();
    let tags: Vec<String> = lines.next().unwrap().unwrap().split(' ').map(str::to_string).collect();
    for index in 0..toks.len() {
        let priors: Vec<String> = tags[..index].to_vec();
        let context = lt_engine::engine::opennlp::pos_context(index, &toks, &priors);
        let mut outsums = vec![0.0; pos.num_outcomes()];
        pos.eval(&context, &mut outsums);
        let mut order: Vec<usize> = (0..outsums.len()).collect();
        order.sort_by(|&a, &b| outsums[b].partial_cmp(&outsums[a]).unwrap());
        print!("STEP {index}");
        for &i in order.iter().take(4) {
            print!(" {}={:.17e}", pos.outcome_names()[i], outsums[i]);
        }
        println!();
    }
    let _ = tagdict;
}
