//! Probe: raw pattern matches (no filter) for the EN_DATE_WEEKDAY rules.
use lt_engine::engine::checker::CheckRule;
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::rule::RuleContext;
use lt_engine::engine::unifier::UnifierConfiguration;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let text = std::env::args().nth(1).unwrap_or_else(|| "Tuesday, October 7, 2014".into()) + "
";
    for s in en.analyze(&text) {
        let tokens = s.non_ws_tokens();
        for (i, t) in tokens.iter().enumerate() {
            println!("tok {i}: {:?}", t.token);
        }
        for (idx, rule) in en.checker.rules.iter().enumerate() {
            let CheckRule::Pattern(p) = rule else { continue };
            if p.info.id == "EN_DATE_WEEKDAY" {
                println!("sub {:?} elements={} first={:?}",
                    p.info.sub_id, p.rule.pattern.tokens.len(),
                    p.rule.pattern.tokens.first().map(|t| &*t.text.pattern));
                // match WITHOUT the filter: use the raw matcher
                let ctx = RuleContext {
                    lang: en.checker.ctx.lang.clone(),
                    unifier: UnifierConfiguration::default(),
                    disambig_unifier: UnifierConfiguration::default(),
                };
                let mut hits: Vec<(Vec<usize>, usize, usize)> = Vec::new();
                {
                    let mut performer = lt_engine::engine::performer::Performer::new(&p.rule.pattern, &ctx.lang, &ctx.unifier, false, None);
                    performer.do_match(&s, &tokens, false, &mut |pm: lt_engine::engine::performer::PatternMatch| {
                        hits.push((pm.token_positions.clone(), pm.first_match_token, pm.last_match_token));
                    });
                }
                for (pos, first, last) in &hits {
                    println!("sub {:?} RAW MATCH positions={:?} first={first} last={last}", p.info.sub_id, pos);
                }
                let _ = idx;
            }
        }
    }
}
