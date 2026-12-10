"""TR-11: every requirement and case names its subject and has a title; a case verifies in its
objective; an implemented requirement has a case. Isolated fixtures in a temporary folder;
every fault line is written by hand from the fixture lines of `test_catalog`."""
import importlib.util
from pathlib import Path
import unittest

from test_catalog import CLOCK_KEY, MODEL, make_tree

spec = importlib.util.spec_from_file_location("clauses_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class ClauseTests(unittest.TestCase):
    def faults(self, clock: str) -> list[str]:
        root = make_tree(self, {**MODEL, CLOCK_KEY: clock})
        models = root / "docs/sysml"
        entries = tool.canonical_catalog(models, root)
        return tool.fault_lines(tool.clause_faults(tool.Model(models), entries))

    def test_requirements_and_cases_of_the_form_are_accepted(self):
        """TV-038 (TR-11): requirements and cases with subject and title, cases verifying in
        their objective, and a target requirement without case are accepted."""
        self.assertEqual(self.faults(MODEL[CLOCK_KEY]), [])

    def test_each_fault_of_a_requirement_or_case_is_refused(self):
        """TV-040 (TR-11): a requirement or case without subject, a requirement without title, a
        case verifying outside its objective and an implemented requirement without case are
        each refused with their line."""
        clock = MODEL[CLOCK_KEY]
        cases = (
            ("requirement <'CL-001-02'> 'Offset shown' {\n        subject clock : Clock;\n",
             "requirement <'CL-001-02'> 'Offset shown' {\n", f"CL-001-02 names no subject: {CLOCK_KEY}:11"),
            ("'A station\\'s offset followed' {\n        subject clock : Clock;\n",
             "'A station\\'s offset followed' {\n", f"TC-001-001 names no subject: {CLOCK_KEY}:16"),
            ("requirement <'CL-001-02'> 'Offset shown' {", "requirement <'CL-001-02'> {",
             f"CL-001-02 has no title: {CLOCK_KEY}:11"),
            ("objective { verify 'CL-001-01'; }\n        @CaseLevel { level = 2; }",
             "verify 'CL-001-01';\n        @CaseLevel { level = 2; }",
             f"TC-001-001 verifies nothing in its objective: {CLOCK_KEY}:16"),
        )
        for old, new, line in cases:
            with self.subTest(line):
                self.assertIn(old, clock)
                self.assertEqual(self.faults(clock.replace(old, new, 1)), [line])
        unverified = clock.replace("verify 'CL-001-01'; }\n        @CaseLevel { level = 2; }",
                                   "verify 'CL-001-02'; }\n        @CaseLevel { level = 2; }")
        unverified = unverified.replace("verify 'CL-001-01'; verify", "verify")
        self.assertEqual(self.faults(unverified), [f"CL-001-01 is implemented and has no case: {CLOCK_KEY}:6"])


if __name__ == "__main__":
    unittest.main()
