//! The French user-visible strings of the rules: the entries of LanguageTool's
//! `MessagesBundle_fr.properties` that the ported rules read with
//! `messages.getString(key)`. The constants are named after the bundle keys.

pub const DESC_COMMA_WHITESPACE: &str =
    "Espace devant «\u{a0},\u{a0}», «\u{a0})\u{a0}» ou après «\u{a0}(\u{a0}»";
pub const NO_SPACE_AFTER: &str = "Ne placez pas d'espace après une parenthèse ouvrante.";
pub const NO_SPACE_AROUND_QUOTES: &str = "Ne placez pas des espaces autour des guillemets.";
pub const MISSING_SPACE_AFTER_COMMA: &str = "Insérez une espace après la virgule.";
pub const NO_SPACE_BEFORE: &str = "Ne placez pas d'espace avant une parenthèse fermante.";
pub const SPACE_AFTER_COMMA: &str = "Insérez une espace après la virgule et non avant.";
pub const NO_SPACE_BEFORE_DOT: &str = "Ne placez pas d'espace avant le point.";
pub const DESC_DOUBLE_PUNCT: &str = "Deux virgules ou points consécutifs";
pub const DOUBLE_DOTS_SHORT: &str = "Deux points consécutifs";
pub const DOUBLE_COMMAS_SHORT: &str = "Deux virgules consécutives";
pub const TWO_DOTS: &str = "Deux points consécutifs";
pub const TWO_COMMAS: &str = "Deux virgules consécutives";
pub const DESC_UNPAIRED_BRACKETS: &str =
    "Guillemet, parenthèse ou autres symboles similaires fermants ou ouvrants manquants";
/// `{0}` stands for the missing symbol.
pub const UNPAIRED_BRACKETS: &str =
    "Pas de correspondance fermante ou ouvrante pour le caractère « {0} »";
pub const DESC_UPPERCASE_SENTENCE: &str = "Absence de majuscule en début de phrase";
pub const INCORRECT_CASE: &str = "Cette phrase ne commence pas par une majuscule.";
pub const CATEGORY_CASE: &str = "Majuscules";
pub const DESC_WHITESPACEREPETITION: &str = "Plusieurs espaces vides (mauvais format)";
pub const WHITESPACE_REPETITION: &str = "Faute de frappe possible : une espace est répétée";
pub const MISSING_SPACE_BETWEEN_SENTENCES: &str = "Espace manquante entre les phrases";
pub const ADD_SPACE_BETWEEN_SENTENCES: &str = "Ajoutez une espace entre les phrases.";
/// `{0}` stands for the word limit.
pub const LONG_SENTENCE_RULE_DESC: &str = "Lisibilité\u{a0}: la phrase contient plus de {0} mots";
pub const LONG_SENTENCE_RULE_DESC_EN: &str = "Readability: sentence over {0} words";
pub const LONG_SENTENCE_RULE_MSG2_EN: &str = "This sentence is over {0} words long. Consider splitting it up, as shorter sentences make the text easier to read.";
/// `{0}` stands for the word limit.
pub const LONG_SENTENCE_RULE_MSG2: &str = "Cette phrase contient plus de {0} mots. Divisez-la afin d’obtenir une phrase plus concise, et ainsi améliorer la lisibilité de votre texte.";
/// `{0}` stands for the word limit.
pub const LONG_PARAGRAPH_RULE_DESC: &str = "Lisibilité : le paragraphe contient plus de {0} mots";
/// `{0}` stands for the word limit.
pub const LONG_PARAGRAPH_RULE_MSG: &str =
    "Ce paragraphe contient plus de {0} mots à la position marquée, pensez à le raccourcir.";
pub const CATEGORY_MISC: &str = "Règles de base";
pub const CATEGORY_TYPO: &str = "Faute de frappe possible";
pub const CATEGORY_PUNCTUATION: &str = "Ponctuation";
pub const CATEGORY_TYPOGRAPHY: &str = "Typographie";
pub const CATEGORY_STYLE: &str = "Style";
/// (The key is misspelt in LanguageTool.)
pub const CATEOGRY_REPETITIONS_STYLE: &str = "Répétitions (Style)";

// The English messages (MessagesBundle_en.properties).
pub const DESC_COMMA_WHITESPACE_EN: &str =
    "Use of whitespace before comma and before/after parentheses";
pub const NO_SPACE_AFTER_EN: &str = "Don't put a space after the opening parenthesis.";
pub const NO_SPACE_AROUND_QUOTES_EN: &str = "Don't put a space on both sides of a quote symbol.";
pub const MISSING_SPACE_AFTER_COMMA_EN: &str = "Put a space after the comma.";
pub const NO_SPACE_BEFORE_EN: &str = "Don't put a space before the closing parenthesis.";
pub const SPACE_AFTER_COMMA_EN: &str =
    "Put a space after the comma, but not before the comma.";
pub const NO_SPACE_BEFORE_DOT_EN: &str = "Don't put a space before the full stop.";
pub const DESC_DOUBLE_PUNCT_EN: &str = "Use of two consecutive dots or commas";
pub const DOUBLE_DOTS_SHORT_EN: &str = "Two consecutive dots";
pub const DOUBLE_COMMAS_SHORT_EN: &str = "Two consecutive commas";
pub const TWO_DOTS_EN: &str = "Two consecutive dots";
pub const TWO_COMMAS_EN: &str = "Two consecutive commas";
pub const DESC_UNPAIRED_BRACKETS_EN: &str =
    "Unpaired braces, brackets, quotation marks and similar symbols";
pub const DESC_UNPAIRED_QUOTES_EN: &str = "Unpaired quotation marks";
pub const UNPAIRED_BRACKETS_EN: &str = "Unpaired symbol: '{0}' seems to be missing";
pub const DESC_UPPERCASE_SENTENCE_EN: &str =
    "Checks that a sentence starts with an uppercase letter";
pub const INCORRECT_CASE_EN: &str = "This sentence does not start with an uppercase letter.";
pub const CATEGORY_CASE_EN: &str = "Capitalization";
pub const DESC_WHITESPACEREPETITION_EN: &str = "Whitespace repetition (bad formatting)";
pub const WHITESPACE_REPETITION_EN: &str = "Possible typo: you repeated a whitespace";
pub const MISSING_SPACE_BETWEEN_SENTENCES_EN: &str = "Missing space between sentences";
pub const CATEGORY_TYPO_EN: &str = "Possible Typo";
pub const CATEGORY_PUNCTUATION_EN: &str = "Punctuation";
pub const CATEGORY_TYPOGRAPHY_EN: &str = "Typography";
pub const ADD_SPACE_BETWEEN_SENTENCES_EN: &str = "Add a space between sentences.";
