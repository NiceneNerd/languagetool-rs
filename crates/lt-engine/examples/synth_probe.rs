//! Synthesizer probe: forms of "be" with VBP/VBD/VB.
use lt_engine::engine::pipeline_en::load_english_lt;
use lt_engine::engine::token::Reading;

fn main() {
    let en = load_english_lt(std::path::Path::new("../../data/en")).unwrap();
    let synth = en.checker.ctx.lang.synthesizer.as_ref().unwrap();
    let tok = Reading::from_strs("is", None, Some("be"));
    println!("VBP: {:?}", synth.synthesize(&tok, "VBP"));
    println!("VBD: {:?}", synth.synthesize(&tok, "VBD"));
    println!("VB: {:?}", synth.synthesize(&tok, "VB"));
}
