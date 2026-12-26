"""The suites of project-settings/suites/ that run the model tool on this checkout declare what it reads,
and the slow TestSuites start only for a change that can alter their TestResult.

The model tool reads the files the `model` settings of project-settings/config.yaml name (the model
folder and its paths, the oracle, the retired file, the code, the sources, the citations, the
history paths, the string places, the exceptions and the hook list) and the tracked workflows
under .github/workflows/. A suite that runs it on the checkout (`sysml.py check`, `traces`,
`test-hooks`, or the checkout's model tests) has each of those roots in its `paths`, so its
content fingerprint changes with them. The quick ones have them in their `select` too, so a change
of one runs them; the slow ones (NARROW) select only what can alter what they alone judge: the
model, its settings and their own tests. A root is covered by the registry's rule: a declared prefix
the root's every path starts with. Which suites a change selects is asked of the harness's own
`registry.selection`. No suite is run.
"""
import copy
import os
import sys
import unittest

import yaml

sys.path.insert(0, os.environ["HARNESS_PATH"] + "/core/tools")
import registry  # noqa: E402

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SUITES = os.path.join(ROOT, "project-settings", "suites")
CONFIG = os.path.join(ROOT, "project-settings", "config.yaml")

READS_CHECKOUT = ("sysml.py check", "sysml.py traces", "sysml.py test-hooks", "project-settings/model-tests")
WORKFLOWS = ".github/workflows/"
ONE = ("folder", "oracle", "retired", "ontology", "exceptions", "hooks")
MANY = ("paths", "needs", "sources", "citations", "strings")

# The `select` of the two slow suites of the model tool: what both hold, and each its own tests.
MODEL = ["docs/sysml/", "tools/sysml/architecture-oracle.json", "docs/WSTX Rust FSD.md", "project-settings/config.yaml",
         "project-settings/product-knows-no-test.txt", "project-settings/model-tests/checkout.py"]
NARROW = {"sysml-checkout-tests": [*MODEL, "project-settings/model-tests/test_tool_on_checkout.py"],
          "sysml-documentation": [*MODEL, "project-settings/model-tests/test_real_model_"]}
# Reads fixed old revisions only, so no change of the product starts it.
HISTORY = "sysml-history-tests"
WIDE = ("source-model-traces", "product-knows-no-test")

# {slow suite: (changes that start it, changes that do not)}.
STARTED_BY = {
    "sysml-checkout-tests": (
        ("docs/sysml/shack/Shack.sysml", "tools/sysml/architecture-oracle.json", "docs/WSTX Rust FSD.md",
         "project-settings/config.yaml", "project-settings/product-knows-no-test.txt",
         "project-settings/model-tests/checkout.py", "project-settings/model-tests/test_tool_on_checkout.py"),
        ("crates/qso/src/part.rs", "fixtures/transmit/ft8code-vectors.json", "README.md", "Cargo.toml",
         "tools/comment-exceptions.json", "project-settings/tools/band_simulator.py",
         "project-settings/model-tests/test_code_on_checkout.py", "project-settings/model-tests/test_real_model_catalog.py")),
    "sysml-documentation": (
        ("docs/sysml/shack/Shack.sysml", "tools/sysml/architecture-oracle.json", "docs/WSTX Rust FSD.md",
         "project-settings/config.yaml", "project-settings/product-knows-no-test.txt",
         "project-settings/model-tests/checkout.py", "project-settings/model-tests/test_real_model_catalog.py"),
        ("crates/qso/src/part.rs", "fixtures/transmit/ft8code-vectors.json", "README.md", "Cargo.toml",
         "tools/comment-exceptions.json", "project-settings/tools/band_simulator.py",
         "project-settings/model-tests/test_code_on_checkout.py", "project-settings/model-tests/test_tool_on_history.py")),
    "shack-simulator": (
        ("crates/shack/src/main.rs", "crates/shack/tests/program/tc_005_008_simulator.rs", "crates/shack/tests/common/mod.rs",
         "crates/ui/page/main.mjs", "crates/hamlib/vendor/stub/pthread.h", "crates/settings/data/cty.dat",
         "docs/sysml/settings/dxcc-entity-numbers.json", "project-settings/tools/band_simulator.py", "Cargo.lock"),
        ("crates/shack/tests/operator_link/main.rs", "crates/shack/tests/ic7300.rs", "crates/receive/tests/common/corpus.rs",
         "crates/ui/tests/modules/waterfall.test.js", "docs/sysml/shack/Shack.sysml", "fixtures/transmit/ft8code-vectors.json",
         "README.md")),
    "shack-ic7300": (
        ("crates/shack/tests/ic7300.rs",),
        ("crates/shack/src/main.rs", "crates/shack/tests/common/program.rs", "crates/shack/tests/program/tc_005_008_simulator.rs",
         "crates/radiocontroller/src/windows_audio.rs", "crates/hamlib/tests/windows_input.rs",
         "project-settings/tools/ic7300_radio.py", "Cargo.lock")),
    "install-simulator": (
        ("project-settings/tools/install.py", "project-settings/tools/installer/procedure.py",
         "project-settings/tools/installer/start.ps1", "project-settings/tests/install_simulator.py",
         "crates/shack/tests/installed_program.rs", "crates/shack/src/main.rs", "project-settings/tools/band_simulator.py",
         "project-settings/tools/band_sound.py"),
        ("crates/shack/tests/program/tc_005_008_simulator.rs", "project-settings/tests/test_install.py",
         "crates/ui/tests/modules/waterfall.test.js", "docs/sysml/shack/Shack.sysml", "README.md")),
    "hamlib-simulator": (
        ("crates/hamlib/src/caps_shim.c", "crates/hamlib/build.rs", "crates/hamlib/tests/tc_009_019_exchanges.rs",
         "crates/transmit/tests/with_radio/bench.rs", "crates/radiocontroller/tests/common/mod.rs",
         "fixtures/transmit/ft8code-vectors.json", "project-settings/tools/ic7300_simulator.py", "Cargo.lock"),
        ("crates/hamlib/tests/tc_009_003_rigs.rs", "crates/transmit/tests/tc_111_010_tune_tone.rs",
         "crates/radiocontroller/tests/tc_009_003_link.rs", "crates/shack/src/main.rs", "crates/ui/page/main.mjs",
         "docs/sysml/radio/Radio.sysml", "fixtures/decoder/protocol-data/parity.dat",
         "crates/hamlib/tests/windows_input.rs", "project-settings/tools/band_simulator.py")),
    "hamlib-ic7300": (
        ("crates/radiocontroller/src/windows_audio.rs", "crates/hamlib/tests/windows_input.rs",
         "crates/hamlib/tests/windows_output.rs"),
        ("crates/radiocontroller/src/audio.rs", "crates/radiocontroller/src/output.rs", "crates/hamlib/src/caps_shim.c",
         "crates/hamlib/tests/common/mod.rs", "crates/hamlib/tests/tc_009_019_exchanges.rs",
         "crates/transmit/tests/with_radio/bench.rs", "project-settings/tools/ic7300_radio.py", "Cargo.lock")),
}
# The browser of the page tests, those tests, and a test of the page's link: no slow suite runs any of it.
PAGE_TESTS = ("crates/shack/tests/page_link/tc_021_007_lost_socket.rs", "crates/ui/tests/page/browser.rs",
              "crates/ui/tests/page/page.rs", "crates/ui/tests/page/self_tests.rs", "crates/ui/tests/page/server.rs",
              "crates/ui/tests/page/tc_057_001_at_once.rs")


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
    """One line per root a suite of the model tool leaves out of its `paths` or, unless it is one of
    the slow ones, of its `select`."""
    out = []
    for row in rows:
        run = row.get("run", "")
        if row["suite"] == HISTORY or not any(mark in run for mark in READS_CHECKOUT):
            continue
        for key in ("paths",) if row["suite"] in NARROW else ("paths", "select"):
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
                     "tools/sysml/architecture-oracle.json", "server/src", "project-settings/product-knows-no-test.txt"):
            self.assertIn(root, self.roots)

    def test_a_root_of_every_setting_the_tool_reads_is_judged(self):
        config = {"model": {"folder": "f", "oracle": "o", "retired": "r", "ontology": "n", "exceptions": "e",
                            "hooks": "h", "paths": ["p/"], "needs": ["d/"], "sources": ["s"], "citations": ["c"],
                            "strings": ["t"], "code": {"rust": "x/src"}, "history": {"paths": ["y"]}}}
        self.assertEqual(roots(config), sorted(["f", "o", "r", "n", "e", "h", "p/", "d/", "s", "c", "t", "x/src", "y",
                                                WORKFLOWS]))

    def test_every_suite_of_the_model_tool_declares_every_root(self):
        self.assertEqual(findings(self.rows, self.roots), [])

    def test_the_suites_of_the_model_tool_are_these(self):
        judged = {r["suite"] for r in self.rows if any(m in r.get("run", "") for m in READS_CHECKOUT)}
        self.assertEqual(judged, {*WIDE, *NARROW, HISTORY})

    def test_a_root_left_out_of_the_paths_is_found(self):
        for name in (*WIDE, *NARROW):
            row = self.row(name)
            row["paths"] = [p for p in row["paths"] if p != "fixtures/"]
            self.assertEqual(findings([row], self.roots), [f"{name}: paths leaves out fixtures"], name)

    def test_a_root_left_out_of_the_selection_is_found(self):
        for name in WIDE:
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
        self.assertFalse(covered("missing.toml", ["missing.toml/"]))
        self.assertTrue(covered("tests", ["tests/"]))
        self.assertTrue(covered("project-settings", ["project-settings/"]))
        self.assertTrue(covered("project-settings/x", ["project-settings/"]))

    def test_a_suite_that_does_not_run_the_tool_is_not_judged(self):
        self.assertEqual(findings([{"suite": "x", "run": "cargo test", "paths": []}], self.roots), [])

    def test_the_slow_suites_of_the_model_tool_select_the_model_its_settings_and_their_own_tests(self):
        for name, select in NARROW.items():
            self.assertEqual(sorted(self.row(name)["select"]), sorted(select), name)


class Selection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # The suites of the crates have no file; what they select plays no part here.
        cls.rows = registry.validate(load_rows(), SUITES)

    def selected(self, *changed):
        return set(registry.selection(self.rows, list(changed)))

    def test_a_slow_suite_starts_only_for_a_change_that_can_alter_its_result(self):
        for name, (starts, others) in STARTED_BY.items():
            for path in (*starts, *others):
                with self.subTest(suite=name, changed=path):
                    self.assertEqual(name in self.selected(path), path in starts)

    def test_a_change_of_the_page_tests_starts_no_slow_suite(self):
        selected = self.selected(*PAGE_TESTS)
        self.assertEqual(selected & set(STARTED_BY), set())
        self.assertIn("source-model-traces", selected)

    def test_a_change_of_the_model_and_the_code_starts_both_slow_suites_of_the_model_tool(self):
        self.assertLessEqual(set(NARROW), self.selected("docs/sysml/shack/Shack.sysml", "crates/shack/src/main.rs"))

    def test_no_change_of_the_product_starts_the_tests_on_the_history(self):
        for path in ("docs/sysml/shack/Shack.sysml", "tools/sysml/architecture-oracle.json", "crates/shack/src/main.rs", "Cargo.toml",
                     "project-settings/tests/test_suite_inputs.py"):
            self.assertNotIn(HISTORY, self.selected(path), path)
        for path in ("harness:core/skills/sysml-authoring/scripts/sysml.py", "project-settings/model-tests/test_tool_on_history.py"):
            self.assertIn(HISTORY, self.selected(path), path)

    def test_a_file_no_entry_names_selects_every_functional_suite_without_a_reservation(self):
        functional = {name for name, row in self.rows.items() if not registry.timed(row) and not row.get("reservations")}
        self.assertEqual(self.selected("no-entry-names-this.txt") - {HISTORY}, functional - {HISTORY})
        self.assertLess(self.selected("README.md"), functional)


if __name__ == "__main__":
    unittest.main()
