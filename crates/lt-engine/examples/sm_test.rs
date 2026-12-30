use lt_engine::engine::pattern::StringMatcher;
fn main() {
    let day = StringMatcher::create("0?[1-9]|[12][0-9]|3[01]", true, false);
    for w in ["31", "10", "3", "2014"] {
        println!("{w}: {}", day.matches(w));
    }
}
