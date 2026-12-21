"""The filter forms of the registry harness/project/suites/ (`filter:`, read only by
`gate.py --suite NAME --filter WORDS`) and harness/project/tools/filter_run.py, which they run.

The registry checks read the suite files of harness/project/suites/ and run nothing. The run checks build fixture tests
for each runner family in a temporary folder (a Cargo crate, a Cargo workspace whose packages
have test targets, a node --test file and a unittest module) and run filter_run.py on them with
the real runners: cargo, node and Python. No station, radio or network.
"""
import copy
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest

import yaml

# The checkout: three folders above harness/project/tests/.
ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
REGISTRY = os.path.join(ROOT, "harness", "project", "suites")
HELPER = os.path.join(ROOT, "harness", "project", "tools", "filter_run.py")
HELPER_ARG = "harness/project/tools/filter_run.py"
PLACEHOLDER = "PLACEHOLDERWORD"
MARKERS = ("@run", "@libtest", "@node", "@unittest")

WITH_FORM = {"sysml-documentation", "sysml-tools", "sysml-architecture", "sysml-equivalence-tests", "sysml-checkout-tests",
             "harness-tests", "ranking", "settings", "shacktime", "bandpicture", "settings-live", "bandpicture-simulator",
             "receive", "shacklog", "shacklog-simulator", "transmit", "qso", "radiocontroller", "auto",
             "manualselector", "ui", "shack", "hamlib", "hamlib-simulator", "shack-simulator"}
WITHOUT_FORM = {"sysml-equivalence", "source-model-traces", "product-knows-no-test", "product-ontology", "model-drawing",
                "installed-copies"}
REASON = "# No filter form:"


def left_out(step):
    """True for a step of a run that selects no tests and that a form leaves out."""
    return step == ["python", "harness/general/core/skills/sysml-authoring/scripts/sysml.py", "check"] or "--verify-manifest" in step


def entry_blocks(text):
    """{suite: the lines of its entry} of the registry text."""
    blocks, name = {}, None
    for line in text.splitlines():
        m = re.match(r"- suite: (\S+)", line)
        if m:
            name = m.group(1)
            blocks[name] = []
        elif line and not line.startswith(" "):
            name = None
        elif name:
            blocks[name].append(line)
    return blocks


def set_findings(rows, texts):
    """The differences between the suites with and without a form and the lists above;
    `texts` holds each suite file's text by suite name."""
    have = {r["suite"] for r in rows if "filter" in r}
    lack = {r["suite"] for r in rows if "filter" not in r}
    found = []
    if have != WITH_FORM:
        found.append(f"with a form: {sorted(have ^ WITH_FORM)} differ")
    if lack != WITHOUT_FORM:
        found.append(f"without a form: {sorted(lack ^ WITHOUT_FORM)} differ")
    for name in sorted(lack):
        own = entry_blocks(texts.get(name, "")).get(name, [])
        if not any(line.strip().startswith(REASON) for line in own):
            found.append(f"{name}: no `{REASON}` reason comment in its entry")
    return found


def split_steps(tokens):
    steps, cur = [], []
    for t in tokens:
        if t == "&&":
            steps.append(cur)
            cur = []
        else:
            cur.append(t)
    return steps + [cur]


def step_findings(row):
    """What the suite's form runs that its run does not, or leaves out that it runs. The helper
    may run inside tools that start the suite's simulators (`TOOL ... --`); each step of the
    helper then counts as run inside them."""
    name, form = row["suite"], row["filter"]
    if form.count("{filter}") != 1:
        return [f"{name}: {{filter}} must stand once in the form"]
    run_steps = split_steps(shlex.split(row["run"]))
    segments = split_steps(shlex.split(form.replace("{filter}", PLACEHOLDER)))
    at = next((i for i in range(len(segments[-1])) if segments[-1][i:i + 2] == ["python", HELPER_ARG]), 0)
    wrapper, helper = segments[-1][:at], segments[-1][at:]
    if helper[:4] != ["python", HELPER_ARG, name, PLACEHOLDER] or len(helper) < 5 or helper[4] not in MARKERS:
        return [f"{name}: the form must end in `[TOOL ... --] python {HELPER_ARG} {name} {{filter}} @<step> ...`"]
    steps, cur = [], None
    for t in helper[4:]:
        if t in MARKERS:
            cur = [t]
            steps.append(cur)
        else:
            cur.append(t)
    found = []
    for marker, *argv in steps:
        test_runner = (argv[:2] == ["cargo", "test"], argv[:1] == ["node"] and "--test" in argv,
                       argv[:3] == ["python", "-m", "unittest"])
        expected = {"@libtest": test_runner[0], "@node": test_runner[1], "@unittest": test_runner[2],
                    "@run": not any(test_runner)}[marker]
        if not expected:
            found.append(f"{name}: {marker} does not fit its command {shlex.join(argv)}")
    formed = segments[:-1] + [wrapper + argv for _, *argv in steps]
    kept = [s for s in run_steps if not left_out(s)]
    if formed != kept:
        found.append(f"{name}: the form's steps {formed} are not the run's {kept}")
    return found


def load():
    """(the entries of every suite file, {suite: the text of its file})."""
    rows, texts = [], {}
    for name in sorted(os.listdir(REGISTRY)):
        with open(os.path.join(REGISTRY, name), encoding="utf-8") as f:
            text = f.read()
        entries = yaml.safe_load(text)
        rows.extend(entries)
        for entry in entries:
            texts[entry["suite"]] = text
    return rows, texts


class Registry(unittest.TestCase):
    def setUp(self):
        self.rows, self.texts = load()

    def row(self, rows, name):
        return next(r for r in rows if r["suite"] == name)

    def test_the_suites_with_a_form_are_those_listed_and_the_others_give_their_reason(self):
        self.assertEqual(set_findings(self.rows, self.texts), [])

    def test_a_suite_without_a_form_that_gains_one_fails_the_check(self):
        rows = copy.deepcopy(self.rows)
        self.row(rows, "product-knows-no-test")["filter"] = "python x.py {filter}"
        self.assertNotEqual(set_findings(rows, self.texts), [])

    def test_a_suite_with_a_form_that_loses_it_fails_the_check(self):
        rows = copy.deepcopy(self.rows)
        del self.row(rows, "sysml-tools")["filter"]
        self.assertNotEqual(set_findings(rows, self.texts), [])

    def test_a_suite_without_a_form_and_without_its_reason_fails_the_check(self):
        texts = {name: text.replace("  # No filter form: the run is a model check with no tests to select.\n", "")
                 for name, text in self.texts.items()}
        self.assertNotEqual(set_findings(self.rows, texts), [])

    def test_a_reason_in_another_suite_file_does_not_count(self):
        texts = dict(self.texts)
        texts["sysml-equivalence"] = texts["sysml-equivalence"].replace(
            "  # No filter form: the run is a model check with no tests to select.\n", "")
        texts["sysml-tools"] = texts["sysml-tools"] + texts["source-model-traces"]
        self.assertNotEqual(set_findings(self.rows, texts), [])

    def test_each_form_runs_exactly_the_steps_of_its_run(self):
        for row in self.rows:
            if "filter" in row:
                with self.subTest(suite=row["suite"]):
                    self.assertEqual(step_findings(row), [])

    def test_a_form_that_drops_an_argument_of_its_run_fails(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-tools"))
        self.assertIn(' -p "test_[!adre]*.py"', row["filter"])
        row["filter"] = row["filter"].replace(' -p "test_[!adre]*.py"', "")
        self.assertNotEqual(step_findings(row), [])

    def test_a_form_that_names_another_test_file_fails(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-architecture"))
        row["filter"] = row["filter"].replace('-p "test_a*.py"', '-p "test_e*.py"')
        self.assertNotEqual(step_findings(row), [])

    def test_a_form_that_adds_a_name_pattern_fails(self):
        for name in ("sysml-tools", "harness-tests"):
            row = copy.deepcopy(self.row(self.rows, name))
            row["filter"] = row["filter"].replace(" -v", " -v -k x", 1).replace(" -q", " -q -k x", 1)
            self.assertNotEqual(step_findings(row), [], name)

    def test_a_step_of_the_run_that_selects_no_tests_is_left_out_only_where_listed(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-tools"))
        row["run"] = "python harness/general/core/skills/sysml-authoring/scripts/sysml.py traces && " + row["run"]
        self.assertNotEqual(step_findings(row), [])

    WRAPPER = "python harness/project/tools/ic7300_simulator.py -- python harness/project/tools/band_simulator.py band --"
    CARGO = "cargo test --locked -p wstx-shack -- --ignored --test-threads=1"

    def wrapped(self, run_wrapper, form_wrapper):
        return {"suite": "shack-simulator", "run": f"{run_wrapper} {self.CARGO}".strip(),
                "filter": f"{form_wrapper} python {HELPER_ARG} shack-simulator {{filter}} @libtest {self.CARGO}".strip()}

    def test_a_form_may_run_its_helper_inside_the_tools_that_wrap_its_run(self):
        self.assertEqual(step_findings(self.wrapped(self.WRAPPER, self.WRAPPER)), [])

    def test_a_form_whose_tools_are_not_those_of_its_run_fails(self):
        other = self.WRAPPER.replace(" band --", " tone --")
        for run_wrapper, form_wrapper in ((self.WRAPPER, ""), ("", self.WRAPPER), (self.WRAPPER, other),
                                          (self.WRAPPER, "python harness/project/tools/ic7300_simulator.py --")):
            with self.subTest(run=run_wrapper, form=form_wrapper):
                self.assertNotEqual(step_findings(self.wrapped(run_wrapper, form_wrapper)), [])

LIB_RS = """
#[cfg(test)]
mod tests {
    #[test]
    fn alpha() {}
    #[test]
    fn bravo() {}
    #[test]
    fn charlie() {}
    #[test]
    fn delta_fails() {
        panic!("delta fails on purpose");
    }
}

#[cfg(test)]
mod other {
    #[test]
    fn alpha_elsewhere() {}
}
"""

# The workspace of the test targets: its root package has a unit test and two test targets, its
# member one test target.
TARGETS_LIB_RS = """
#[cfg(test)]
mod tests {
    #[test]
    fn lib_alpha() {}
}
"""
FIRST_TARGET = "#[test]\nfn one_first() {}\n#[test]\nfn two_first() {}\n"
SECOND_TARGET = "#[test]\nfn one_second() {}\n#[test]\nfn two_second() {}\n"
OTHER_TARGET = "#[test]\nfn one_other() {}\n"

NODE_TEST = """
const test = require('node:test');
const assert = require('node:assert');
test('alpha', () => {});
test('bravo', () => {});
test('charlie', () => {});
test('delta fails', () => { assert.fail('delta fails on purpose'); });
test('echo only in node', () => {});
test('foxtrot skipped', { skip: true }, () => {});
"""

# A file whose asynchronous before hook opens a handle that only its after hook closes, as
# the browser test files do with Chromium.
NODE_HOOKED = """
const {test, before, after} = require('node:test');
let timer;
before(async () => { await new Promise(r => setTimeout(r, 300)); timer = setInterval(() => {}, 1000); });
after(async () => { clearInterval(timer); });
test('golf with hooks', async () => {});
"""

UNITTEST = """
import unittest


class Fixture(unittest.TestCase):
    def test_alpha(self):
        pass

    def test_bravo(self):
        pass

    def test_charlie(self):
        pass

    def test_delta_fails(self):
        self.fail("delta fails on purpose")
"""


class Runs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.mkdtemp(prefix="filter-forms-")
        crate = os.path.join(cls.dir, "crate")
        os.makedirs(os.path.join(crate, "src"))
        with open(os.path.join(crate, "Cargo.toml"), "w", encoding="utf-8") as f:
            f.write('[package]\nname = "filter_fixture"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n')
        with open(os.path.join(crate, "src", "lib.rs"), "w", encoding="utf-8") as f:
            f.write(LIB_RS)
        with open(os.path.join(cls.dir, "fixture.test.cjs"), "w", encoding="utf-8") as f:
            f.write(NODE_TEST)
        cls.hooked = os.path.join(cls.dir, "hooked.test.cjs")
        with open(cls.hooked, "w", encoding="utf-8") as f:
            f.write(NODE_HOOKED)
        cls.py = os.path.join(cls.dir, "py")
        os.makedirs(cls.py)
        with open(os.path.join(cls.py, "test_fixture.py"), "w", encoding="utf-8") as f:
            f.write(textwrap.dedent(UNITTEST))
        cls.targets = os.path.join(cls.dir, "targets", "Cargo.toml")
        for path, text in (
                ("Cargo.toml", '[package]\nname = "targets_fixture"\nversion = "0.1.0"\nedition = "2021"\n\n'
                               '[workspace]\nmembers = ["other"]\n'),
                ("src/lib.rs", TARGETS_LIB_RS), ("tests/first_target.rs", FIRST_TARGET),
                ("tests/second_target.rs", SECOND_TARGET),
                ("other/Cargo.toml", '[package]\nname = "other_fixture"\nversion = "0.1.0"\nedition = "2021"\n'),
                ("other/src/lib.rs", ""), ("other/tests/other_target.rs", OTHER_TARGET)):
            path = os.path.join(cls.dir, "targets", path)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
        cls.env = {**os.environ, "CARGO_TARGET_DIR": os.path.join(cls.dir, "target")}
        cls.libtest = ["@libtest", "cargo", "test", "--manifest-path", os.path.join(crate, "Cargo.toml"), "--lib"]
        cls.node = ["@node", "node", "--test", "--test-concurrency=1", os.path.join(cls.dir, "fixture.test.cjs")]
        cls.unittest = ["@unittest", sys.executable, "-m", "unittest", "discover", "-s", cls.py,
                        "-p", "test_fixture.py", "-v"]
        # The fixture crate compiles once here, not inside the timed assertions.
        subprocess.run(["cargo", "test", "--manifest-path", os.path.join(crate, "Cargo.toml"), "--lib", "--no-run"],
                       env=cls.env, capture_output=True, check=True)
        subprocess.run(["cargo", "test", "--manifest-path", cls.targets, "--workspace", "--no-run"],
                       env=cls.env, capture_output=True, check=True)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.dir, ignore_errors=True)

    def run_helper(self, words, *steps, cwd=None):
        argv = [sys.executable, HELPER, "fixture", *words]
        for step in steps:
            argv += step
        r = subprocess.run(argv, env=self.env, capture_output=True, text=True, encoding="utf-8", errors="replace",
                           timeout=300, cwd=cwd)
        return r.returncode, r.stdout, r.stderr

    def family(self, name):
        return {"libtest": self.libtest, "node": self.node, "unittest": self.unittest}[name]

    def ran(self, family, out, test):
        return {"libtest": f"test tests::{test} ... ok" in out,
                "node": re.search(rf"✔ {test} \(", out) is not None,
                "unittest": f"test_{test} (" in out and "... ok" in out.split(f"test_{test} (", 1)[1].splitlines()[0]
                }[family]

    def test_two_words_run_the_two_tests_they_name_and_not_the_third(self):
        for family in ("libtest", "node", "unittest"):
            with self.subTest(family=family):
                rc, out, err = self.run_helper(["alpha", "bravo"], self.family(family))
                self.assertEqual(rc, 0, out + err)
                self.assertTrue(self.ran(family, out, "alpha"), out)
                self.assertTrue(self.ran(family, out, "bravo"), out)
                self.assertNotIn("charlie", out)
                self.assertNotIn("delta", out)

    def test_a_word_that_selects_no_test_is_red_in_every_runner_family(self):
        for family in ("libtest", "node", "unittest"):
            with self.subTest(family=family):
                rc, out, err = self.run_helper(["zulu"], self.family(family))
                self.assertNotEqual(rc, 0, out + err)
                self.assertIn("filter_run: fixture: no test selected by --filter zulu", err)

    def test_a_node_file_named_by_a_relative_path_with_no_matching_test_is_red(self):
        rc, out, err = self.run_helper(["zulu"], self.node[:4] + ["fixture.test.cjs"], cwd=self.dir)
        self.assertNotEqual(rc, 0, out + err)
        self.assertIn("filter_run: fixture: no test selected by --filter zulu", err)

    def test_a_skipped_test_is_no_test_that_ran(self):
        rc, out, err = self.run_helper(["foxtrot"], self.node)
        self.assertNotEqual(rc, 0, out + err)
        self.assertIn("no test selected", err)

    def test_a_word_that_matches_in_one_step_of_two_passes(self):
        rc, out, err = self.run_helper(["echo"], self.libtest, self.node)
        self.assertEqual(rc, 0, out + err)
        self.assertIn("filter_run: fixture: 1 test(s) ran for --filter echo", out)

    def test_a_word_that_selects_a_failing_test_is_red_and_shows_its_failure(self):
        for family in ("libtest", "node", "unittest"):
            with self.subTest(family=family):
                rc, out, err = self.run_helper(["delta"], self.family(family))
                self.assertNotEqual(rc, 0, out + err)
                self.assertIn("delta fails on purpose", out)
                self.assertNotIn("no test selected", err)

    def test_a_word_narrows_a_cargo_test_name_filter_and_never_widens_it(self):
        rc, out, err = self.run_helper(["alpha"], self.libtest + ["tests::"])
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test tests::alpha ... ok", out)
        self.assertNotIn("test other::alpha_elsewhere ... ok", out)
        rc, out, err = self.run_helper(["alpha_elsewhere"], self.libtest + ["tests::"])
        self.assertNotEqual(rc, 0, out + err)
        self.assertIn("no test selected", err)

    def test_a_word_narrows_a_node_name_pattern_and_never_widens_it(self):
        step = self.node[:4] + ["--test-name-pattern=^(alpha|charlie)"] + self.node[4:]
        rc, out, err = self.run_helper(["alpha|bravo"], step)
        self.assertEqual(rc, 0, out + err)
        self.assertTrue(self.ran("node", out, "alpha"), out)
        self.assertFalse(self.ran("node", out, "bravo"), out)
        self.assertNotIn("charlie", out)

    def test_a_node_file_whose_hooks_open_a_handle_ends_when_no_test_of_it_matches(self):
        for words, rc_expected in ((["alpha"], 0), (["zulu"], 1)):
            with self.subTest(words=words):
                t0 = time.monotonic()
                rc, out, err = self.run_helper(words, self.node + [self.hooked])
                self.assertEqual(rc, rc_expected, out + err)
                self.assertLess(time.monotonic() - t0, 60, out + err)

    def test_a_skip_of_the_step_holds_under_a_word(self):
        rc, out, err = self.run_helper(["alpha", "bravo"], self.libtest + ["--", "--skip", "bravo"])
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("tests::bravo", out)
        rc, out, err = self.run_helper(["alpha", "bravo"], self.node[:4] + ["--test-skip-pattern=^bravo"] + self.node[4:])
        self.assertEqual(rc, 0, out + err)
        self.assertTrue(self.ran("node", out, "alpha"), out)
        self.assertFalse(self.ran("node", out, "bravo"), out)

    def test_a_form_without_words_or_with_an_unknown_cargo_option_is_refused(self):
        rc, _, err = self.run_helper([], self.node)
        self.assertEqual(rc, 2)
        self.assertIn("no filter word", err)
        rc, _, err = self.run_helper(["alpha"], self.libtest[:3] + ["--mystery", "x"])
        self.assertEqual(rc, 2)
        self.assertIn("unknown cargo option --mystery", err)

    def target_step(self, *more):
        return ["@libtest", "cargo", "test", "--manifest-path", self.targets, *more]

    def test_a_word_that_names_a_test_target_runs_the_tests_of_that_target_only(self):
        rc, out, err = self.run_helper(["first_target"], self.target_step("-p", "targets_fixture"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_first ... ok", out)
        self.assertIn("test two_first ... ok", out)
        self.assertNotIn("one_second", out)
        self.assertNotIn("lib_alpha", out)
        self.assertIn("filter_run: fixture: 2 test(s) ran for --filter first_target", out)

    def test_a_skip_of_the_step_holds_in_a_selected_target(self):
        rc, out, err = self.run_helper(["first_target"], self.target_step("--", "--skip", "two_first"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_first ... ok", out)
        self.assertNotIn("two_first", out)

    def test_a_name_filter_of_the_step_holds_in_a_selected_target(self):
        rc, out, err = self.run_helper(["first_target"], self.target_step("one"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_first ... ok", out)
        self.assertNotIn("two_first", out)

    def test_a_step_that_names_its_own_test_targets_reaches_only_those(self):
        step = self.target_step("--test", "second_target")
        rc, out, err = self.run_helper(["second_target"], step)
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_second ... ok", out)
        rc, out, err = self.run_helper(["first_target"], step)
        self.assertEqual(rc, 1, out + err)
        self.assertNotIn("one_first", out)
        self.assertIn("filter_run: fixture: no test selected by --filter first_target", err)

    def test_a_step_restricted_to_the_library_reaches_no_test_target(self):
        rc, out, err = self.run_helper(["first_target"], self.target_step("--tests"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_first ... ok", out)
        self.assertNotIn("lib_alpha", out)
        rc, out, err = self.run_helper(["first_target"], self.target_step("--lib"))
        self.assertEqual(rc, 1, out + err)
        self.assertNotIn("one_first", out)
        self.assertIn("no test selected by --filter first_target", err)

    def test_a_test_target_of_a_package_the_step_does_not_test_is_not_reached(self):
        rc, out, err = self.run_helper(["other_target"], self.target_step("-p", "other_fixture"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_other ... ok", out)
        for step in (self.target_step("-p", "targets_fixture"), self.target_step()):
            with self.subTest(step=step[5:]):
                rc, out, err = self.run_helper(["other_target"], step)
                self.assertEqual(rc, 1, out + err)
                self.assertNotIn("one_other", out)
                self.assertIn("no test selected by --filter other_target", err)

    def test_an_excluded_package_of_the_workspace_is_not_reached(self):
        rc, out, err = self.run_helper(["other_target"], self.target_step("--workspace"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_other ... ok", out)
        rc, out, err = self.run_helper(["other_target"], self.target_step("--workspace", "--exclude", "other_fixture"))
        self.assertEqual(rc, 1, out + err)
        self.assertNotIn("one_other", out)
        self.assertIn("no test selected by --filter other_target", err)

    def test_a_package_pattern_reaches_the_packages_it_matches(self):
        rc, out, err = self.run_helper(["other_target"], self.target_step("-p", "other_*"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_other ... ok", out)
        rc, out, err = self.run_helper(["other_target"], self.target_step("-p", "targets_*"))
        self.assertEqual(rc, 1, out + err)
        self.assertIn("no test selected by --filter other_target", err)

    def test_a_target_word_and_a_path_word_each_run_their_tests(self):
        rc, out, err = self.run_helper(["first_target", "lib_alpha"], self.target_step())
        self.assertEqual(rc, 0, out + err)
        self.assertIn("test one_first ... ok", out)
        self.assertIn("test tests::lib_alpha ... ok", out)
        self.assertNotIn("one_second", out)


if __name__ == "__main__":
    unittest.main()
