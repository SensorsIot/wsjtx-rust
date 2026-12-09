"""TR-14 on the real model: TC-004-001 ('Decoding FT8 and FT4') is proven, for each of its
two modes, by a named Rust test whose body selects that mode and loads an independent
fixture containing that mode's cases.

The tests that prove the case are those whose `Proves:` tag names it. A test that only names
the case, or tests of one mode alone, do not establish the other mode's correctness.
"""
import importlib.util
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("decoder_mode_traces_tool", ROOT / "tools/sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)
CASE = "TC-004-001"
MODES = {"ft4": "Mode::Ft4", "ft8": "Mode::Ft8"}


def proving_tests() -> list[str]:
    """The tests whose `Proves:` tag names the case, as `<path>::<name>`."""
    return tool.case_tests(ROOT).get(CASE, [])


def function_body(path: Path, symbol: str) -> str:
    source = path.read_text(encoding="utf-8")
    match = re.search(r"(?m)^([ \t]*)(?:async\s+)?fn\s+" + re.escape(symbol) + r"\s*\(", source)
    if not match:
        raise AssertionError(f"missing test function {path.name}::{symbol}")
    end = re.search(r"(?m)^" + match[1] + "}", source[match.end():])
    return source[match.start():match.end() + end.end()]


def fixture_modes(path: Path, body: str) -> set[str]:
    modes = set()
    for name in re.findall(r'include_str!\(\s*"([^"]+\.json)"\s*\)', body):
        document = json.loads((path.parent / name).read_text(encoding="utf-8"))
        for key in ("vectors", "cases"):
            for entry in document.get(key, []):
                modes.update(entry.get(field) for field in ("mode", "decode_mode") if entry.get(field))
    return modes


class DecoderModeTraceTests(unittest.TestCase):
    def test_each_mode_of_the_case_has_tests_of_that_mode(self):
        """TV-049 (TR-14): for FT4 and for FT8, a test proving TC-004-001 selects that mode and loads a fixture of it."""
        tests = proving_tests()
        self.assertTrue(tests, f"no test proves {CASE}")
        for mode, selector in MODES.items():
            with self.subTest(mode=mode):
                found = []
                for test in tests:
                    path_text, _separator, symbol = test.partition("::")
                    if not path_text.endswith(".rs"):
                        continue
                    path = ROOT / path_text
                    body = function_body(path, symbol)
                    if selector in body and mode in fixture_modes(path, body):
                        found.append(test)
                self.assertTrue(found, f"{CASE}: no proving test selects {mode} and loads a {mode} fixture")


if __name__ == "__main__":
    unittest.main()
