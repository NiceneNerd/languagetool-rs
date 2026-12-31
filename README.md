# languagetool-rs

*LanguageTool's grammar and spelling checker, ported to Rust.*

## ⚠️🛑🚨 VIBE-CODED SLOP WARNING 🚨🛑⚠️

This software is **almost entirely** produced by LLMs. As I have long said, AI
agents are very curious tools: it's like having a highly talented assistant
with ADD and substance abuse issues. So why do I use them? Well, they can
accomplish quite a bit, even if poorly, and my condition of life no longer
permits me quite so much time for involved programming projects as I once had.
In particular, I have an excellent wife, seven children, several chickens
(fewer every week, though), and an honestly-more-than-full-time job as a
humanities teacher at a classical Christian school. I love this life and
render thanks to God for it daily, but it does put limits on how much code I
can crank out.

Thus, clankers to the rescue. They can do an awful lot in the time it would
take for me to research and implement new projects on my own. I can't say the
quality is great (not that the quality of my own work has always been
stellar; just look at [BCML](https://github.com/NiceneNerd/BCML)), but I can
say that I usually know enough about what's going on to make sure it's not a
**complete** mess.

Do be suspicious of this work. Feel free to add human review. You don't have
to trust the clankers. My only assurance is that, if I bothered posting a
README, it probably means the output was good enough to satisfy my own daily
use.

---

LanguageTool is a large Java checker: its rules, dictionaries, tokenizer,
and disambiguation live in Java classes and XML files. Using it from an
editor, a server, or a script means starting a JVM and keeping a Java build
around. This project reads LanguageTool's own resource files in Rust, so the
checker becomes a library, a small command line tool, an HTTP server, and a
Python module that loads once and runs without Java.

## Why?

Is there a need for a Rust port of LanguageTool? Yes, because using the
Java checker from an editor, a server, or a script means starting a JVM and
keeping a Java build around. Here the resource files stay untouched:
LanguageTool's `grammar.xml`, `style.xml`, dictionaries, and word lists are
read as they are, and editing a rule file changes the checker without
rebuilding anything.

Getting the same answers out of those files means reproducing more than
regular expressions. Sentence splitting, word tokenization, the Morfologik
dictionary tagger, the OpenNLP chunker for English, the XML disambiguation
rules, and the order in which the rule filters run all affect what gets
reported and where.

- One `Engine` type loads English or French; the data directory decides
  which pipeline runs.
- English analysis covers SRX sentence splitting, word tokenization, the
  Morfologik tagger, the OpenNLP chunker, XML disambiguation, the grammar
  and style rules, the Java-coded rules and filters that were ported to
  Rust, and the Morfologik speller with LanguageTool's suggestion order and
  suggestion metadata.
- French runs LanguageTool's French rules and dictionaries plus the
  Grammaria fork's own rules and profile in `crates/lt-engine/assets/fr`.
- Both levels are available: the default level, and the rules tagged
  `picky` through `level=picky` or `check_with_level`.
- `Engine` is `Send + Sync`, so one loaded engine serves every thread.
- The same engine sits behind the Rust API (`lt_engine::api`), the
  `lt-engine` command line tool and its line-oriented `serve` mode, the
  `lt-server` HTTP server, and the `languagetool_rs` Python module.

## Prerequisites

- Rust 1.85 or later (edition 2024) to build any of the Rust crates.
- Python 3.9 or later and `maturin` 1.5 or later for the Python module only.
- Language data on disk:
  - French: included in the repository at `crates/lt-engine/assets/fr`.
  - English: LanguageTool 6.9-SNAPSHOT's English resources placed in
    `data/en` (`grammar.xml`, `style.xml`, `english.dict`, `english.info`,
    `disambiguation.xml`, `segment.srx`, and the word lists), with the
    OpenNLP models (`pos.model`, `token.model`, `chunker.model`,
    `tags.tagdict`) in the sibling `data/models`. Git ignores `data/`, so
    those files are not part of the repository.

The engine reads these files directly; there is no conversion or build step
for the data.

## Usage

### Command line

```sh
cargo build --release

# Check stdin (or a file); exit status 1 when problems were found.
printf 'I can here the birds.\n' | \
  target/release/lt-engine check --data data/en -

# Machine-readable output in LanguageTool's JSON shape.
target/release/lt-engine check --json --data data/en article.txt

# French, using the data shipped with the source tree.
target/release/lt-engine check --data crates/lt-engine/assets/fr article.txt
```

- `--data DIR` chooses the resource directory; without it the tool reads
  `GRAMMARIA_DATA`, then `./data` if that holds `grammar.xml` or
  `lt/grammar.xml`, then `./assets/fr`.
- `--json` prints matches as LanguageTool's JSON array (offsets in UTF-8
  bytes, unlike `serve`); `--no-style` leaves out the style rules; `--tagger`
  prints tokens and tags instead of matches.
- `--watch SECS` re-checks a file when it changes; `-` reads stdin.

`lt-engine serve --data DIR` loads the data once and answers framed requests
on stdin and stdout: a request is `<id> <byte length>\n` followed by that
many bytes of UTF-8 text, and each response is one JSON line
(`{"id":…,"matches":[…]}`) with offsets in UTF-16 code units. A `{"ready":true}`
line is written first.

### HTTP server

`lt-server` serves LanguageTool's `/v2` HTTP API from the same engine.

```sh
# Serve English on the loopback interface (the default host is 127.0.0.1).
target/release/lt-server --data data/en --port 8081

curl -s -X POST \
  --data-urlencode 'text=I can here the birds.' \
  -d 'language=en-US' \
  http://127.0.0.1:8081/v2/check

curl -s http://127.0.0.1:8081/v2/languages
```

- `--data DIR` is a language directory or a parent holding one
  subdirectory per language; `--port` defaults to `8081`, `--host` to
  `127.0.0.1`, and `--public` binds all interfaces.
- `--picky` makes the picky level the default; a request can override it
  with `level=default` or `level=picky`.
- `POST /v2/check` accepts `application/x-www-form-urlencoded` or query
  parameters: `text`, `language` (`en`, `en-US`, `fr`), and optional
  `level`. `GET /v2/check` takes the same parameters in the query string.
- `GET /v2/languages` lists the loaded languages. Responses include the
  `Access-Control-Allow-Origin: *` header; errors are plain text starting
  with `Error: ` and an HTTP status.
- The `matches` array follows LanguageTool's `/v2/check` shape: UTF-16
  offsets, `context`, `sentence`, `type`, `rule` with its category and tags,
  suggestions with their `shortDescription`, `type` and `confidence`, and
  `contextForSureMatch`/`ignoreForIncompleteSentence`.

### Python

The extension module lives in `crates/lt-python`; the maturin project is in
`bindings/python`.

```sh
cd bindings/python
maturin develop --release
```

```python
from languagetool_rs import Engine

# The data directory can also come from LANGUAGETOOL_RS_DATA.
engine = Engine("en", data="data/en")
for m in engine.check("I can here the birds."):
    print(m.rule_id, m.offset, m.length, m.message, m.replacements)

# Rules tagged `picky` are off by default; ask for them per call.
for m in engine.check("It weighs 5kg.", picky=True):
    print(m.rule_id, m.replacements)

# Offsets count Unicode code points by default; `utf16` matches the API.
for m in engine.check("é 😀 I can here the birds.", unit="utf16"):
    print(m.rule_id, m.offset, m.length)
```

`Engine(language, data=None, *, style=True, picky=False)` takes a language
code (`en`, `en-US`, `fr`) and a data directory (or reads
`LANGUAGETOOL_RS_DATA`). `check(text, *, style=None, picky=None,
unit="codepoints")` returns `Match` objects with the rule id, span, message,
replacements, and rule metadata; `unit` is `"codepoints"`, `"utf16"` or
`"bytes"`. The check releases the GIL, so other Python threads run while a
text is checked. The wheel does not ship the engine data. More in the
[Python bindings notes](bindings/python/README.md).

### Rust library

```rust
use lt_engine::api::{Engine, OffsetUnit};

fn main() -> std::io::Result<()> {
    // The data directory decides the language (english.dict → English).
    let engine = Engine::load(std::path::Path::new("data/en"))?;
    for m in engine.check("I can here the birds.", true) {
        println!("{} {}: {}", m.offset, m.length, m.message);
    }
    // The `matches` JSON array, with offsets in UTF-16 code units.
    let json =
        engine.check_json("I can here the birds.", true, OffsetUnit::Utf16);
    println!("{json}");
    Ok(())
}
```

`engine.check(text, style)` returns byte offsets into `text`;
`engine.check_with_level(text, style, picky)` adds the picky level.
`Engine` can be shared across threads; `Match` holds the rule id, span,
message, suggestions, category, issue type, tags, URL, and the sentence.

## Parity

The parity suite compares the English pipeline with Java LanguageTool
6.9-SNAPSHOT built from its own source, on 23,570 sentences drawn from
LanguageTool's rule examples.

| check | result |
|---|---|
| raw tokens and tags (all 23,570 texts) | identical |
| disambiguated tokens and chunks (all 23,570 texts) | identical |
| matches: rule, span, message, suggestions (all 23,570 texts) | identical |
| `/v2/check` responses, default level (all 23,570 texts) | identical |
| `/v2/check` responses, picky level (first 2,000 texts) | identical |

The comparison tools are in `lt-golden/`: `diff_matches.py` and
`diff_tokens.py` compare line dumps from the `en-run` binary with the Java
dumper, and `v2_diff.py` compares `/v2/check` responses with those of
`lt-golden/java/LtV2Probe.java`. The corpus and generated dumps live in
`data/golden/` (ignored by git). The Rust unit tests cover the engine and
its filters, and the server has its own tests.

## Building from Source

```sh
# Rust workspace: lt-engine, lt-server, lt-python
cargo build --release --workspace

# Engine and server unit tests
cargo test --release -p lt-engine --lib
cargo test --release -p lt-server
```

Building requires Rust 1.85 or later. A release build uses fat LTO, so the
first compile takes a while; later builds reuse the artifacts. The Python
module needs `maturin develop --release` from `bindings/python` and the
data path described in Prerequisites. The Java comparison probes in
`lt-golden/java` need a Java 17 JDK and a built LanguageTool checkout; they
are only for checking parity, not for building or running the checker.

## Contributing

The source lives at [WillIsback/grammaria-rc](https://github.com/WillIsback/grammaria-rc);
report issues and send pull requests through the
[issue tracker](https://github.com/WillIsback/grammaria-rc/issues). For
changes to rules, filters, or the API, run the parity comparison in
`lt-golden/` against the Java goldens under `data/golden/` so the "identical"
results above stay true.

## Known Issues

- English is `en-US` only; the English loader does not load the `en-GB`
  variant files.
- The HTTP server implements `/v2/check` and `/v2/languages` only; it does
  not provide `/v2/words`, `/v2/configinfo`, `/v2/maxtextlength`, language
  auto-detection with `language=auto`, or per-request rule filters.
- The engine does not include LanguageTool's statistical (n-gram) or remote
  rules.
- French follows the Grammaria fork: LanguageTool's French rules plus the
  fork's own rules and profile.

## License

This software is licensed under the terms of the GNU Lesser General Public
License, version 2.1 or later: see `crates/lt-engine/LICENSE`. Use it,
redistribute it, modify it, and embed it in other software; a modified
engine that is redistributed stays under the same license. Notices for the
projects the data and ported logic come from (LanguageTool, Morfologik, and
the French dictionary data) are in `crates/lt-engine/THIRD_PARTY_LICENSES.md`.

## Special Thanks

- [LanguageTool](https://languagetool.org) (Daniel Naber and contributors):
  its rule files, dictionaries, and word lists are read as they are, and
  its analysis chain and rule logic were ported from Java.
- [Grammaria](https://github.com/WillIsback/grammaria-rc): the fork this
  engine started from, and the source of the French rules and profile in
  `crates/lt-engine/assets/fr`.
- [Morfologik](https://github.com/morfologik/morfologik-stemming) (Dawid
  Weiss and Marcin Miłkowski): the dictionary reader and speller, ported to
  Rust.
- [Grammalecte](https://grammalecte.net) and Dicollecte (Olivier R.): the
  French dictionary data.
- [Apache OpenNLP](https://opennlp.apache.org): the sentence chunking models
  and the model format read by the English chunker.
