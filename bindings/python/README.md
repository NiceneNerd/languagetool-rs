# Python bindings

`languagetool_rs` wraps the Rust engine as a Python extension module (pyo3,
stable ABI). Build it with [maturin](https://maturin.rs):

```sh
cd bindings/python
maturin develop --release
```

```python
from languagetool_rs import Engine

engine = Engine("en", data="data/en")
for m in engine.check("I can here the birds."):
    print(m.rule_id, m.offset, m.length, m.message, m.replacements)
```

`Engine(language, data=None)` takes a language code (`en`, `en-US`, `fr`) and
a data directory (`data/en`, `crates/lt-engine/assets/fr`, or a parent like
`data` holding one directory per language); the data directory can also come
from `LANGUAGETOOL_RS_DATA`.

`check(text, *, style=None, picky=None, unit="codepoints")` returns `Match`
objects. `style` (default true) includes the style rules; `picky` (default
false) also runs the rules tagged `picky`. `unit` sets the coordinate system
of `offset`/`length`: `"codepoints"` (Python string indices), `"utf16"` (as
LanguageTool's API counts) or `"bytes"`. Both defaults are set on the
`Engine` and can be overridden per call.

The data is not bundled: point `data` at the engine's resource files.

Run the tests against a built module:

```sh
PYTHONPATH=... python -m unittest discover tests
```
