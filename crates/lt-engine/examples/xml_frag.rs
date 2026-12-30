use lt_engine::engine::unifier::UnifierConfiguration;
use lt_engine::engine::xmlrules::load_grammar;

fn main() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rules lang="en">
    <rulegroup id="TEST_RG" name="test">
        <rule>
            <pattern>
                <token regexp="yes">Monday|Friday</token>
                <token min="0">,</token>
                <token regexp="yes">\d\d?(th)?</token>
                <token regexp="yes">October|November</token>
                <token regexp="yes">\d\d\d\d</token>
            </pattern>
            <message>test</message>
        </rule>
    </rulegroup>
</rules>"#;
    let rules = load_grammar(xml, "test.xml", false, &|_| None, &mut UnifierConfiguration::default());
    for r in &rules {
        if let lt_engine::engine::xmlrules::GrammarRule::Pattern(p) = r {
            println!("{} elements: {}", p.info.id, p.rule.pattern.tokens.len());
        }
    }
}
