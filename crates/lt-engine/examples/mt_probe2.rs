//! MultitokenSpeller suggestions for "Sai Khao".
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::spelling::{MultitokenEntries, MultitokenSpeller};
use std::sync::Arc;

fn main() {
    let path = std::path::Path::new("../../data/en");
    let en = load_english_lt(path).unwrap();
    let tagger = en.checker.ctx.lang.tagger.clone().unwrap();
    let synth = en.checker.ctx.lang.synthesizer.clone().unwrap();
    let analyzer = en.analyzer.clone();
    let tokenize: lt_engine::engine::spelling::Tokenize =
        Arc::new(move |text: &str| analyzer.word_tokenizer().tokenize(text));
    let speller_rule = Arc::new(
        lt_engine::engine::spelling::speller_rule::FrenchSpellerRule::load_english(
            path, tokenize, tagger, synth,
        )
        .unwrap(),
    );
    let entries = MultitokenEntries::english_entries(path);
    let mt = MultitokenSpeller::english(path, speller_rule);
    let _ = entries;
    println!(
        "suggestions for 'Sai Khao': {:?}",
        mt.suggestions("Sai Khao", false)
    );
}
