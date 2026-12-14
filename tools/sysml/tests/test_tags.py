"""TR-14: a `Proves:` tag is `// Proves: TC-ddd-ddd`, each case with or without its kind
(`-P`, `-E`, `-N`), several joined by `, `, on a test, and names declared cases only; the
tags give the tests that prove each case.

Isolated fixtures in a temporary folder; every fault line is written by hand from the fixture
lines below.
"""
import importlib.util
from pathlib import Path
import unittest

from test_catalog import make_tree, write

spec = importlib.util.spec_from_file_location("tags_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

TEST_KEY = "server/tests/clock.rs"
SCRIPT_KEY = "tests/clock.test.cjs"
TESTS = ("// Proves: TC-001-001\n#[test]\nfn follows_a_station() {}\n\n"
         "// Proves: TC-001-001-P, TC-001-002-N\n#[test]\nfn keeps_time() {}\n")
SCRIPT = "test('TC-001-002 offset shown', () => {});\n// Proves: TC-001-001-E\ntest('drift refused', () => {});\n"


class TagTests(unittest.TestCase):
    def setUp(self):
        self.root = make_tree(self)
        write(self.root / TEST_KEY, TESTS)
        write(self.root / SCRIPT_KEY, SCRIPT)
        self.entries = tool.canonical_catalog(self.root / "docs/sysml", self.root)

    def test_tags_of_one_and_two_cases_are_accepted(self):
        """TV-120 (TR-14): a tag of one case and a tag of two cases joined by a comma, with or
        without their kinds, are accepted."""
        self.assertEqual(tool.tag_faults(self.entries, self.root), [])

    def test_each_tag_outside_the_form_is_refused(self):
        """TV-121 (TR-14): a tag naming an FR, a clause, shorthand, an issue number, added text,
        an unknown kind or two kinds, and a tag on no test are refused with its line."""
        tags = {
            "FR": "// Proves: FR-001",
            "clause": "// Proves: CL-001-01",
            "shorthand": "// Proves: TC-001-001/002",
            "issue number": "// Proves: TC-001-001 " + "#" + "123",
            "added text": "// Proves: TC-001-001 known signals",
            "unknown kind": "// Proves: TC-001-001-X",
            "two kinds": "// Proves: TC-001-001-PE",
        }
        for label, tag in tags.items():
            with self.subTest(label):
                write(self.root / TEST_KEY, TESTS.replace("// Proves: TC-001-001\n", tag + "\n", 1))
                self.assertEqual(tool.tag_faults(self.entries, self.root), [f"Invalid Proves tag: {TEST_KEY}:1"])
        write(self.root / TEST_KEY, TESTS.replace("#[test]\nfn follows_a_station", "fn follows_a_station", 1))
        self.assertEqual(tool.tag_faults(self.entries, self.root), [f"Invalid Proves tag: {TEST_KEY}:1"])

    def test_tag_naming_an_undeclared_case_is_refused(self):
        """TV-122 (TR-14): a tag naming a case the model does not declare is refused with its line."""
        write(self.root / TEST_KEY, TESTS.replace("TC-001-002-N", "TC-001-009-N"))
        self.assertEqual(tool.tag_faults(self.entries, self.root),
                         [f"Proves tag names an undeclared case: TC-001-009: {TEST_KEY}:5"])

    def test_tags_give_the_tests_of_each_case(self):
        """TV-255 (TR-14): a Rust test proves the cases of its tag, by its function name; a
        JavaScript test those of its tag and of its title, by its title."""
        self.assertEqual(tool.case_tests(self.root), {
            "TC-001-001": [f"{TEST_KEY}::follows_a_station", f"{TEST_KEY}::keeps_time", f"{SCRIPT_KEY}::drift refused"],
            "TC-001-002": [f"{TEST_KEY}::keeps_time", f"{SCRIPT_KEY}::TC-001-002 offset shown"],
        })

    def test_tv294_tags_below_crates(self):
        """TV-294 (TR-14): below `crates/` a tag of the form gives the tests of its cases, a tag
        outside the form is refused with its line, and so is one naming an undeclared case."""
        key = "crates/clock/tests/offset.rs"
        write(self.root / key, "// Proves: TC-001-002-P\n#[test]\nfn offset_kept() {}\n")
        self.assertEqual(tool.tag_faults(self.entries, self.root), [])
        self.assertIn(f"{key}::offset_kept", tool.case_tests(self.root)["TC-001-002"])
        write(self.root / key, "// Proves: TC-001-002 offset kept\n#[test]\nfn offset_kept() {}\n\n"
                               "// Proves: TC-001-009\n#[test]\nfn none() {}\n")
        self.assertEqual(tool.tag_faults(self.entries, self.root),
                         [f"Invalid Proves tag: {key}:1", f"Proves tag names an undeclared case: TC-001-009: {key}:5"])


if __name__ == "__main__":
    unittest.main()
