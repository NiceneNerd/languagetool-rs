// quick check of the antipattern regex compile + overlap
use lt_engine::re::{self, Flags};
fn main() {
    let text = "I have 5-10$ for you.";
    let pat = r"\d[-–—]\d{1,10}[$€£¥฿]";
    match re::compile(pat, Flags::default()) {
        Ok(r) => {
            let chars: Vec<char> = text.chars().collect();
            let mut start = 0;
            while let Some(caps) = r.find_chars(&chars, start) {
                println!("match spans: {:?}", caps.spans[0]);
                let (s, e) = caps.spans[0].unwrap();
                start = if e > s { e } else { e + 1 };
            }
        }
        Err(e) => println!("compile error: {:?}", e),
    }
}
