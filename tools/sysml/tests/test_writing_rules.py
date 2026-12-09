"""TR-18: the writing rules: lines of at most 100 characters, no comment, no history in a text,
names without underscore, definitions in UpperCamelCase, joined values split between words.

Isolated fixtures in a temporary folder; every fault line is written by hand from the fixture
lines below.
"""
import importlib.util
from pathlib import Path
import tempfile
import unittest

TOOL = Path(__file__).resolve().parents[2] / "sysml.py"
spec = importlib.util.spec_from_file_location("writing_rules_tool", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

KEY = "clock/Clock.sysml"
ACCEPTED = """package WstxClockPart {
    doc /* The clock of a station, which a date such as 2000-01-01 may name. */
    comment Offset /* The difference of the station time from the time heard. */
    part def Clock {
        attribute 'raw_offset' : Integer;
        attribute path : String = "server/src/clock/clock.rs; " + "server/src/clock/offset.rs";
        attribute sentence : String = "The clock follows" + " the stations heard.";
    }
    attribute def ClockSetting { attribute offsetMs : Integer; }
    doc /* A line of exactly one hundred characters follows this one, and it is accepted. */
    doc /* """ + "x" * 86 + """ */
}
"""


class WritingRulesTest(unittest.TestCase):
    def faults(self, text: str) -> list[str]:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / KEY
            path.parent.mkdir(parents=True)
            path.write_text(text, encoding="utf-8")
            return tool.fault_lines(tool.writing_faults(tool.Model(Path(directory))))

    def test_accepted(self):
        """TV-151 (TR-18): a doc, a named comment, a date, a quoted name with an underscore, values
        joined between words or at `; ` and a line of 100 characters are accepted."""
        self.assertEqual(max(len(line) for line in ACCEPTED.splitlines()), 100)
        self.assertEqual(self.faults(ACCEPTED), [])

    def test_negatives(self):
        """TV-152 (TR-18): each way to break the writing rules is refused with its one fault line."""
        cases = (
            ("doc /* The clock of", "// note\n    doc /* The clock of", f"comment //: {KEY}:2"),
            ("doc /* The clock of", "/* note */\n    doc /* The clock of", f"comment /*: {KEY}:2"),
            ("which a date", "which formerly a date", f"history in a text: formerly: {KEY}:2"),
            ("which a date", "which no longer a date", f"history in a text: no longer: {KEY}:2"),
            ("which a date", "which " + "#" + "12 a date", "history in a text: " + "#" + f"12: {KEY}:2"),
            ("attribute offsetMs", "attribute offset_ms", f"name with an underscore: offset_ms: {KEY}:9"),
            ("attribute def ClockSetting", "attribute def clockSetting",
             f"definition not in UpperCamelCase: clockSetting: {KEY}:9"),
            ('"The clock follows" + " the', '"The clock fol" + "lows the',
             f"joined value split inside a word: {KEY}:7"),
            ("xxxxxxxx */", "xxxxxxxxx */", f"line of 101 characters: {KEY}:11"),
        )
        for old, new, line in cases:
            with self.subTest(line):
                self.assertIn(old, ACCEPTED)
                self.assertEqual(self.faults(ACCEPTED.replace(old, new, 1)), [line])

    def test_real_model_writing(self):
        """TV-155 (TR-18): the real model `docs/sysml` meets the writing rules."""
        self.assertEqual(tool.fault_lines(tool.writing_faults(tool.Model(tool.MODELS))), [])


if __name__ == "__main__":
    unittest.main()
