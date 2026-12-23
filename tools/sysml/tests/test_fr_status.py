"""TR-12: `status` prints each FR's declared BuildStatus with the states of the requirements it
requires. Isolated fixtures in a temporary folder; every line is written by hand from the
fixture lines of `test_catalog`."""
import importlib.util
from pathlib import Path
import unittest

from test_catalog import CLOCK_KEY, MODEL, REQUIREMENTS_KEY, make_tree

spec = importlib.util.spec_from_file_location("fr_status_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class StatusTests(unittest.TestCase):
    def lines(self, model):
        root = make_tree(self, model)
        return tool.status_lines(tool.canonical_catalog(root / "docs/sysml", root))

    def test_status_lines_name_each_fr_with_its_counts(self):
        """TV-080 (TR-12): status prints each FR's BuildStatus with the states of what it
        requires, an assumed requirement not counted, then the counts of the FRs."""
        self.assertEqual(self.lines(MODEL), ["FR-001 partial: requires 1, 1 implemented, 0 partial, 0 target",
                                             "1 FRs: 0 implemented, 1 partial, 0 target"])

    def test_each_fr_and_each_state_is_counted(self):
        """TV-078 (TR-12): two FRs of two states, one requiring a target and an implemented
        requirement, are each listed and counted."""
        second = ("    requirement <'FR-002'> 'Offset kept' {\n        subject shack : Shack;\n"
                  "        @BuildStatus { build = ImplementationStatus::target; }\n"
                  "        require WsjtRustClockPart::'CL-001-02' { in :>> clock = shack.clock; }\n"
                  "        require WsjtRustClockPart::'CL-001-01' { in :>> clock = shack.clock; }\n    }\n}\n")
        model = {**MODEL, REQUIREMENTS_KEY: MODEL[REQUIREMENTS_KEY].removesuffix("}\n") + second}
        self.assertEqual(self.lines(model), ["FR-001 partial: requires 1, 1 implemented, 0 partial, 0 target",
                                             "FR-002 target: requires 2, 1 implemented, 0 partial, 1 target",
                                             "2 FRs: 0 implemented, 1 partial, 1 target"])

    def test_fr_without_its_status_is_refused(self):
        """TV-081 (TR-12): an FR that states no BuildStatus is refused."""
        model = {**MODEL, REQUIREMENTS_KEY: MODEL[REQUIREMENTS_KEY].replace(
            "@BuildStatus { build = ImplementationStatus::partial; }", "")}
        with self.assertRaisesRegex(ValueError, "^Missing or invalid declared model state: FR-001$"):
            self.lines(model)

    def test_requiring_an_undeclared_requirement_still_prints(self):
        """TV-079 (TR-12): an FR that requires an undeclared requirement (a TR-25 fault) is listed
        with that requirement in no state."""
        model = {**MODEL, CLOCK_KEY: MODEL[CLOCK_KEY]}
        model[REQUIREMENTS_KEY] = MODEL[REQUIREMENTS_KEY].replace("require WsjtRustClockPart::'CL-001-01'",
                                                                  "require WsjtRustClockPart::'CL-001-09'")
        self.assertEqual(self.lines(model)[0], "FR-001 partial: requires 1, 0 implemented, 0 partial, 0 target")


if __name__ == "__main__":
    unittest.main()
