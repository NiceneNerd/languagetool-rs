//! `en-run raw|tokens|matches TEXTS.txt [--assets DIR]` — the English
//! pipeline's dumps, in the same line format as `lt-engine-run` (one text per
//! line), for diffing against the Java reference dumps.

use std::io::{BufRead, Write};

use lt_engine::engine::dump::dump_sentences;
use lt_engine::engine::pipeline_en::load_english_lt;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(mode) = args.next() else {
        eprintln!("usage: en-run (raw|tokens|matches) TEXTS.txt [--assets DIR]");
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
        eprintln!("usage: en-run (raw|tokens|matches) TEXTS.txt [--assets DIR]");
        std::process::exit(2);
    };

    let en = match load_english_lt(&assets) {
        Ok(en) => en,
        Err(e) => {
            eprintln!("en-run: cannot load the language data from {}: {e}", assets.display());
            std::process::exit(1);
        }
    };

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
        match mode.as_str() {
            "raw" | "tokens" => {
                let sentences = en.analyze(&line);
                let dump = if mode == "raw" {
                    dump_sentences(&sentences, true)
                } else {
                    dump_sentences(&sentences, false)
                };
                writeln!(out, "{dump}").unwrap();
            }
            "matches" => {
                let found = en.check(&line);
                let mut parts: Vec<String> = Vec::new();
                for f in found {
                    let info = en.checker.info(f.rule);
                    parts.push(format!(
                        "{{\"rule\":\"{}\",\"from\":{},\"to\":{},\"message\":\"{}\",\"replacements\":[{}]}}",
                        lt_engine::api::json_escape(&info.full_id()),
                        f.from_byte,
                        f.to_byte,
                        lt_engine::api::json_escape(&f.message),
                        f.suggestions
                            .iter()
                            .map(|s| format!("\"{}\"", lt_engine::api::json_escape(s)))
                            .collect::<Vec<_>>()
                            .join(","),
                    ));
                }
                writeln!(out, "[{}]", parts.join(",")).unwrap();
            }
            _ => {
                eprintln!("en-run: unknown mode {mode}");
                std::process::exit(2);
            }
        }
    }
}
