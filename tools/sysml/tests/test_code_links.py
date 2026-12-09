"""TR-13: the code link stands on a part definition or a requirement; a requirement inherits its
subject's part link, and its own wins; a delivered clause has one. Isolated fixtures in a
temporary folder; every link and fault line is written by hand from the fixture lines of
`test_catalog`."""
import importlib.util
from pathlib import Path
import unittest

from test_catalog import CLOCK_KEY, MODEL, make_tree

spec = importlib.util.spec_from_file_location("code_links_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class CodeLinkTests(unittest.TestCase):
    def links(self, clock: str):
        root = make_tree(self, {**MODEL, CLOCK_KEY: clock})
        models = root / "docs/sysml"
        origins = {}
        links, faults = tool.code_links(tool.Model(models), tool.canonical_catalog(models, root), origins)
        return links, tool.fault_lines(faults), origins

    def test_clause_inherits_its_part_link(self):
        """TV-041 (TR-13): a clause without its own code link inherits its part definition's; an
        FR whose subject has no part link needs none."""
        links, faults, origins = self.links(MODEL[CLOCK_KEY])
        self.assertEqual(faults, [])
        self.assertEqual(links["CL-001-01"], ["server/src/clock/clock.rs"])
        self.assertEqual(origins, {"CL-001-01": "Clock"})
        self.assertNotIn("FR-001", links)

    def test_own_link_wins(self):
        """TV-042 (TR-13): a requirement's own code link wins over its part's."""
        links, _faults, _origins = self.links(MODEL[CLOCK_KEY])
        self.assertEqual(links["CL-001-02"], ["server/src/clock/offset.rs"])

    def test_each_fault_of_a_code_link_is_refused(self):
        """TV-043 (TR-13): a link on an action definition, two inherited candidates and a
        delivered clause without link are refused with their lines."""
        link = '@ImplementedIn { module = "server/src/clock/clock.rs"; }'
        action = MODEL[CLOCK_KEY].replace("}\n}\n", "}\n    action def Follow { " + link + " }\n}\n")
        self.assertEqual(self.links(action)[1], [f"code link on action def Follow: {CLOCK_KEY}:27"])
        two = MODEL[CLOCK_KEY].replace("part def Clock {",
                                       "part def BaseClock { " + link + " }\n    part def Clock :> BaseClock {")
        self.assertEqual(self.links(two)[1], [f"CL-001-01 inherits two code links: Clock, BaseClock: {CLOCK_KEY}:7"])
        none = MODEL[CLOCK_KEY].replace("        " + link + "\n", "")
        self.assertEqual(self.links(none)[1], [f"CL-001-01 is delivered and has no code link: {CLOCK_KEY}:5"])


if __name__ == "__main__":
    unittest.main()
