//! The English checker: analysis and disambiguation, loaded from
//! LanguageTool's resource directory (what `JLanguageTool` does for
//! English). The rule stage (`Checker` with spelling, native rules and
//! filters) is added as it is ported.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::analysis::{Analyzer, SentenceTagger, TokenizerFn};
use super::chunker_en::EnglishChunker;
use super::filters::EnglishFilters;
use super::native;
use super::disambiguator::Disambiguator;
use super::opennlp::{Chunker, GisModel, PosTagger, TokenizerMe};
use super::pipeline::MorfologikDictionary;
use super::pattern::{Lang, WordTagger};
use super::rule::RuleContext;
use super::synth_en::EnglishSynthesizer;
use super::tagger_en::EnglishTagger;
use super::token::Sentence;
use super::tokenize_en::EnglishWordTokenizer;
use super::unifier::UnifierConfiguration;
use crate::morfologik::Dictionary;

impl WordTagger for EnglishTagger {
    fn tag_word(&self, word: &str) -> super::token::Readings {
        EnglishTagger::tag_token(self, word)
    }
}

/// The analysis half of the checker: sentences, tokens, tags, chunker,
/// disambiguation.
pub struct EnglishAnalysis {
    pub analyzer: Arc<Analyzer>,
    pub disambiguator: Arc<Disambiguator>,
    /// The OpenNLP chunker (`EnglishChunker`), run before disambiguation.
    pub chunker: Option<Arc<EnglishChunker>>,
    /// What the disambiguation rules' filters see (the English tagger).
    pub ctx: RuleContext,
    /// The tagger's morfologik dictionary (`english.dict`), the one
    /// `FindSuggestionsFilter` builds its speller on.
    pub tagger_dict: Arc<Dictionary>,
}

impl EnglishAnalysis {
    /// `JLanguageTool.analyzeText`: the sentences of `text`, tagged,
    /// chunked and disambiguated (multiword chunks, then the
    /// disambiguation XML rules). The `pre_disambig` tokens are the state
    /// after chunking, as in Java.
    pub fn analyze(&self, text: &str) -> Vec<Sentence> {
        let ctx = &self.ctx;
        self.analyzer.analyze_with(text, |mut raw| {
            if let Some(chunker) = &self.chunker {
                chunker.add_chunk_tags(&mut raw.tokens);
            }
            let pre = raw.tokens.clone();
            let Sentence { text, tokens, .. } = raw;
            self.disambiguator
                .disambiguate(Sentence::new(text, tokens, pre), ctx)
        })
    }
}

/// The OpenNLP models next to the assets directory: `MODELS/pos.model`,
/// `token.model`, `chunker.model`, `tags.tagdict`.
fn load_chunker(dir: &Path) -> io::Result<Option<EnglishChunker>> {
    let Some(models) = dir.parent().map(|p| p.join("models")) else {
        return Ok(None);
    };
    if !models.join("pos.model").exists() {
        return Ok(None);
    }
    let read_model = |name: &str| -> io::Result<GisModel> {
        let bytes = std::fs::read(models.join(name))?;
        GisModel::read(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{name}: {e}")))
    };
    let pos = Arc::new(read_model("pos.model")?);
    let token = Arc::new(read_model("token.model")?);
    let chunk = Arc::new(read_model("chunker.model")?);
    let tagdict = std::fs::read_to_string(models.join("tags.tagdict"))
        .ok()
        .and_then(|xml| super::opennlp::TagDictionary::parse(&xml).ok());
    // Beam sizes: the manifests carry no `BeamSize`, so the defaults hold
    // (POSTaggerME: 3, ChunkerME: 10).
    let tokenizer = TokenizerMe::new(token, true); // useAlphaNumericOptimization=true
    let pos_tagger = PosTagger::new(pos, 3, tagdict);
    let chunker = Chunker::new(chunk, 10);
    Ok(Some(EnglishChunker::new(tokenizer, pos_tagger, chunker)))
}

/// Load the analysis pipeline from `dir`: `english.dict` + `english.info`
/// (`english-pos-dict` artifact), `segment.srx` for `en`, `multiwords.txt`,
/// `spelling_global.txt` and `disambiguation.xml`. The OpenNLP models are
/// expected in the sibling `models` directory.
pub fn load_english_analysis(dir: &Path) -> io::Result<EnglishAnalysis> {
    let dictionary = Arc::new(Dictionary::load(dir.join("english.dict"), dir.join("english.info"))?);
    let tagger = Arc::new(EnglishTagger::new(
        Arc::new(MorfologikDictionary(dictionary.clone())),
        dir,
    )?);
    let srx = std::fs::read_to_string(dir.join("segment.srx"))?;
    let sentence_tokenizer =
        super::sentences::SrxSentenceTokenizer::new(&srx, "en").map_err(io::Error::other)?;
    let for_tokenizer = tagger.clone();
    let word_tokenizer_impl = EnglishWordTokenizer::new(move |word| for_tokenizer.is_tagged(word));
    let word_tokenizer =
        TokenizerFn::new(Box::new(move |text| word_tokenizer_impl.tokenize(text)));
    let analyzer = Arc::new(Analyzer::from_tagger_and_tokenizer(
        tagger.clone() as Arc<dyn SentenceTagger>,
        sentence_tokenizer,
        word_tokenizer,
    ));
    let mut unifier = UnifierConfiguration::default();
    let mut disambig_unifier = UnifierConfiguration::default();
    let filters = EnglishFilters::new();
    filters.set_english_tagger(tagger.clone() as Arc<dyn WordTagger>);
    let factory = |class: &str| filters.filter(class);
    let disambiguator = Arc::new(Disambiguator::load_with_multiwords_ignore_spelling(
        dir,
        &factory,
        &mut disambig_unifier,
        true,
    )?);
    let ctx = RuleContext {
        lang: Lang {
            synthesizer: None,
            tagger: Some(tagger as Arc<dyn WordTagger>),
            speller: None,
        },
        unifier,
        disambig_unifier,
    };
    let chunker = load_chunker(dir)?.map(Arc::new);
    Ok(EnglishAnalysis {
        analyzer,
        disambiguator,
        chunker,
        ctx,
        tagger_dict: dictionary,
    })
}

// ---------------------------------------------------------------------------
// The rule stage (grammar.xml, style.xml, native rules, spelling)
// ---------------------------------------------------------------------------

use super::checker::{CheckRule, Checker};
use super::xmlrules::GrammarRule;
use super::xmlrules;

/// The English checker: analysis plus rules (`JLanguageTool` for English).
pub struct English {
    pub analyzer: Arc<Analyzer>,
    pub disambiguator: Arc<Disambiguator>,
    pub chunker: Option<Arc<EnglishChunker>>,
    pub checker: Checker,
}

impl English {
    /// Load LanguageTool's rule files (with the ported native rules and
    /// filters; spelling is added as it is ported).
    pub fn load_rule_files(dir: &Path, rule_files: &[PathBuf]) -> io::Result<English> {
        let analysis = load_english_analysis(dir)?;
        let EnglishAnalysis {
            analyzer,
            disambiguator,
            chunker,
            ctx,
            tagger_dict,
        } = analysis;
        let synthesizer = Arc::new(EnglishSynthesizer::load(dir)?);
        let synth_dyn: Arc<dyn super::pattern::Synthesizer> = synthesizer;
        let mut ctx = ctx;
        ctx.lang.synthesizer = Some(synth_dyn.clone());
        let mut rules: Vec<CheckRule> = Vec::new();
        let analyzer_for_speller = analyzer.clone();
        let word_tokenizer: super::filters::WordTokenizer =
            Arc::new(move |text: &str| analyzer_for_speller.word_tokenizer().tokenize(text));
        let tokenize: super::spelling::Tokenize = word_tokenizer.clone();
        let tagger = ctx
            .lang
            .tagger
            .clone()
            .expect("English tagger in the context");
        // The spelling rule must load first: its filters (the multitoken
        // speller) are used by the rule files.
        let spelling_native =
            super::spelling::speller_rule::FrenchSpellerRule::load_english(
                dir,
                tokenize,
                tagger.clone(),
                synth_dyn,
            )
            .ok()
            .map(Arc::new);
        let filters = EnglishFilters::new();
        filters.set_english_tagger(tagger);
        filters.set_english_dict(tagger_dict);
        filters.set_word_tokenizer(word_tokenizer);
        if let Some(rule) = &spelling_native {
            let mt = Arc::new(super::spelling::MultitokenSpellerFilter::new(Arc::new(
                super::spelling::MultitokenSpeller::english(dir, rule.clone()),
            )));
            filters.set_multitoken(mt);
        }
        let spell_checker: Option<std::sync::Arc<dyn super::pattern::SpellChecker>> =
            spelling_native.clone().map(|r| r as _);
        if let Some(speller) = &spell_checker {
            filters.set_speller(speller.clone());
            ctx.lang.speller = Some(speller.clone());
        }
        let spelling_native = spelling_native.map(|r| {
            Box::new(super::spelling::speller_rule::EnglishSpellerNativeRule(r))
                as Box<dyn super::checker::NativeRule>
        });
        let native_rules = native::english_native_rules(dir, spelling_native, spell_checker)?;
        rules.extend(native_rules.into_iter().map(CheckRule::Native));
        let factory = |class: &str| filters.filter(class);
        let mut grammar_rules: Vec<GrammarRule> = Vec::new();
        for path in rule_files {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("rules.xml");
            let style = name.contains("style");
            let xml = std::fs::read_to_string(path)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
            let mut unifier = UnifierConfiguration::default();
            let loaded = xmlrules::load_grammar(
                &xml,
                name,
                style,
                &factory,
                &mut unifier,
            );
            if std::env::var_os("LT_DEBUG_LOAD").is_some() {
                eprintln!("loaded {} rules from {}", loaded.len(), path.display());
            }
            grammar_rules.extend(loaded);
        }
        rules.extend(grammar_rules.into_iter().map(|r| match r {
            GrammarRule::Pattern(p) => CheckRule::Pattern(p),
            GrammarRule::Regex(r) => CheckRule::Regex(r),
        }));
        let checker = Checker::new_english(rules, ctx);
        Ok(English {
            analyzer,
            disambiguator,
            chunker,
            checker,
        })
    }

    /// `JLanguageTool.analyzeText`.
    pub fn analyze(&self, text: &str) -> Vec<Sentence> {
        let ctx = &self.checker.ctx;
        self.analyzer.analyze_with(text, |mut raw| {
            if let Some(chunker) = &self.chunker {
                chunker.add_chunk_tags(&mut raw.tokens);
            }
            let pre = raw.tokens.clone();
            let Sentence { text, tokens, .. } = raw;
            self.disambiguator
                .disambiguate(Sentence::new(text, tokens, pre), ctx)
        })
    }

    /// `JLanguageTool.check` for one text.
    pub fn check(&self, text: &str) -> Vec<super::checker::Found> {
        self.check_with_sentences(text).1
    }

    /// The sentences of the text with the found matches, what the
    /// embedding API builds its [`Match`](crate::api::Match) from.
    pub fn check_with_sentences(&self, text: &str) -> (Vec<Sentence>, Vec<super::checker::Found>) {
        self.check_with_sentences_level(text, false)
    }

    /// The same at the default or the picky level.
    pub fn check_with_sentences_level(
        &self,
        text: &str,
        picky: bool,
    ) -> (Vec<Sentence>, Vec<super::checker::Found>) {
        let ctx = &self.checker.ctx;
        let sentences = self.analyzer.analyze_with(text, |mut raw| {
            if let Some(chunker) = &self.chunker {
                chunker.add_chunk_tags(&mut raw.tokens);
            }
            let pre = raw.tokens.clone();
            let Sentence { text, tokens, .. } = raw;
            self.disambiguator
                .disambiguate(Sentence::new(text, tokens, pre), ctx)
        });
        let found = self.checker.check_level(&sentences, picky);
        (sentences, found)
    }
}

/// LanguageTool alone: its rule files, without this project's rules.
/// `en-US` adds the variant files (`Language.getRuleFileNames`).
pub fn load_english_lt(dir: &Path) -> io::Result<English> {
    let mut files = vec![
        dir.join("grammar.xml"),
        dir.join("style.xml"),
        dir.join("en-US/grammar.xml"),
        dir.join("en-US/style.xml"),
    ];
    files.retain(|p| p.exists());
    English::load_rule_files(dir, &files)
}
