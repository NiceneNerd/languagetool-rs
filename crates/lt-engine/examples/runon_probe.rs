//! Run-on candidates for a word, from the ported speller.
use lt_engine::morfologik::speller::Speller;
use lt_engine::morfologik::{Dictionary, Fsa};
use std::sync::Arc;

fn main() {
    let dict = Arc::new(
        Dictionary::load(
            std::path::Path::new("../../data/en/hunspell/en_US.dict"),
            std::path::Path::new("../../data/en/hunspell/en_US.info"),
        )
        .unwrap(),
    );
    let mut speller = Speller::new(&dict);
    for word in ["vox", "Sa"] {
        
        println!(
            "{word}: in_dict={} runons={:?} freq_v={} freq_ox={}",
            speller.is_in_dictionary(word),
            speller.replace_run_on_words(word),
            speller.frequency("v"),
            speller.frequency("ox"),
        );
    }
}
