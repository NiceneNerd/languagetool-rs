//! Why doesn't HAVE_A_LOOK[5] fire?
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = "Let's go inside and have a look at who's there.";
    let sentences = en.analyze(text);
    println!("total rules: {}", en.checker.rules.len());
    // check that the en-US grammar file contributed rules
    let mut from_us = 0;
    for r in en.checker.rules.iter() {
        if let CheckRule::Pattern(p) = r {
            if p.info.source_file.contains("en-US") {
                from_us += 1;
            }
        }
    }
    println!("rules from en-US files: {from_us}");
    let mut found = None;
    for (i, r) in en.checker.rules.iter().enumerate() {
        let id = match r {
            CheckRule::Pattern(p) => &p.info.id,
            CheckRule::Regex(x) => &x.info.id,
            CheckRule::Native(n) => n.info().id.as_str(),
        };
        if id.contains("HAVE_A_LOOK") {
            let kind = match r {
                CheckRule::Pattern(_) => "pattern",
                CheckRule::Regex(_) => "regex",
                _ => "native",
            };
            println!("found at {i} as {kind}, sub={:?}", r.info().sub_id);
            found = Some((i, kind.contains("pattern")));
        }
    }
    let Some((idx, is_pattern)) = found else {
        println!("HAVE_A_LOOK not loaded at all");
        return;
    };
    let cands = en.checker.candidates_pub(&sentences[0]);
    println!("candidate: {}", cands.contains(&(idx as u32)));
    if is_pattern {
        if let CheckRule::Pattern(p) = &en.checker.rules[idx] {
            let m = p
                .rule
                .match_sentence_bounded(
                    idx,
                    &sentences[0],
                    &en.checker.ctx,
                    &en.checker.ctx.disambig_unifier,
                    0,
                    usize::MAX,
                )
                .len();
            println!("matches: {m}");
        }
    }
    let out = en.checker.check(&sentences);
    let fired: Vec<String> = out.iter().map(|m| en.checker.info(m.rule).full_id()).collect();
    println!("checker matches: {fired:?}");
}
