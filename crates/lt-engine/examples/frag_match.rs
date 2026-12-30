use lt_engine::engine::unifier::UnifierConfiguration;
use lt_engine::engine::xmlrules::{load_grammar, GrammarRule};
use lt_engine::engine::performer::Performer;

fn main() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rules lang="en">
    <rule id="T1" name="t"><pattern>
        <token regexp="yes">Monday|Friday</token>
        <token>,</token>
        <token regexp="yes">0?[1-9]|[12][0-9]|3[01]</token>
        <token>/</token>
        <token regexp="yes">0?[1-9]|1[0-2]</token>
        <token>/</token>
        <token regexp="yes">\d\d\d\d</token>
    </pattern><message>m</message></rule>
</rules>"#;
    let rules = load_grammar(xml, "t.xml", false, &|_| None, &mut UnifierConfiguration::default());
    let text = "IGD Convention 2014 - Monday, 31/10/2014\n";
    let lang = Default::default();
    for r in &rules {
        let GrammarRule::Pattern(p) = r else { continue };
        let mut performer = Performer::new(&p.rule.pattern, &lang, &UnifierConfiguration::default(), false, None);
        for s in crate_analyze(&text) {
            let tokens = s.non_ws_tokens();
            performer.do_match(&s, &tokens, false, &mut |pm| {
                println!("match positions={:?} first={} last={}", pm.token_positions, pm.first_match_token, pm.last_match_token);
            });
        }
    }
}

fn crate_analyze(text: &str) -> Vec<lt_engine::engine::token::Sentence> {
    vec![]
}
