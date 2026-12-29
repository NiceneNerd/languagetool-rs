//! Raw dict lookup of "be|VBP" in english_synth.dict.
use lt_engine::morfologik::Dictionary;

fn main() {
    let dict = Dictionary::load(
        std::path::Path::new("../../data/en/english_synth.dict"),
        std::path::Path::new("../../data/en/english_synth.info"),
    )
    .unwrap();
    let mut found = Vec::new();
    dict.lookup("be|VBP", &mut found);
    for w in &found {
        println!("{:?}", w);
    }
}
