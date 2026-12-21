//! Print non-ws token start positions of one sentence.
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let line = "Yes, but it’s energy content is much less.";
    let sents = en.analyze(line);
    for s in &sents {
        for (i, t) in s.tokens.iter().enumerate() {
            println!(
                "{i} nonws? start={} tok={:?} text_len={:?} end={}",
                t.start_pos,
                &*t.token,
                t.text_len,
                t.end_pos()
            );
        }
    }
}
