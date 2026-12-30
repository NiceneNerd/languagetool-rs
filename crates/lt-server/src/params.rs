//! Request parameters: `application/x-www-form-urlencoded` decoding of the
//! query string and of a POST body (what the Java server collects with
//! `Tools.parseParameters` — `+` is a space, `%XX` a byte).

/// Decode `%XX` escapes; `+` becomes a space when it is `form` encoding.
pub fn percent_decode(input: &str, form: bool) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' if form => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() + 1 && i + 2 < bytes.len() + 1 => {
                let hex = bytes.get(i + 1..i + 3).and_then(|h| {
                    std::str::from_utf8(h).ok().and_then(|s| u8::from_str_radix(s, 16).ok())
                });
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The `key=value` pairs of a query string or form body.
pub fn parse(input: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in input.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.push((percent_decode(key, true), percent_decode(value, true)));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn decoding_matches_urlencoding() {
        use super::*;
        assert_eq!(
            parse("text=I+can+here%21&language=en-US"),
            vec![
                ("text".to_string(), "I can here!".to_string()),
                ("language".to_string(), "en-US".to_string()),
            ]
        );
        assert_eq!(percent_decode("a%2Fb+c", true), "a/b c");
        assert_eq!(percent_decode("a%2Fb", false), "a/b");
        assert_eq!(percent_decode("a+b", false), "a+b");
        assert_eq!(percent_decode("bad%", true), "bad%");
    }
}
