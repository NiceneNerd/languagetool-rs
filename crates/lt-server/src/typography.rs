//! `Language.toAdvancedTypography`: what the v2 API applies to messages and
//! short messages (`RuleMatchesAsJsonSerializer.cleanSuggestion`). The
//! engine's raw messages carry `<suggestion>` markup; this turns it into the
//! language's typographic quotes and fixes up apostrophes, ellipses and
//! (for French) the non-breaking spaces.

use std::sync::OnceLock;

use lt_engine::re::{Flags, Regex};

/// Case-sensitive, as Java's `Pattern.compile`.
fn plain(src: &str) -> Regex {
    Regex::new(
        src,
        Flags {
            case_insensitive: false,
            unicode_case: false,
            dotall: false,
            multiline: false,
            comments: false,
            unicode_class: false,
        },
    )
    .expect("static regex")
}

/// The opening/closing quotes of the language (`getOpeningDoubleQuote`...).
#[derive(Clone, Copy)]
pub struct Quotes {
    pub open_single: &'static str,
    pub close_single: &'static str,
    pub open_double: &'static str,
    pub close_double: &'static str,
}

pub const ENGLISH: Quotes = Quotes {
    open_single: "‘",
    close_single: "’",
    open_double: "“",
    close_double: "”",
};

pub const FRENCH: Quotes = Quotes {
    open_single: "‘",
    close_single: "’",
    open_double: "«",
    close_double: "»",
};

/// The `<suggestion>` contents are kept out of the typographic rewrites and
/// wrapped in quotes at the end: Java replaces each with a `\N` placeholder
/// and restores them last.
fn preserve_suggestions(input: &str) -> (String, Vec<String>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| plain("<suggestion>(.+?)</suggestion>"));
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut preserved = Vec::new();
    let mut pos = 0;
    while let Some(c) = re.find_chars(&chars, pos) {
        let (s, e) = c.spans[0].unwrap();
        let (g0, g1) = c.spans[1].unwrap();
        out.extend(chars[pos..s].iter());
        out.push('\\');
        out.push_str(&preserved.len().to_string());
        preserved.push(chars[g0..g1].iter().collect());
        pos = e;
    }
    out.extend(chars[pos..].iter());
    (out, preserved)
}

/// The base transformation (`Language.toAdvancedTypography` with advanced
/// typography enabled), with the quotes of the language.
pub fn to_advanced_typography(input: &str, q: &Quotes) -> String {
    static NBSPACE1: OnceLock<Regex> = OnceLock::new();
    static NBSPACE2: OnceLock<Regex> = OnceLock::new();
    static APOSTROPHE: OnceLock<Regex> = OnceLock::new();
    static QUOTED_CHAR: OnceLock<Regex> = OnceLock::new();
    static TYPO1: OnceLock<Regex> = OnceLock::new();
    static TYPO2: OnceLock<Regex> = OnceLock::new();
    static TYPO3: OnceLock<Regex> = OnceLock::new();
    static TYPO4: OnceLock<Regex> = OnceLock::new();
    static TYPO5: OnceLock<Regex> = OnceLock::new();
    let nbspace1 = NBSPACE1.get_or_init(|| plain(r"\b([a-zA-Z]\.) ([a-zA-Z]\.)"));
    let nbspace2 = NBSPACE2.get_or_init(|| plain(r"\b([a-zA-Z]\.) "));
    let apostrophe = APOSTROPHE.get_or_init(|| plain(r"([\p{L}\d-])'([\p{L}«])"));
    let quoted_char = QUOTED_CHAR.get_or_init(|| plain(" '(.)'"));
    let typo1 = TYPO1.get_or_init(|| plain("([\u{202f}\u{a0} «\"(])'"));
    let typo2 = TYPO2.get_or_init(|| plain("'([\u{202f}\u{a0} !\\?,\\.;:\"\\)])"));
    let typo3 = TYPO3.get_or_init(|| plain("‘s\\b([^’])"));
    let typo4 = TYPO4.get_or_init(|| plain("([ (])\""));
    let typo5 = TYPO5.get_or_init(|| plain("\"([\u{202f}\u{a0} !\\?,\\.;:\\)])"));

    let (mut out, preserved) = preserve_suggestions(input);

    // Ellipsis (for all languages?)
    out = out.replace("...", "…");

    // non-breaking space between abbreviations
    out = nbspace1.replace_all(&out, "$1\u{a0}$2");
    out = nbspace2.replace_all(&out, "$1\u{a0}");

    // apostrophe between letters becomes the closing single quote
    out = apostrophe.replace_all(&out, "$1’$2");

    // single quotes
    if out.starts_with('\'') {
        out = format!("{}{}", q.open_single, &out[1..]);
    }
    if out.ends_with('\'') {
        out = out[..out.len() - 1].to_string() + q.close_single;
    }
    out = quoted_char.replace_all(&out, &format!(" {}$1{}", q.open_single, q.close_single));
    out = typo1.replace_all(&out, &format!("$1{}", q.open_single));
    out = typo2.replace_all(&out, &format!("{}$1", q.close_single));
    out = typo3.replace_all(&out, "’s$1");

    // double quotes
    if out.starts_with('"') {
        out = format!("{}{}", q.open_double, &out[1..]);
    }
    if out.ends_with('"') {
        out = out[..out.len() - 1].to_string() + q.close_double;
    }
    out = typo4.replace_all(&out, &format!("$1{}", q.open_double));
    out = typo5.replace_all(&out, &format!("{}$1", q.close_double));

    // restore the suggestion contents, wrapped in the double quotes
    for (i, content) in preserved.iter().enumerate() {
        let placeholder = format!("\\{i}");
        let quoted = format!("{}{}{}", q.open_double, content, q.close_double);
        if let Some(at) = out.find(&placeholder) {
            out.replace_range(at..at + placeholder.len(), &quoted);
        }
    }
    out.replace("<suggestion>", q.open_double)
        .replace("</suggestion>", q.close_double)
}

/// French adds its own apostrophe cases and the non-breaking (thin) spaces.
pub fn to_advanced_typography_french(input: &str) -> String {
    static BEFORE_APOS1: OnceLock<Regex> = OnceLock::new();
    static BEFORE_APOS2: OnceLock<Regex> = OnceLock::new();
    static BEFORE_APOS3: OnceLock<Regex> = OnceLock::new();
    const BEFORE: &str = "([cjnmtsldCJNMTSLD]|qu|jusqu|lorsqu|puisqu|quoiqu|Qu|Jusqu|Lorsqu|\
                          Puisqu|Quoiqu|QU|JUSQU|LORSQU|PUISQU|QUOIQU)";
    let ba1 = BEFORE_APOS1.get_or_init(|| plain(&format!("(\\b{BEFORE})'")));
    let ba2 = BEFORE_APOS2.get_or_init(|| plain(&format!("(\\b{BEFORE})’\"")));
    let ba3 = BEFORE_APOS3.get_or_init(|| plain(&format!("(\\b{BEFORE})’'")));

    let q = &FRENCH;
    let mut out = to_advanced_typography(input, q);

    // special cases: apostrophe + quotation marks
    out = ba1.replace_all(&out, "$1’");
    out = ba2.replace_all(&out, &format!("$1’{}", q.open_double));
    out = ba3.replace_all(&out, &format!("$1’{}", q.open_single));

    // non-breaking (thin) space before the French double punctuation, and
    // inside the quotation marks
    for (from, to) in [
        ("\u{a0};", "\u{202f};"),
        ("\u{a0}!", "\u{202f}!"),
        ("\u{a0}?", "\u{202f}?"),
        (";", "\u{202f};"),
        ("!", "\u{202f}!"),
        ("?", "\u{202f}?"),
        (":", "\u{a0}:"),
        ("»", "\u{a0}»"),
        ("«", "«\u{a0}"),
        ("\u{a0}\u{a0}", "\u{a0}"),
        ("\u{202f}\u{202f}", "\u{202f}"),
        ("  ", " "),
        ("\u{a0} ", "\u{a0}"),
        (" \u{a0}", "\u{a0}"),
        (" \u{202f}", "\u{202f}"),
        ("\u{202f} ", "\u{202f}"),
    ] {
        out = out.replace(from, to);
    }
    out
}

/// `cleanSuggestion` for a language: the API's message text.
pub fn clean_suggestion(message: &str, language: lt_engine::api::Language) -> String {
    match language {
        lt_engine::api::Language::English => to_advanced_typography(message, &ENGLISH),
        lt_engine::api::Language::French => to_advanced_typography_french(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_become_english_double_quotes() {
        assert_eq!(
            clean_suggestion("Did you mean <suggestion>hear</suggestion>?", lt_engine::api::Language::English),
            "Did you mean “hear”?"
        );
    }

    #[test]
    fn ellipses_and_straight_quotes_are_typographic() {
        // The suggestion content is preserved verbatim: the "..." inside it
        // would stay "..." while the outer one becomes "…".
        assert_eq!(
            to_advanced_typography("Wait... <suggestion>don't...</suggestion>", &ENGLISH),
            "Wait… “don't...”"
        );
    }

    #[test]
    fn apostrophes_of_letters_close() {
        assert_eq!(
            to_advanced_typography("the dog's bone", &ENGLISH),
            "the dog’s bone"
        );
    }

    #[test]
    fn french_quotes_and_thin_spaces() {
        // The restored suggestion gets the same French spacing as the rest
        // (the rewrites run after the restore), and `?` takes a thin space.
        assert_eq!(
            clean_suggestion("Vouliez-vous dire « <suggestion>malgré</suggestion> » ?", lt_engine::api::Language::French),
            "Vouliez-vous dire «\u{a0}«\u{a0}malgré\u{a0}»\u{a0}»\u{202f}?"
        );
    }
}
