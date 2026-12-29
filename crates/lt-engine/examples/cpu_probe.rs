//! Probe: which speller stage produces the extra suggestion for 'cpu'.
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::spelling::speller_rule::FrenchSpellerRule;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    for (idx, rule) in en.checker.rules.iter().enumerate() {
        let lt_engine::engine::checker::CheckRule::Native(n) = rule else { continue };
        if n.info().id == "MORFOLOGIK_RULE_EN_US" {
            let r = n
                .as_any()
                .downcast_ref::<lt_engine::engine::spelling::speller_rule::EnglishSpellerNativeRule>()
                .unwrap();
            let word = "cpu";
            let s1 = r.0.speller1.suggestions(word);
            let s2 = r.0.speller2.suggestions(word);
            let s3 = r.0.speller3.suggestions(word);
            for (name, list) in [("sp1", &s1), ("sp2", &s2), ("sp3", &s3)] {
                let has = list.iter().any(|s| s.word == "C++");
                println!("{name}: {} candidates, C++ present: {}", list.len(), has);
            }
            println!("calc: {}", {
                let v = r.0.spelling_suggestions(word);
                format!("{} items, C++ present: {}", v.len(), v.iter().any(|s| s == "C++"))
            });
            let _ = idx;
        }
    }
    let _ = std::marker::PhantomData::<FrenchSpellerRule>;
}
