//! Test the antipatterns of CAPITALIZATION[11] on the SAI sentence.
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let line = "The main settlements on the west coast are around Sai Khao, Hat Kai Mook, Hat Kai Bae, Ban Klong Prao and the fishing village of Bang Bao on the south coast.";
    let sentences = en.analyze(line);
    for (i, r) in en.checker.rules.iter().enumerate() {
        if let lt_engine::engine::checker::CheckRule::Pattern(p) = r {
            if p.info.id == "CAPITALIZATION" && p.info.sub_id.as_deref() == Some("11") {
                println!("rule {i}: {} anti_patterns={}", p.info.full_id(), p.anti_patterns.len());
                if p.info.sub_id.as_deref() == Some("11") {
                    print!("  RULE pattern: ");
                    for tok in &p.rule.pattern.tokens {
                        print!("{{text={:?} pos={:?} skip={}}} ", tok.text.pattern, tok.pos_tag().map(str::to_string), tok.skip);
                    }
                    println!();
                    for (j, ap) in p.anti_patterns.iter().enumerate() {
                        print!("  ap {j}: ");
                        for tok in &ap.rule.pattern.tokens {
                            print!("{{text={:?} pos={:?} skip={}}} ", tok.text.pattern, tok.pos_tag().map(str::to_string), tok.skip);
                        }
                        println!();
                    }
                }
                for (j, ap) in p.anti_patterns.iter().enumerate() {
                    let matches = ap.rule.match_sentence(
                        usize::MAX,
                        &sentences[0],
                        &en.checker.ctx,
                        &en.checker.ctx.disambig_unifier,
                    );
                    println!("  ap {j}: {} matches", matches.len());
                    for m in &matches {
                        println!("    at {}-{}", m.from_pos, m.to_pos);
                    }
                }
            }
        }
    }
}
