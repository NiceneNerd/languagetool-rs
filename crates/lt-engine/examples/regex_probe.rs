//! Inspect how a regex rule was loaded from grammar.xml.
use lt_engine::engine::xmlrules::{load_grammar, GrammarRule};

fn main() {
    let xml = std::fs::read_to_string("../../data/en/grammar.xml").unwrap();
    let mut unifier = Default::default();
    let rules = load_grammar(&xml, "grammar.xml", false, &|_| None, &mut unifier);
    for r in &rules {
        if let GrammarRule::Regex(re) = r {
            if re.info.id == "CONSECUTIVE_SPACES" {
                println!("found regex rule: {}", re.info.id);
                println!("pattern: {:?}", re.pattern.source());
            }
        }
    }
}
