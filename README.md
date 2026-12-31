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

LanguageTool is a big Java checker. Its rules live in Java classes and XML
files, and so do its dictionaries, tokenizer, and disambiguation. If you want
to use it from an editor or a script, then you have to start a JVM and keep a
Java build around, which is a lot of machinery to keep around for a spelling
check. We read LanguageTool's own resource files in Rust instead, so the
checker becomes a library, a small command line tool, an HTTP server, and a
Python module that loads once and runs without Java.

## Why?

Is there a need for another checker like this? Yes, because the Java version
is awkward to embed. Here the resource files stay untouched. Our engine
reads `grammar.xml`, `style.xml`, dictionaries, and word lists as they are,
and when you edit a rule file the checker changes without any rebuild. This
is not a new set of rules with a familiar name on it. It is a port of
LanguageTool's rules and algorithms to Rust, and the goal is to match Java
output down to the rule id, span, message, and suggestion.

Getting the same answers out of those files means reproducing more than
regular expressions. Sentence splitting, word tokenization, the Morfologik
dictionary tagger, the OpenNLP chunker for English, the XML disambiguation
rules, and the order in which the rule filters run all affect what gets
reported and where. We ported that whole chain, and we compare our output
with Java on a corpus of 23,570 examples to make sure the answers match. It
was a lot of work, but it is also the only honest way to call this a port
instead of a lookalike.

There is one `Engine` type for English and French, and the data directory
decides which pipeline runs. For English we handle SRX sentence splitting,
word tokenization, the Morfologik tagger, the OpenNLP chunker, XML
disambiguation, grammar and style rules, the Java rules and filters we
ported, and the Morfologik speller with LanguageTool's suggestion order and
metadata. French runs LanguageTool's French rules and dictionaries plus the
Grammaria fork's own rules and profile in `crates/lt-engine/assets/fr`. Both
levels work, so you can ask for the default level or for the rules tagged
"picky" through `level=picky` or `check_with_level`. This engine is `Send +
Sync`, which means one loaded copy can serve every thread. This same code
sits behind the Rust API in `lt_engine::api`, the `lt-engine` command line
tool with its line-oriented `serve` mode, the `lt-server` HTTP server, and
the `languagetool_rs` Python module.

**Prerequisites.** Building the Rust crates needs Rust 1.85 or later with
edition 2024. The Python module also needs Python 3.9 or later plus
`maturin` 1.5 or later. French data is already in the
repository at `crates/lt-engine/assets/fr`. English needs LanguageTool
6.9-SNAPSHOT's English resources in `data/en`, which means `grammar.xml`,
`style.xml`, `english.dict`, `english.info`, `disambiguation.xml`,
`segment.srx`, and the word lists. Put the OpenNLP models in the
sibling `data/models` directory as well, so `pos.model`, `token.model`,
`chunker.model`, and `tags.tagdict` belong there. Git ignores `data/`, so
those files are not part of the repository. Our engine reads all of these
files directly, and there is no conversion step or build step for the data.

## Usage

**Command line.** Build the workspace, and then point `lt-engine` at a file
or at standard input. It exits with status 1 when it finds problems, which
is handy in a hook, and you can ask for LanguageTool's JSON array when you
want to process the matches yourself.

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

Use `--data DIR` to choose the resource directory. Without it the tool
looks at `GRAMMARIA_DATA` first, then at `./data` if that holds a
`grammar.xml` or an `lt/grammar.xml`, and then at `./assets/fr`. The `--json`
option prints matches as LanguageTool's JSON array with offsets in UTF-8
bytes, while `serve` uses UTF-16 code units, and `--no-style` leaves out the
style rules. There is also `--tagger` to print tokens and tags instead of
matches, `--watch SECS` to re-check a file when it changes, and `-` to read
from standard input.

`lt-engine serve --data DIR` loads the data once and then answers framed
requests on standard input and output. A request is a line like
`<id> <byte length>` followed by that many bytes of UTF-8 text, and each
response is one JSON line such as `{"id":…,"matches":[…]}` with offsets in
UTF-16 code units. It writes a `{"ready":true}` line first, so a caller
knows when to start sending text.

**HTTP server.** `lt-server` serves LanguageTool's `/v2` HTTP API from the
same engine, and it loads every language directory under `--data` into a
worker pool so requests can run together. By default the host is `127.0.0.1`
and the port is `8081`, while `--public` binds all interfaces and `--picky`
makes the picky level the default. A request may still override that with
`level=default` or `level=picky`.

```sh
# Serve English on the loopback interface (the default host is 127.0.0.1).
target/release/lt-server --data data --port 8081

curl -s -X POST \
  --data-urlencode 'text=I can here the birds.' \
  -d 'language=en-US' \
  http://127.0.0.1:8081/v2/check

curl -s http://127.0.0.1:8081/v2/languages
```

`POST /v2/check` accepts `application/x-www-form-urlencoded` or query
parameters. It reads `text`, `language` such as `en`, `en-US`, or `fr`, and
an optional `level`. `GET /v2/check` takes the same parameters in the query
string, and `GET /v2/languages` lists the loaded languages. Responses include
the `Access-Control-Allow-Origin: *` header, and errors are plain text that
starts with `Error: ` plus an HTTP status.
Each entry in `matches` follows LanguageTool's `/v2/check` shape with
UTF-16 offsets, `context`, `sentence`, `type`, `rule` with its category and
tags, suggestions with their `shortDescription`, `type`, and `confidence`,
and the `contextForSureMatch` and `ignoreForIncompleteSentence` fields.

**Python.** Our extension module lives in `crates/lt-python`, and the
maturin project lives in `bindings/python`. Run `maturin develop --release`
from `bindings/python` to install it, and then build an engine with a
language code and a data directory. `Engine(language, data=None, *,
style=True, picky=False)` accepts `en`, `en-US`, or `fr` along with a data
directory, and without one it reads `LANGUAGETOOL_RS_DATA`.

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

Calling `check(text, *, style=None, picky=None, unit="codepoints")` returns
`Match` objects with the rule id, span, message, replacements, and rule
metadata. `unit` accepts `"codepoints"`, `"utf16"`, or `"bytes"`. It
releases the GIL, so other Python threads keep running while a text is
checked, and `engine.sentences(text)` gives you sentence spans. Our wheel
doesn't ship the engine data, and you can read more in the
[Python bindings notes](bindings/python/README.md).

**Rust library.** Calling the engine from Rust starts by loading it once,
and then you can check text from any thread. Here the data directory
decides the language, because an `english.dict` file makes it load English,
and `Engine::load` returns an `Engine` that you can share. `check(text,
style)` gives you byte offsets into `text`, while
`check_with_level(text, style, picky)` adds the picky level, and
`check_json` returns the `matches` JSON array with offsets in the unit you
choose.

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

Each `Match` holds the rule id, span, message, suggestions, category, issue
type, tags, URL, and sentence. Since `Engine` is safe to put behind an `Arc`
and share between threads, a single load of the data serves a whole server
or a batch of files.

**Parity.** We compare the English pipeline with Java LanguageTool
6.9-SNAPSHOT built from its own source, and the corpus is 23,570 sentences
drawn from LanguageTool's rule examples. On all of those texts our raw
tokens and tags are identical, our disambiguated tokens and chunks are
identical, and our matches are identical in rule, span, message, and
suggestions. Our `/v2/check` responses are identical on every one of the
23,570 texts at the default level, and the first 2,000 texts are identical
at the picky level as well.

Our comparison tools live in `lt-golden/`. `diff_matches.py` and
`diff_tokens.py` compare line dumps from the `en-run` binary with the Java
dumper, and `v2_diff.py` compares `/v2/check` responses with those from
`lt-golden/java/LtV2Probe.java`. Corpus and generated dumps live in
`data/golden/`, which git ignores. Unit tests in Rust cover the engine and
its filters, and the server has its own tests too.

**Building from source.** Our workspace contains `lt-engine`, `lt-server`,
and `lt-python`, and a release build uses fat LTO, so the first compile may
take a while. Later builds reuse the artifacts, and you can run the
engine and server tests without building the Python module.

```sh
# Rust workspace: lt-engine, lt-server, lt-python
cargo build --release --workspace

# Engine and server unit tests
cargo test --release -p lt-engine --lib
cargo test --release -p lt-server
```

Building requires Rust 1.85 or later. Our Python module needs `maturin
develop --release` from `bindings/python` and the data path from
Prerequisites. Java comparison probes in `lt-golden/java` need a Java 17
JDK and a built LanguageTool checkout, and they are only for checking
parity, not for building or running the checker.

**Contributing.** Our source lives at
[WillIsback/grammaria-rc](https://github.com/WillIsback/grammaria-rc), and
you can report issues and send pull requests through the
[issue tracker](https://github.com/WillIsback/grammaria-rc/issues). If you
change rules, filters, or the API, then run the parity comparison in
`lt-golden/` against the Java goldens under `data/golden/` so that the
results above stay true.

**Known issues.** English is `en-US` only, and the loader doesn't load the
`en-GB` variant files. Our HTTP server implements `/v2/check` and
`/v2/languages` only, so it doesn't provide `/v2/words`, `/v2/configinfo`,
`/v2/maxtextlength`, language auto-detection with `language=auto`, or
per-request rule filters. Our engine doesn't include LanguageTool's
statistical n-gram or remote rules either, and French follows the Grammaria
fork with LanguageTool's French rules plus the fork's own rules and
profile.

**License.** This software is licensed under the terms of the GNU Lesser
General Public License, version 2.1 or later, so see `crates/lt-engine/LICENSE`.
Use it, redistribute it, modify it, and embed it in other software, while
a modified engine that you redistribute stays under the same license.
Notices for the projects the data and ported logic come from, which are
LanguageTool, Morfologik, and the French dictionary data, are in
`crates/lt-engine/THIRD_PARTY_LICENSES.md`.

**Special thanks.** [LanguageTool](https://languagetool.org) by Daniel
Naber and contributors gave us the rule files, dictionaries, and word lists
that we read as they are, and its analysis chain and rule logic are what we
ported from Java. [Grammaria](https://github.com/WillIsback/grammaria-rc) is
the fork this engine started from, and it is where the French rules and
profile in `crates/lt-engine/assets/fr` come from.
[Morfologik](https://github.com/morfologik/morfologik-stemming) by Dawid
Weiss and Marcin Miłkowski is the dictionary reader and speller we ported to
Rust. [Grammalecte](https://grammalecte.net) and Dicollecte by Olivier R.
gave us the French dictionary data, and
[Apache OpenNLP](https://opennlp.apache.org) gave us the sentence chunking
models and the model format that the English chunker reads.
