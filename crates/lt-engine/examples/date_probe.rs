//! Probe: EN_DATE_WEEKDAY rules.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let mut found = 0;
    for (idx, rule) in en.checker.rules.iter().enumerate() {
        let id = match rule {
            CheckRule::Pattern(p) => &p.info.id,
            CheckRule::Regex(r) => &r.info.id,
            CheckRule::Native(n) => &n.info().id,
        };
        if id.starts_with("EN_DATE_WEEKDAY") || id.starts_with("INVALID_DATE") {
            found += 1;
            println!("{idx}: {id}");
        }
    }
    println!("found: {found}");
    let text = "IGD Convention - Tuesday, October 7, 2014\n";
    for s in en.analyze(text) {
        for (idx, rule) in en.checker.rules.iter().enumerate() {
            let CheckRule::Pattern(p) = rule else { continue };
            if p.info.id.starts_with("EN_DATE_WEEKDAY") {
                let ms = p.match_sentence(idx, &s, &en.checker.ctx);
                for m in ms {
                    println!("match {}-{} {} {:?}", m.from_pos, m.to_pos, m.message, m.suggestions);
                }
            }
        }
    }
}
