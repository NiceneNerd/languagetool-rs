//! Trace the POS beam state after each token.
use lt_engine::engine::opennlp::{fdlibm_exp, GisModel, PosTagger, Seq, SeqQueue, TagDictionary};
use std::io::BufRead;
use std::sync::Arc;

fn main() {
    let models = std::env::args().nth(1).unwrap();
    let pos = Arc::new(GisModel::read(&std::fs::read(format!("{models}/pos.model")).unwrap()).unwrap());
    let tagdict = TagDictionary::parse(&std::fs::read_to_string(format!("{models}/tags.tagdict")).unwrap()).ok();
    let tagger = PosTagger::new(pos.clone(), 3, tagdict);
    let stdin = std::io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let toks: Vec<String> = line.split(' ').map(str::to_string).collect();
        let size = 3usize;
        let mut prev = SeqQueue::new();
        let mut next = SeqQueue::new();
        prev.add(Seq::empty());
        let mut outsums = vec![0.0; pos.num_outcomes()];
        for i in 0..toks.len() {
            let sz = size.min(prev.len());
            for _sc in 0..sz {
                let Some(top) = prev.remove() else { break };
                let contexts = lt_engine::engine::opennlp::pos_context(i, &toks, &top.outcomes);
                pos.eval(&contexts, &mut outsums);
                let scores: Vec<f64> = outsums.clone();
                let mut temp = scores.clone();
                temp.sort_by(|a, b| b.partial_cmp(a).unwrap());
                let min = temp[temp.len().saturating_sub(size)];
                eprintln!("i={i} prior=[{:?}] min={min:.6}", top.outcomes);
                for (p, &score) in scores.iter().enumerate() {
                    if score >= min {
                        let out = &pos.outcome_names()[p];
                        let valid = match tagger.tagdict() {
                            None => true,
                            Some(dict) => match dict.get_tags(&toks[i]) {
                                None => true,
                                Some(tags) => tags.iter().any(|t| t == out),
                            },
                        };
                        if valid {
                            let ns = top.extend(out, score);
                            next.add(ns);
                        }
                    }
                }
            }
            std::mem::swap(&mut prev, &mut next);
            next = SeqQueue::new();
            let mut dump: Vec<(f64, String)> = Vec::new();
            let tmp = SeqQueue::new();
            let _ = tmp;
            // drain prev into dump then rebuild (for display only)
            let mut items = Vec::new();
            while let Some(s) = prev.remove() {
                items.push((s.score, s.outcomes.clone()));
            }
            for (s, o) in items {
                dump.push((s, o.join(" ")));
                prev.add(Seq { outcomes: o, probs: Vec::new(), score: s });
            }
            eprintln!("beam after i={i}:");
            for (s, o) in &dump {
                eprintln!("  {s:.9}\t{o}");
            }
        }
        println!("done");
    }
    let _ = fdlibm_exp;
}
