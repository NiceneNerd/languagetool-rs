fn main() {
    let xml = std::fs::read_to_string("../../data/models/tags.tagdict").unwrap();
    match lt_engine::engine::opennlp::TagDictionary::parse(&xml) {
        Ok(d) => println!("tagdict: {} entries, brave={:?}, Cabrera={:?}",
            d.map_len(), d.get_tags("brave").map(|v| v.join(",")), d.get_tags("Cabrera").map(|v| v.join(","))),
        Err(e) => println!("tagdict: ERR {e}"),
    }
}
