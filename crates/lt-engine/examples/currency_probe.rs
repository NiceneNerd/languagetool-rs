//! Probe: the CURRENCY rule's filter and match.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    for (idx, rule) in en.checker.rules.iter().enumerate() {
        let CheckRule::Regex(r) = rule else { continue };
        if r.info.id == "CURRENCY" {
            println!("CURRENCY filter: {:?}", r.filter.as_ref().map(|f| match f {
                lt_engine::engine::rule::FilterRef::Native(_) => "native",
                lt_engine::engine::rule::FilterRef::Unsupported(c) => c,
            }));
            let text = "I have 5-10$ for you.\n";
            for s in en.analyze(text) {
                let ms = r.match_sentence(idx, &s, &en.checker.ctx);
                for m in ms {
                    println!("match {}-{} {:?}", m.from_pos, m.to_pos, m.suggestions);
                }
            }
        }
    }
}
