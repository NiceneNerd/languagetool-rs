//! Probe DateCheckFilter args + result on the loaded rule.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::rule::resolve_filter_arguments;
use lt_engine::engine::rule::FilterRef;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = "IGD Convention - Tuesday, October 7, 2014\n";
    for s in en.analyze(&text) {
        let tokens = s.non_ws_tokens();
        for (idx, rule) in en.checker.rules.iter().enumerate() {
            let CheckRule::Pattern(p) = rule else { continue };
            if p.info.id == "EN_DATE_WEEKDAY" && p.info.sub_id.as_deref() == Some("2") {
                println!("filter_args: {:?}", p.rule.filter_args);
                let first = 4usize; // 'Tuesday'
                let pattern_tokens = &tokens[first..=9.min(tokens.len() - 1)];
                println!("pattern_tokens: {:?}", pattern_tokens.iter().map(|t| &*t.token).collect::<Vec<_>>());
                let positions: Vec<usize> = vec![1, 1, 1, 1, 1, 1];
                let args = resolve_filter_arguments(p.rule.filter_args.as_deref().unwrap_or(""), pattern_tokens, &positions);
                println!("resolved: {:?}", args);
                if let (Some(args), Some(FilterRef::Native(f))) = (args, &p.rule.filter) {
                    let rm = lt_engine::engine::rule::RuleMatch::new(
                        idx, &s.text, 21, 40, 21, 40, "msg".into(), "short".into(), false, false, "",
                    );
                    let out = f.accept(rm, &args, 0, pattern_tokens, &positions, &s, &en.checker.ctx);
                    println!("filter result: {:?}", out.map(|o| (o.from_pos, o.to_pos, o.message)));
                }
            }
        }
    }
}
