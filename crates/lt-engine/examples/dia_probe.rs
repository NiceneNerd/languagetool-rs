//! Probe: run the EN_DIACRITICS rule alone on a sentence.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    full_check();
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    for (idx, rule) in en.checker.rules.iter().enumerate() {
        let CheckRule::Native(n) = rule else { continue };
        let id = &n.info().id;
        if id.starts_with("EN_DIACRITICS") || id.contains("SIMPLE_REPLACE") {
            println!("rule {idx}: {id}");
        }
    }
    // find the diacritics rule and run it
    for (idx, rule) in en.checker.rules.iter().enumerate() {
        let CheckRule::Native(n) = rule else { continue };
        if n.info().id == "EN_DIACRITICS_REPLACE_ORTHOGRAPHY" {
            let text = "Also, in the Baha'i view, souls will be able.\n";
            let sentences = en.analyze(text);
            for s in &sentences {
                let ms = n.match_sentence(idx, s, &en.checker.ctx);
                println!("diacritics matches: {}", ms.len());
                for m in ms {
                    println!("  {}-{} {}", m.from_pos, m.to_pos, m.message);
                }
            }
        }
    }
}

// Full pipeline check on the same text.
#[allow(dead_code)]
fn full_check() {
    let en = lt_engine::engine::pipeline_en::load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = "Also, in the Baha'i view, souls will be able.\n";
    let sentences = en.analyze(text);
    let found = en.checker.check(&sentences);
    for f in &found {
        println!("{}: {}-{} {:?}", en.checker.info(f.rule).id, f.from, f.to, f.suggestions);
    }
}
