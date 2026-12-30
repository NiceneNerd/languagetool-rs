//! Dump the loaded pattern tokens of the EN_DATE_WEEKDAY sub-rules.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    for rule in en.checker.rules.iter() {
        let CheckRule::Pattern(p) = rule else { continue };
        if p.info.id == "EN_DATE_WEEKDAY" && p.info.sub_id.as_deref() == Some("3") && p.info.id == "EN_DATE_WEEKDAY" {
            for (i, t) in p.rule.pattern.tokens.iter().enumerate() {
                println!("{i}: skip={} max_occ={} text={:?} test_string={} may_omit={}",
                    t.skip, t.max_occurrence, t.text.pattern, t.test_string, t.may_be_omitted);
            }
            println!("elements: {}", p.rule.pattern.tokens.len());
        }
    }
}
