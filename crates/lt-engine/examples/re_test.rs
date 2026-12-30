use lt_engine::re::{self, Flags};
fn main() {
    let month = "January|February|March|April|May|Ju(ne|ly)|August|September|October|November|December|Jan|Feb|Mar|Apr|Ju[ln]|Aug|Sept?|Oct|Nov|Dec";
    for word in ["October", "Monday", "7", "2014"] {
        match re::compile(month, Flags::IGNORE_CASE_UNICODE_CLASS) {
            Ok(r) => println!("{word}: full={}", r.is_full_match(word)),
            Err(e) => println!("compile err: {e:?}"),
        }
    }
    let day = r"\d\d?(th)?";
    let year = r"\d\d\d\d";
    if let (Ok(d), Ok(y)) = (re::compile(day, Flags::IGNORE_CASE_UNICODE_CLASS), re::compile(year, Flags::IGNORE_CASE_UNICODE_CLASS)) {
        println!("7 day: {}", d.is_full_match("7"));
        println!("2014 year: {}", y.is_full_match("2014"));
    }
}
