"""Tests for the `languagetool_rs` module.

Run with the engine data directories available (the repository's `data/en`
and `crates/lt-engine/assets/fr`); `LT_RS_DATA` overrides the repository
root used to find them.
"""

import os
import unittest

from languagetool_rs import Engine, Match

ROOT = os.environ.get(
    "LT_RS_DATA",
    os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")),
)
EN = os.path.join(ROOT, "data", "en")
FR = os.path.join(ROOT, "crates", "lt-engine", "assets", "fr")


class CheckTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.en = Engine("en", data=EN)
        cls.fr = Engine("fr", data=FR)

    def test_english_match(self):
        (m,) = [m for m in self.en.check("I can here the birds.") if m.rule_id == "HERE_HEAR"]
        self.assertIsInstance(m, Match)
        self.assertEqual(m.offset, 6)
        self.assertEqual(m.length, 4)
        self.assertEqual(m.replacements[0], "hear")
        self.assertEqual(m.message, "Did you mean “hear”?")
        self.assertEqual(m.sentence, "I can here the birds.")
        self.assertEqual(m.category_id, "CONFUSED_WORDS")

    def test_offsets_follow_the_requested_unit(self):
        text = "é 😀 I can here the birds."
        offsets = {}
        for unit in ("codepoints", "utf16", "bytes"):
            (m,) = [m for m in self.en.check(text, unit=unit) if m.rule_id == "HERE_HEAR"]
            offsets[unit] = m.offset
        self.assertEqual(offsets["codepoints"], text.index("here"))
        self.assertEqual(offsets["utf16"], len(text[: text.index("here")].encode("utf-16-le")) // 2)
        self.assertEqual(offsets["bytes"], len(text[: text.index("here")].encode("utf-8")))

    def test_picky_and_style_toggles(self):
        self.assertEqual(
            [m.rule_id for m in self.en.check("It weighs 5kg.")], []
        )
        (m,) = self.en.check("It weighs 5kg.", picky=True)
        self.assertEqual(m.rule_id, "UNIT_SPACE")
        self.assertEqual(m.replacements, ["5\xa0kg"])
        self.assertIn("picky", m.tags)
        # `style=False` drops the style-file rules only.
        with_style = self.en.check("This is a very unique opportunity.")
        self.assertTrue(any(m.is_style for m in with_style))
        self.assertEqual(
            [m.rule_id for m in self.en.check("This is a very unique opportunity.", style=False)],
            [],
        )

    def test_french(self):
        (m,) = self.fr.check("Je vais au coiffeur.")
        self.assertEqual(m.rule_id, "ALLER_AU_COIFFEUR")
        self.assertEqual(m.offset, 8)
        self.assertEqual(m.length, 2)

    def test_errors(self):
        with self.assertRaises(ValueError):
            Engine("xx", data=EN)
        with self.assertRaises(ValueError):
            self.en.check("hello", unit="parsecs")
        with self.assertRaises(RuntimeError):
            Engine("fr", data=EN)


if __name__ == "__main__":
    unittest.main()
