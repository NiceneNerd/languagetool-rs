fn main() {
    let re = lt_engine::re::Regex::new("[\\p{Punct}…–—&&[^\"'_]]", lt_engine::re::Flags::default()).unwrap();
    for s in ["Gaels", ",", "(", "\"", "'"] {
        println!("{s:?}: full={}", re.is_full_match(s));
    }
    let punct_marks = lt_engine::re::Regex::new("[\\?\\.!,]", lt_engine::re::Flags::default()).unwrap();
    for s in [",", ".", "?"] {
        println!("punct_marks {s:?}: full={}", punct_marks.is_full_match(s));
    }
}
