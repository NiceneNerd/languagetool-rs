//! MultitokenSpeller suggestions for "Sai Khao".
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::spelling::{MultitokenEntries, MultitokenSpeller};
use std::sync::Arc;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    // find the English speller rule via a fresh load
    let speller_rule = Arc::new(
        lt_engine::engine::spelling::speller_rule::FrenchSpellerRule::load_english(
            std::path::Path::new("../../data/en"),
            Arc::new(|text: &str| {
                lt_engine::engine::tokenize_en::EnglishWordTokenizer::new(|_| false).tokenize(text)
            }),
        )
        .unwrap(),
    );
    let entries = MultitokenEntries::english_entries(std::path::Path::new("../../data/en"));
    let mt = MultitokenSpeller::english(std::path::Path::new("../../data/en"), speller_rule);
    let _ = entries;
    println!("suggestions for 'Sai Khao': {:?}", mt.suggestions("Sai Khao", false));
}
