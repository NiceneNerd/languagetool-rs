//! `en-run raw|tokens TEXTS.txt [--assets DIR]` — the English pipeline's
//! token dumps, in the same line format as `lt-engine-run` (one text per
//! line), for diffing against the Java reference dumps.

use std::io::{BufRead, Write};

use lt_engine::engine::dump::dump_sentences;
use lt_engine::engine::pipeline_en::load_english_analysis;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(mode) = args.next() else {
        eprintln!("usage: en-run (raw|tokens) TEXTS.txt [--assets DIR]");
        std::process::exit(2);
    };
    let mut assets = std::path::PathBuf::from("data/en");
    let mut texts = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--assets" => assets = std::path::PathBuf::from(args.next().expect("--assets DIR")),
            _ => texts = Some(arg),
        }
    }
    let Some(texts) = texts else {
        eprintln!("usage: en-run (raw|tokens) TEXTS.txt [--assets DIR]");
        std::process::exit(2);
    };

    let en = match load_english_analysis(&assets) {
        Ok(en) => en,
        Err(e) => {
            eprintln!("en-run: cannot load the language data from {}: {e}", assets.display());
            std::process::exit(1);
        }
    };

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let file = std::fs::File::open(&texts).unwrap_or_else(|e| {
        eprintln!("en-run: {}: {e}", texts);
        std::process::exit(1);
    });
    for line in std::io::BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        if line.is_empty() {
            continue;
        }
        let sentences = en.analyze(&line);
        let dump = match mode.as_str() {
            "raw" => dump_sentences(&sentences, true),
            "tokens" => dump_sentences(&sentences, false),
            _ => {
                eprintln!("en-run: unknown mode {mode}");
                std::process::exit(2);
            }
        };
        writeln!(out, "{dump}").unwrap();
    }
}
