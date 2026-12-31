//! Python bindings for `lt-engine`: load one checker, check texts.
//!
//! ```python
//! from languagetool_rs import Engine
//!
//! engine = Engine("en", data="data/en")
//! for m in engine.check("I can here the birds."):
//!     print(m.rule_id, m.offset, m.length, m.message, m.replacements)
//! ```

use std::path::PathBuf;
use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use lt_engine::api::{Engine, Language};
use lt_engine::typography::clean_suggestion;

/// What to count offsets in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    /// Unicode code points, Python's string indices (the default).
    Codepoints,
    /// UTF-16 code units, as JavaScript and LanguageTool's API count.
    Utf16,
    /// UTF-8 bytes.
    Bytes,
}

impl Unit {
    fn parse(name: &str) -> PyResult<Unit> {
        match name {
            "codepoints" => Ok(Unit::Codepoints),
            "utf16" => Ok(Unit::Utf16),
            "bytes" => Ok(Unit::Bytes),
            other => Err(PyValueError::new_err(format!(
                "unit must be 'codepoints', 'utf16' or 'bytes', not {other:?}"
            ))),
        }
    }
}

/// Units of `text[..byte]`, rounded down to a character boundary.
fn units_before(text: &str, byte: usize, unit: Unit) -> usize {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    let prefix = &text[..byte];
    match unit {
        Unit::Bytes => byte,
        Unit::Codepoints => prefix.chars().count(),
        Unit::Utf16 => prefix.encode_utf16().count(),
    }
}

/// A problem found in a text.
#[pyclass(frozen, get_all, module = "languagetool_rs")]
pub struct Match {
    /// The rule's id (`EN_A_VS_AN`), without the rule-group number.
    pub rule_id: String,
    /// The rule group's sub-rule number (`"5"`), if any.
    pub sub_id: Option<String>,
    /// `rule_id[sub_id]`, the id LanguageTool reports.
    pub full_rule_id: String,
    /// The rule's name as its author wrote it.
    pub description: String,
    /// The message, with the suggestion markup turned into quotes as
    /// LanguageTool's API does.
    pub message: String,
    pub short_message: String,
    /// Suggested corrections, best first.
    pub replacements: Vec<String>,
    /// Position in the text (in the requested unit).
    pub offset: usize,
    pub length: usize,
    pub category_id: String,
    pub category_name: String,
    /// `misspelling`, `grammar`, `typographical`, `style`, `uncategorized`...
    pub issue_type: String,
    /// The match type the API reports: `Other`, `Hint` or `UnknownWord`.
    pub type_name: String,
    pub is_style: bool,
    pub source_file: String,
    pub url: Option<String>,
    /// The sentence the problem is in.
    pub sentence: String,
    /// Rule tags (`picky`, ...).
    pub tags: Vec<String>,
    /// `Rule.estimateContextForSureMatch` (-1: needs the sentence end).
    pub context_for_sure_match: i32,
    /// The rule is off until the user enables it.
    pub temp_off: bool,
    /// Pedagogical notion, when the notions table has one for the rule.
    pub notion: String,
}

/// A loaded checker for one language.
#[pyclass(name = "Engine", module = "languagetool_rs")]
pub struct Engine_ {
    engine: Arc<Engine>,
    language: Language,
    style: bool,
    picky: bool,
}

#[pymethods]
impl Engine_ {
    /// Load a checker.
    ///
    /// `language` is a short code (`"en"`, `"en-US"`, `"fr"`). `data` is a
    /// language data directory (`data/en`, `crates/lt-engine/assets/fr`) or
    /// a directory holding one subdirectory per language (`data`). Without
    /// `data`, the `LANGUAGETOOL_RS_DATA` environment variable is read and
    /// `<that>/<language>` tried.
    ///
    /// `style` (default true) includes the style rules; `picky` (default
    /// false) also runs the rules tagged `picky`. Both are per-call
    /// overridable in `check`.
    #[new]
    #[pyo3(signature = (language, data=None, *, style=true, picky=false))]
    fn new(
        language: &str,
        data: Option<String>,
        style: bool,
        picky: bool,
    ) -> PyResult<Engine_> {
        let short = language.split('-').next().unwrap_or(language);
        let wanted = match short {
            "en" => Language::English,
            "fr" => Language::French,
            other => {
                return Err(PyValueError::new_err(format!(
                    "unsupported language {other:?} (supported: en, fr)"
                )))
            }
        };
        let base = data
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LANGUAGETOOL_RS_DATA").map(PathBuf::from))
            .ok_or_else(|| {
                PyValueError::new_err(
                    "a data directory is needed: pass data=\"data/en\" or set LANGUAGETOOL_RS_DATA",
                )
            })?;
        let candidates = [base.clone(), base.join(short), base.join("lt")];
        let mut last_error = None;
        for dir in &candidates {
            if !dir.exists() {
                continue;
            }
            match Engine::load(dir) {
                Ok(engine) if engine.language() == wanted => {
                    return Ok(Engine_ {
                        engine: Arc::new(engine),
                        language: wanted,
                        style,
                        picky,
                    })
                }
                Ok(engine) => {
                    last_error = Some(format!(
                        "{} holds {}",
                        dir.display(),
                        engine.language().code()
                    ))
                }
                Err(e) => last_error = Some(format!("{}: {e}", dir.display())),
            }
        }
        Err(PyRuntimeError::new_err(format!(
            "cannot load {short} data ({}): {}",
            base.display(),
            last_error.unwrap_or_else(|| "no language data found".to_string())
        )))
    }

    /// The language's short code (`en`, `fr`).
    #[getter]
    fn language(&self) -> &'static str {
        self.language.code()
    }

    /// Default for `style=` in `check`.
    #[getter]
    fn style(&self) -> bool {
        self.style
    }

    /// Default for `picky=` in `check`.
    #[getter]
    fn picky(&self) -> bool {
        self.picky
    }

    /// Check `text` and return the matches.
    ///
    /// `style` and `picky` default to the engine's settings. `unit` sets the
    /// coordinate system of `offset` and `length`: `"codepoints"` (Python
    /// string indices, the default), `"utf16"` or `"bytes"`.
    ///
    /// The computation releases the GIL, so other Python threads keep
    /// running; each thread should use its own `Engine`.
    #[pyo3(signature = (text, *, style=None, picky=None, unit="codepoints"))]
    fn check(
        &self,
        py: Python<'_>,
        text: &str,
        style: Option<bool>,
        picky: Option<bool>,
        unit: &str,
    ) -> PyResult<Vec<Match>> {
        let unit = Unit::parse(unit)?;
        let style = style.unwrap_or(self.style);
        let picky = picky.unwrap_or(self.picky);
        let engine = &self.engine;
        let found = py.detach(|| engine.check_with_level(text, style, picky));
        let language = self.language;
        Ok(found
            .into_iter()
            .map(|m| {
                let start = units_before(text, m.offset, unit);
                let end = units_before(text, m.offset + m.length, unit);
                Match {
                    rule_id: m.rule_id,
                    sub_id: m.sub_id,
                    full_rule_id: m.full_rule_id,
                    description: m.description,
                    message: clean_suggestion(&m.message, language),
                    short_message: clean_suggestion(&m.short_message, language),
                    replacements: m.suggestions,
                    offset: start,
                    length: end.saturating_sub(start),
                    category_id: m.category_id,
                    category_name: m.category_name,
                    issue_type: m.issue_type,
                    type_name: m.type_name.to_string(),
                    is_style: m.is_style,
                    source_file: m.source_file,
                    url: m.url,
                    sentence: m.sentence,
                    tags: m.tags,
                    context_for_sure_match: m.context_for_sure_match,
                    temp_off: m.temp_off,
                    notion: m.notion,
                }
            })
            .collect())
    }

    /// The sentences of `text`, tokenized, tagged and disambiguated (their
    /// text, trimmed).
    fn sentences(&self, py: Python<'_>, text: &str) -> Vec<String> {
        let engine = &self.engine;
        py.detach(|| {
            engine
                .analyze(text)
                .iter()
                .map(|s| s.text.trim().to_string())
                .collect()
        })
    }
}

#[pymodule]
fn languagetool_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Engine_>()?;
    m.add_class::<Match>()?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
