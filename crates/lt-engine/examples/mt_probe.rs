//! Is EN_MULTITOKEN_SPELLING_TWO loaded, and why doesn't it fire?
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let mut found = false;
    for (i, r) in en.checker.rules.iter().enumerate() {
        if let lt_engine::engine::checker::CheckRule::Pattern(p) = r {
            if p.info.id == "EN_MULTITOKEN_SPELLING_TWO" {
                found = true;
                if p.info.sub_id.as_deref() == Some("1") {
                    println!("rule {i} MT sub1, filter_args={:?}", p.rule.filter_args);
                    println!("  pattern tokens: {}", p.rule.pattern.tokens.len());
                    for t in &p.rule.pattern.tokens {
                        println!("   pos={:?} text={:?} unknown={:?}", t.pos_tag().map(str::to_string), t.text.pattern, t.pos.as_ref().map(|x| x.pos_unknown));
                    }
                }
            }
        }
    }
    println!("multitoken rules present: {found}");
    println!("active: {:?}", {
        let mut v = Vec::new();
        for (i, r) in en.checker.rules.iter().enumerate() {
            if let lt_engine::engine::checker::CheckRule::Pattern(p) = r {
                if p.info.id == "EN_MULTITOKEN_SPELLING_TWO" {
                    v.push((i, en.checker.is_active_pub(i)));
                }
            }
        }
        v
    });
    let sentences = en.analyze("The main settlements on the west coast are around Sai Khao, Hat Kai Mook.");
    let cands = en.checker.candidates_pub(&sentences[0]);
    println!("candidate 14138: {}", cands.contains(&14138));
    let found = en.checker.check(&sentences);
    for m in &found {
        let info = en.checker.info(m.rule);
        if info.id.contains("MULTITOKEN") {
            println!("fired {} {}-{}", info.full_id(), m.from, m.to);
        }
    }
}
