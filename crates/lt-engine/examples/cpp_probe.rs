//! Probe: candidates for 'cpu' from both dictionaries.
use lt_engine::morfologik::Dictionary;
use lt_engine::engine::spelling::morfologik_speller::MorfologikSpeller;
use std::sync::Arc;
use std::path::Path;

fn main() {
    plain_probe();
    let dir = Path::new("../../data/en/hunspell");
    let dict = Arc::new(Dictionary::load(dir.join("en_US.dict"), dir.join("en_US.info")).unwrap());
    let sp = MorfologikSpeller::new(dict, 1);
    println!("binary dict: misspelled(C++) = {}", sp.is_misspelled("C++"));
    let cands: Vec<String> = sp.suggestions("cpu").into_iter().map(|s| s.word).collect();
    println!("binary candidates contain C++: {}", cands.contains(&"C++".to_string()));
}

#[allow(dead_code)]
fn plain_probe() {
    use lt_engine::engine::spelling::fsa_builder::fsa_from_lines;
    use lt_engine::engine::spelling::wordlist::speller_lines_en;
    let dir = Path::new("../../data/en/hunspell");
    let dict = Arc::new(Dictionary::load(dir.join("en_US.dict"), dir.join("en_US.info")).unwrap());
    let mut chained = String::new();
    for name in ["spelling.txt", "spelling_global.txt", "multiwords.txt", "spelling_en-US.txt"] {
        if let Ok(c) = std::fs::read_to_string(dir.parent().unwrap().join(name)) {
            chained.push_str(&c);
        }
        if let Ok(c) = std::fs::read_to_string(dir.join(name)) {
            chained.push_str(&c);
        }
    }
    let lines = speller_lines_en(&chained);
    let fsa = fsa_from_lines(&lines).unwrap();
    let plain = Arc::new(Dictionary::new(fsa, dict.metadata.clone()));
    for dist in [1usize, 2] {
        let plain_sp = MorfologikSpeller::new(plain.clone(), dist);
        let cands: Vec<String> = plain_sp
            .suggestions("cpu")
            .into_iter()
            .map(|s| s.word)
            .collect();
        println!("plain d={dist}: {} candidates, C++ present: {}", cands.len(), cands.contains(&"C++".to_string()));
    }
}
