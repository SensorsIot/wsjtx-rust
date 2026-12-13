"""TR-25: each `require` and `assume` names a declared requirement and binds its subject and each
`in ref`; neither names or stands in a DesignGoal; no `require` runs in a circle.

Isolated fixtures in a temporary folder; every fault line is written by hand from the fixture
lines of `test_catalog`.
"""
import importlib.util
from pathlib import Path
import unittest

from test_catalog import CLOCK_KEY, MODEL, REQUIREMENTS_KEY, make_tree

spec = importlib.util.spec_from_file_location("links_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

REQUIRE = "require WstxClockPart::'CL-001-01' { in :>> clock = shack.clock; }"


class LinkTests(unittest.TestCase):
    def faults(self, requirements: str, clock: str = MODEL[CLOCK_KEY]) -> list[str]:
        root = make_tree(self, {REQUIREMENTS_KEY: requirements, CLOCK_KEY: clock})
        return tool.fault_lines(tool.link_faults(tool.requirement_links(root / "docs/sysml")))

    def test_links_of_the_form_are_accepted(self):
        """TV-258 (TR-25): a require and an assume that bind the subject of a declared requirement
        are accepted; an assume may close a circle."""
        self.assertEqual(self.faults(MODEL[REQUIREMENTS_KEY]), [])
        back = MODEL[CLOCK_KEY].replace("@BuildStatus { build = ImplementationStatus::target; }",
                                        "@BuildStatus { build = ImplementationStatus::target; }\n"
                                        "        assume WstxRequirements::'FR-001' { in :>> shack = clock.shack; }")
        self.assertEqual(self.faults(MODEL[REQUIREMENTS_KEY], back), [])

    def test_each_fault_of_a_link_is_refused(self):
        """TV-259 (TR-25): a link to an undeclared requirement, a link that leaves the subject or
        an `in ref` unbound, a link to or from a DesignGoal and a circle of `require` are each
        refused with their line."""
        requirements = MODEL[REQUIREMENTS_KEY]
        cases = (
            (requirements.replace("'CL-001-01' {", "'CL-001-09' {"), MODEL[CLOCK_KEY],
             [f"FR-001 require CL-001-09: names no requirement: {REQUIREMENTS_KEY}:6"]),
            (requirements.replace(REQUIRE, "require WstxClockPart::'CL-001-01';"), MODEL[CLOCK_KEY],
             [f"FR-001 require CL-001-01: unbound clock: {REQUIREMENTS_KEY}:6"]),
            (requirements, MODEL[CLOCK_KEY].replace("subject clock : Clock;\n        doc",
                                                    "subject clock : Clock;\n        in ref station : Station;\n        doc"),
             [f"FR-001 require CL-001-01: unbound station: {REQUIREMENTS_KEY}:6"]),
            (requirements, MODEL[CLOCK_KEY].replace("doc /* The clock MUST", "@DesignGoal;\n        doc /* The clock MUST"),
             [f"FR-001 require CL-001-01: a DesignGoal: {REQUIREMENTS_KEY}:6"]),
            (requirements.replace("subject shack : Shack;", "subject shack : Shack;\n        @DesignGoal;"), MODEL[CLOCK_KEY],
             [f"FR-001 require CL-001-01: a DesignGoal: {REQUIREMENTS_KEY}:7",
              f"FR-001 assume CL-001-02: a DesignGoal: {REQUIREMENTS_KEY}:8"]),
            (requirements, MODEL[CLOCK_KEY].replace("@BuildStatus { build = ImplementationStatus::implemented; }",
                                                    "@BuildStatus { build = ImplementationStatus::implemented; }\n"
                                                    "        require WstxRequirements::'FR-001' { in :>> shack = clock.shack; }"),
             [f"require in a circle: CL-001-01 requires FR-001 requires CL-001-01: {CLOCK_KEY}:6"]),
        )
        for requirements_text, clock, lines in cases:
            with self.subTest(lines[0]):
                self.assertEqual(self.faults(requirements_text, clock), lines)

    def test_real_model_links(self):
        """TV-260 (TR-25): the links of the real model `docs/sysml` meet the rule in the model's form."""
        form = tool.model_form(tool.MODELS)
        self.assertEqual(tool.fault_lines(tool.link_faults(tool.requirement_links(tool.MODELS), form)), [])


if __name__ == "__main__":
    unittest.main()
