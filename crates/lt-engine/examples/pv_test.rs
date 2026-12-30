use lt_engine::re::{self, Flags};
fn main() {
    for (name, pat) in [("day", r"\d\d?(th)?"), ("weekday", "Monday|Wednesday|T(ue|hur)sday|Friday|S(atur|un)day|Mon?|Tu(e|es)?|We(d|ds)?|Th(u|ur|urs)?|Fri?|Sat?|Sun?"), ("month", "January|February|March|April|May|Ju(ne|ly)|August|September|October|November|December|Jan|Feb|Mar|Apr|Ju[ln]|Aug|Sept?|Oct|Nov|Dec")] {
        let r = re::compile(pat, Flags::IGNORE_CASE).unwrap();
        println!("{name}: possible_values = {:?}", r.possible_values().map(|v| v.len()));
        let sm = lt_engine::engine::pattern::StringMatcher::create(pat, true, false);
        for w in ["Monday", "October", "7", "7th", "2014"] {
            println!("  {name} matches {w:?}: {}", sm.matches(w));
        }
    }
}
