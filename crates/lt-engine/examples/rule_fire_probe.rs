//! Check whether specific grammar rules fire on their example sentences.
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::checker::CheckRule;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let cases: &[(&str, &str, &str)] = &[
        ("EN_CONTRACTION_SPELLING", "id", "The Unreal game engine, simply called Unreal Engine, was seen as a major rival to id Software's Id Tech."),
        ("NUMBERS_IN_WORDS", "Go0d", "Go0d morning!"),
        ("HAVE_A_LOOK", "have a look", "Let's go inside and have a look at who's there."),
        ("EN_SPLIT_WORDS_HYPHEN", "break- up", "The break- up was painful."),
    ];
    let sentences = en.analyze(cases[0].2);
    let _ = sentences;
    for (rid, needle, text) in cases {
        // find the rule's index
        let mut indices = Vec::new();
        for (i, r) in en.checker.rules.iter().enumerate() {
            if let CheckRule::Pattern(p) = r {
                if p.info.id == *rid {
                    indices.push(i);
                }
            }
        }
        let sentences = en.analyze(text);
        let matches = en.checker.check(&sentences);
        let fired: Vec<String> = matches.iter().map(|m| en.checker.info(m.rule).full_id()).collect();
        println!("{} on {:?}: {} total matches; rule indices {:?}", rid, needle, matches.len(), indices);
        let hit = matches.iter().any(|m| {
            let s = &sentences;
            let _ = s;
            let text_slice = &text[..];
            text_slice[m.from..m.to].contains(needle)
        });
        println!("  fired-with-needle: {hit}; fired ids: {fired:?}");
    }
}
