"""The suites of harness/project/suites/ that run the model tool on this checkout declare what it reads.

The model tool reads the files the `model` settings of harness/project/config.yaml name (the model
folder and its paths, the oracle, the retired file, the code, the sources, the citations, the
history paths, the string places, the exceptions and the hook list) and the tracked workflows
under .github/workflows/. A suite that runs it on the checkout (`sysml.py check`, `traces`,
`test-hooks`, or the checkout's model tests) has each of those roots in its `paths`, so its
content fingerprint changes with them, and in its `select`, so a change of one runs it. A root is
covered by the registry's rule: a declared prefix the root's every path starts with. No suite is run.
"""
import copy
import os
import unittest

import yaml

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
SUITES = os.path.join(ROOT, "harness", "project", "suites")
CONFIG = os.path.join(ROOT, "harness", "project", "config.yaml")

READS_CHECKOUT = ("sysml.py check", "sysml.py traces", "sysml.py test-hooks", "harness/project/model-tests")
WORKFLOWS = ".github/workflows/"
ONE = ("folder", "oracle", "retired", "ontology", "exceptions", "hooks")
MANY = ("paths", "needs", "sources", "citations", "strings")


def roots(config):
    """The roots the model tool reads, from the project's `model` settings, and the workflows."""
    model = config["model"]
    read = {WORKFLOWS} | {model[k] for k in ONE if k in model}
    read |= {r for k in MANY for r in model.get(k, [])}
    read |= set(model.get("code", {}).values()) | set(model.get("history", {}).get("paths", []))
    return sorted(read)


def covered(root, prefixes):
    """True when a declared prefix matches every path the tool reads under the root, by the
    registry's rule (`startswith`): the root itself, and below it when it is a folder. A root
    that is a file on disk, or is missing and has an extension, is matched only by a prefix of its
    own name; any other is a folder."""
    folder = root.rstrip("/") + "/"
    on_disk, name = os.path.join(ROOT, root), root.rstrip("/").rsplit("/", 1)[-1]
    file = os.path.isfile(on_disk) or not os.path.isdir(on_disk) and not root.endswith("/") and "." in name.lstrip(".")
    return any(root.startswith(p) or not file and folder.startswith(p) for p in prefixes)


def findings(rows, roots_read):
    """One line per root a suite of the model tool leaves out of its `paths` or its `select`."""
    out = []
    for row in rows:
        run = row.get("run", "")
        if not any(mark in run for mark in READS_CHECKOUT):
            continue
        for key in ("paths", "select"):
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
        for root in ("README.md", "fixtures", ".github/workflows/", "docs/WSTX Rust FSD.md", "docs/sysml",
                     "tools/sysml/architecture-oracle.json", "server/src", "harness/project/product-knows-no-test.txt"):
            self.assertIn(root, self.roots)

    def test_a_root_of_every_setting_the_tool_reads_is_judged(self):
        config = {"model": {"folder": "f", "oracle": "o", "retired": "r", "ontology": "n", "exceptions": "e",
                            "hooks": "h", "paths": ["p/"], "needs": ["d/"], "sources": ["s"], "citations": ["c"],
                            "strings": ["t"], "code": {"rust": "x/src"}, "history": {"paths": ["y"]}}}
        self.assertEqual(roots(config), sorted(["f", "o", "r", "n", "e", "h", "p/", "d/", "s", "c", "t", "x/src", "y",
                                                WORKFLOWS]))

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

    def test_a_root_left_out_of_the_selection_is_found(self):
        for name in ("source-model-traces", "sysml-checkout-tests", "sysml-documentation", "product-knows-no-test"):
            for root in ("README.md", ".github/workflows/", "docs/WSTX Rust FSD.md"):
                row = self.row(name)
                row["select"] = [p for p in row["select"] if p != root]
                self.assertEqual(findings([row], self.roots), [f"{name}: select leaves out {root}"], (name, root))

    def test_a_longer_name_does_not_cover_a_root(self):
        self.assertFalse(covered("tests", ["tests-old/"]))
        self.assertFalse(covered("README.md", ["README.md.bak"]))
        self.assertFalse(covered("README.md", ["README.md/"]))
        self.assertFalse(covered("Cargo.toml", ["Cargo.toml/"]))
        self.assertFalse(covered("docs/sysml", ["docs/sysml/x"]))
        self.assertTrue(covered("docs/sysml", ["docs/"]))
        self.assertTrue(covered("server", ["server/"]))
        self.assertTrue(covered(".harness", [".harness/"]))
        self.assertFalse(covered("missing.toml", ["missing.toml/"]))
        self.assertTrue(covered("tests", ["tests/"]))
        self.assertTrue(covered("harness/project", ["harness/project/"]))
        self.assertTrue(covered("harness/project/x", ["harness/project/"]))

    def test_a_suite_that_does_not_run_the_tool_is_not_judged(self):
        self.assertEqual(findings([{"suite": "x", "run": "cargo test", "paths": []}], self.roots), [])


if __name__ == "__main__":
    unittest.main()
