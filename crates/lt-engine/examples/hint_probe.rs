//! Is IT_IS[5] in the by_token index for "but", and is it a candidate?

use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    // find the rule index
    let mut idx = None;
    for (i, r) in en.checker.rules.iter().enumerate() {
        if let lt_engine::engine::checker::CheckRule::Pattern(p) = r {
            if p.info.id == "IT_IS" && p.info.sub_id.as_deref() == Some("5") {
                idx = Some(i);
            }
        }
    }
    println!("rule index: {:?}", idx);
    let raw = en.analyzer.raw_sentence("Yes, but it’s energy content is much less.");
    let s = en.disambiguator.disambiguate(raw, &en.checker.ctx);
    let cands = en.checker.candidates_pub(&s);
    println!("candidate: {:?}", idx.map(|i| cands.contains(&(i as u32))));
}
