"""The suites of harness/project/suites/ that run the model tool on this checkout declare what it reads.

The model tool reads every tracked file under `model: citations` and `model: history: paths` of
harness/project/config.yaml. A suite that runs it on the checkout (`sysml.py check`, `traces`,
`test-hooks`, or the checkout's model tests) has each of those roots in its `paths`, so its
content fingerprint changes with them; the two checks of the product's own files (`traces`,
`test-hooks`) have them in `select` too, so a change of a product file runs them. No suite is run.
"""
import copy
import os
import unittest

import yaml

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
SUITES = os.path.join(ROOT, "harness", "project", "suites")
CONFIG = os.path.join(ROOT, "harness", "project", "config.yaml")

READS_CHECKOUT = ("sysml.py check", "sysml.py traces", "sysml.py test-hooks", "harness/project/model-tests")
CHECKS_PRODUCT = ("sysml.py traces", "sysml.py test-hooks")


def roots(config):
    """The roots the model tool reads, from the project's `model` settings."""
    model = config["model"]
    return sorted(set(model.get("citations", [])) | set(model.get("history", {}).get("paths", [])))


def covered(root, prefixes):
    """True when a declared prefix covers the root: the root itself, as a file or as a folder."""
    folder = root.rstrip("/") + "/"
    return any(p in (root, folder) or folder.startswith(p if p.endswith("/") else p + "/") for p in prefixes)


def findings(rows, roots_read):
    """One line per root a suite of the model tool leaves out of its `paths` or its `select`."""
    out = []
    for row in rows:
        run = row.get("run", "")
        if not any(mark in run for mark in READS_CHECKOUT):
            continue
        keys = ["paths"] + (["select"] if any(mark in run for mark in CHECKS_PRODUCT) else [])
        for key in keys:
            for root in roots_read:
                if not covered(root, row.get(key, [])):
                    out.append(f"{row['suite']}: {key} leaves out {root}")
    return out


def load_rows():
    rows = []
    for name in sorted(os.listdir(SUITES)):
        if name.endswith(".yaml"):
            with open(os.path.join(SUITES, name), encoding="utf-8") as f:
                rows.extend(yaml.safe_load(f) or [])
    return rows


class SuiteInputs(unittest.TestCase):
    def setUp(self):
        with open(CONFIG, encoding="utf-8") as f:
            self.roots = roots(yaml.safe_load(f))
        self.rows = load_rows()

    def row(self, name):
        return copy.deepcopy(next(r for r in self.rows if r["suite"] == name))

    def test_the_roots_are_read_from_the_settings(self):
        self.assertIn("README.md", self.roots)
        self.assertTrue(any(r.rstrip("/") == "fixtures" for r in self.roots))

    def test_every_suite_of_the_model_tool_declares_every_root(self):
        self.assertEqual(findings(self.rows, self.roots), [])

    def test_the_four_suites_are_the_ones_judged(self):
        judged = {r["suite"] for r in self.rows if any(m in r.get("run", "") for m in READS_CHECKOUT)}
        self.assertEqual(judged, {"source-model-traces", "sysml-checkout-tests", "sysml-documentation",
                                  "product-knows-no-test"})

    def test_a_root_left_out_of_the_paths_is_found(self):
        for name in ("source-model-traces", "sysml-checkout-tests", "sysml-documentation", "product-knows-no-test"):
            row = self.row(name)
            row["paths"] = [p for p in row["paths"] if p != "fixtures/"]
            self.assertEqual(findings([row], self.roots), [f"{name}: paths leaves out fixtures"], name)

    def test_a_root_left_out_of_the_selection_of_a_product_check_is_found(self):
        for name in ("source-model-traces", "product-knows-no-test"):
            row = self.row(name)
            row["select"] = [p for p in row["select"] if p != "README.md"]
            self.assertEqual(findings([row], self.roots), [f"{name}: select leaves out README.md"], name)

    def test_the_selection_of_a_tool_suite_is_not_judged(self):
        row = self.row("sysml-checkout-tests")
        self.assertNotIn("crates/", row["select"])
        self.assertEqual(findings([row], self.roots), [])

    def test_a_longer_name_does_not_cover_a_root(self):
        self.assertFalse(covered("tests", ["tests-old/"]))
        self.assertFalse(covered("README.md", ["README.md.bak"]))
        self.assertTrue(covered("tests", ["tests/"]))
        self.assertTrue(covered("harness/project", ["harness/project/"]))
        self.assertTrue(covered("harness/project/x", ["harness/project/"]))

    def test_a_suite_that_does_not_run_the_tool_is_not_judged(self):
        self.assertEqual(findings([{"suite": "x", "run": "cargo test", "paths": []}], self.roots), [])


if __name__ == "__main__":
    unittest.main()
