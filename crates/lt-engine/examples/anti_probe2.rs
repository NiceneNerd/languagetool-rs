//! Run the CAPITALIZATION[11] antipatterns via replace() and check immunization.
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let line = "The main settlements on the west coast are around Sai Khao, Hat Kai Mook, Hat Kai Bae, Ban Klong Prao and the fishing village of Bang Bao on the south coast.";
    let sentences = en.analyze(line);
    for (i, r) in en.checker.rules.iter().enumerate() {
        if let lt_engine::engine::checker::CheckRule::Pattern(p) = r {
            if p.info.id == "CAPITALIZATION" && p.info.sub_id.as_deref() == Some("11") {
                for (j, ap) in p.anti_patterns.iter().enumerate() {
                    if let Some(next) = ap.replace(&sentences[0], &en.checker.ctx) {
                        let immunized: Vec<String> = next
                            .tokens
                            .iter()
                            .filter(|t| t.immunized)
                            .map(|t| t.token.to_string())
                            .collect();
                        println!("ap {j}: immunized {:?}", immunized);
                    } else {
                        println!("ap {j}: no match");
                    }
                }
            }
        }
    }
}
