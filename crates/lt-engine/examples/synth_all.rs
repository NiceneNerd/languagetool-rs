//! Iterate english_synth.dict, print entries whose decoded form mentions be.
use lt_engine::morfologik::Dictionary;

fn main() {
    let dict = Dictionary::load(
        std::path::Path::new("../../data/en/english_synth.dict"),
        std::path::Path::new("../../data/en/english_synth.info"),
    )
    .unwrap();
    for wd in dict.lookup_session() {
        if wd.tag.contains("VBP") || wd.stem.contains("be|VBP") {
            println!("{:?}", wd);
        }
    }
}
