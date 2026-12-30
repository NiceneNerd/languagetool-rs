//! Probe: sub-rule 3's real pattern match + DateCheckFilter result.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::performer::Performer;
use lt_engine::engine::rule::{resolve_filter_arguments, FilterRef};
use lt_engine::engine::unifier::UnifierConfiguration;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = "IGD Convention 2014 - Monday, 31/10/2014\n";
    for s in en.analyze(&text) {
        let tokens = s.non_ws_tokens();
        for (idx, rule) in en.checker.rules.iter().enumerate() {
            let CheckRule::Pattern(p) = rule else { continue };
            if p.info.id == "EN_DATE_WEEKDAY" && p.info.sub_id.as_deref() == Some("3") {
                let mut hits = Vec::new();
                {
                    let mut performer = Performer::new(&p.rule.pattern, &en.checker.ctx.lang, &en.checker.ctx.unifier, false, None);
                    performer.do_match(&s, &tokens, false, &mut |pm| hits.push(pm));
                }
                for pm in &hits {
                    println!("raw match pos={:?} first={} last={}", pm.token_positions, pm.first_match_token, pm.last_match_token);
                    let pattern_tokens = &tokens[pm.first_match_token..=pm.last_match_token];
                    let args = resolve_filter_arguments(p.rule.filter_args.as_deref().unwrap_or(""), pattern_tokens, &pm.token_positions);
                    println!("args: {:?}", args);
                    if let (Some(args), Some(FilterRef::Native(f))) = (args, &p.rule.filter) {
                        let rm = lt_engine::engine::rule::RuleMatch::new(
                            idx, &s.text, 25, 35, 25, 35, "The date \\3 \\4 \\5 is not a {day}, but a {realDay}.".into(), "".into(), false, false, "",
                        );
                        let out = f.accept(rm, &args, 0, pattern_tokens, &pm.token_positions, &s, &en.checker.ctx);
                        println!("filter: {:?}", out.map(|o| (o.from_pos, o.to_pos, o.message, o.suggestions)));
                    }
                }
            }
        }
    }
}
