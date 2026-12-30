//! Match sub-rule 3's pattern tokens one by one against the readings.
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::checker::CheckRule;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = "IGD Convention 2014 - Monday, 31/10/2014\n";
    for s in en.analyze(&text) {
        let tokens = s.non_ws_tokens();
        for rule in en.checker.rules.iter() {
            let CheckRule::Pattern(p) = rule else { continue };
            if p.info.id == "EN_DATE_WEEKDAY" && p.info.sub_id.as_deref() == Some("3") {
                for (i, t) in p.rule.pattern.tokens.iter().enumerate() {
                    for tok_i in 5..12usize {
                        for r in &tokens[tok_i].readings {
                            if t.is_matched(r) {
                                println!("elem {i} matches tok {tok_i} {:?}", r.token);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}
