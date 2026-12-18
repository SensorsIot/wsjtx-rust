"""TR-10, TR-12: the catalog and `status` on the real model, read in place.

These read the SysmlModel of the checkout they run in, as it stands, with its settings, and assert only what holds for any model the catalog
accepts: no FR number or count of today's model. Nothing is written and the Pilot is not run.
"""
import contextlib
from collections import Counter
import io
import re
import unittest

import checkout

tool = checkout.load("real_catalog_tool")
FORM = tool.model_form(tool.MODELS) if tool.MODELS is not None and tool.MODELS.is_dir() else tool.MARKS_FORM
BUILT, PARTIAL, PLANNED = FORM.built, FORM.partial, FORM.planned
LINE = re.compile(rf"(FR-\d{{3}}) ({BUILT}|{PARTIAL}|{PLANNED}): requires (\d+), (\d+) {BUILT}, (\d+) {PARTIAL}, (\d+) {PLANNED}")
SUMMARY = re.compile(rf"(\d+) FRs: (\d+) {BUILT}, (\d+) {PARTIAL}, (\d+) {PLANNED}")


class RealModelStatusTests(unittest.TestCase):
    def test_status_on_this_tree_prints_each_fr_of_the_catalog_with_its_status(self):
        """TV-111 (TR-12): `status` on this tree prints each FR of the catalog with its declared
        BuildStatus and the states of the requirements it requires, then the counts, in the
        words of the model's form."""
        output, errors = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
            status = tool.main(["status"])
        self.assertEqual((status, errors.getvalue()), (0, ""))
        lines = output.getvalue().splitlines()
        entries = tool.canonical_catalog(tool.MODELS, tool.ROOT)
        frs = sorted(identifier for identifier in entries if identifier.startswith("FR-"))
        parsed = [LINE.fullmatch(line) for line in lines[:-1]]
        self.assertTrue(all(parsed), lines)
        self.assertEqual([match[1] for match in parsed], frs)
        for match in parsed:
            with self.subTest(fr=match[1]):
                entry = entries[match[1]]
                states = Counter(entries[required]["state"] for required in entry["requires"])
                self.assertEqual(match[2], entry["state"])
                self.assertEqual([int(value) for value in match.group(3, 4, 5, 6)],
                                 [len(entry["requires"]), states[BUILT], states[PARTIAL], states[PLANNED]])
        summary = SUMMARY.fullmatch(lines[-1])
        self.assertIsNotNone(summary, lines[-1])
        per_line = Counter(match[2] for match in parsed)
        self.assertEqual([int(value) for value in summary.groups()],
                         [len(parsed), per_line[BUILT], per_line[PARTIAL], per_line[PLANNED]])


class RealModelPackageTests(unittest.TestCase):
    def test_this_tree_is_accepted(self):
        """TV-112 (TR-10): the catalog accepts this tree and finds an FR; in the notes form the
        FRs' file holds the package WstxRequirements and every FR."""
        entries = tool.canonical_catalog(tool.MODELS, tool.ROOT)
        self.assertTrue(any(identity.startswith("FR-") for identity in entries))
        if FORM.marks:
            return
        requirements = tool.MODELS / tool.REQUIREMENTS_FILE
        self.assertEqual(tool.file_package(tool.blanked(requirements.read_text(encoding="utf-8"))), "WstxRequirements")
        self.assertEqual({entry["file"] for identity, entry in entries.items() if identity.startswith("FR-")},
                         {tool.REQUIREMENTS_FILE})


if __name__ == "__main__":
    unittest.main()
