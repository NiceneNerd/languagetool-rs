//! Bisect where the DOCTYPE entity scanning fails.
use lt_engine::xml::Parser;

fn main() {
    let xml = std::fs::read_to_string("../../data/en/grammar.xml").unwrap();
    let end = xml.find("]>").unwrap();
    let prolog = &xml[..end + 2];
    for cut in [1500usize, 1700, 1900, 2100, 2500, 3000, 4000, 5000, 10000, 30000, 51000] {
        let mut e = cut.min(prolog.len());
        while !prolog.is_char_boundary(e) {
            e += 1;
        }
        let p = Parser::new(&prolog[..e]);
        println!("cut at {cut}: {} entities", p.entity_count());
    }
}
