"""The filter forms of the registry project-settings/suites/ (`filter:`, read only by
`gate.py --suite NAME --filter WORDS`): each runs exactly the steps of its suite's run. Reads the
suite files and runs nothing."""
import copy
import os
import re
import shlex
import unittest

import yaml

# The checkout: two folders above project-settings/tests/.
ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
REGISTRY = os.path.join(ROOT, "project-settings", "suites")
HELPER_ARG = "$HARNESS_PATH/core/tools/filter_run.py"
PLACEHOLDER = "PLACEHOLDERWORD"
MARKERS = ("@run", "@libtest", "@node", "@unittest")

WITH_FORM = {"sysml-documentation", "sysml-checkout-tests", "sysml-history-tests",
             "settings-tests", "settings-live", "bandpicture-simulator", "shacklog-simulator", "hamlib-simulator",
             "hamlib-ic7300", "shack-simulator", "shack-ic7300", "install-simulator", "source-model-traces"}
WITHOUT_FORM = {"sysml-equivalence", "product-knows-no-test", "product-ontology", "model-drawing"}
REASON = "# No filter form:"


def left_out(step):
    """True for a step of a run that selects no tests and that a form leaves out."""
    return step == ["python", "$HARNESS_PATH/core/skills/sysml-authoring/scripts/sysml.py", "check"] or "--verify-manifest" in step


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
        del self.row(rows, "sysml-checkout-tests")["filter"]
        self.assertNotEqual(set_findings(rows, self.texts), [])

    def test_a_suite_without_a_form_and_without_its_reason_fails_the_check(self):
        texts = {name: text.replace("  # No filter form: the run is a model check with no tests to select.\n", "")
                 for name, text in self.texts.items()}
        self.assertNotEqual(set_findings(self.rows, texts), [])

    def test_a_reason_in_another_suite_file_does_not_count(self):
        texts, reason = dict(self.texts), "  # No filter form: the run is a model check with no tests to select.\n"
        self.assertIn(reason, texts["sysml-equivalence"])
        texts["sysml-checkout-tests"] = texts["sysml-checkout-tests"] + texts["sysml-equivalence"]
        texts["sysml-equivalence"] = texts["sysml-equivalence"].replace(reason, "")
        self.assertNotEqual(set_findings(self.rows, texts), [])

    def test_each_form_runs_exactly_the_steps_of_its_run(self):
        for row in self.rows:
            if "filter" in row:
                with self.subTest(suite=row["suite"]):
                    self.assertEqual(step_findings(row), [])

    def test_a_form_that_drops_an_argument_of_its_run_fails(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-checkout-tests"))
        self.assertIn(' -p "test_tool_on_checkout.py"', row["filter"])
        row["filter"] = row["filter"].replace(' -p "test_tool_on_checkout.py"', "")
        self.assertNotEqual(step_findings(row), [])

    def test_a_form_that_names_another_test_file_fails(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-documentation"))
        row["filter"] = row["filter"].replace('-p "test_real_model_*.py"', '-p "test_tool_*.py"')
        self.assertNotEqual(step_findings(row), [])

    def test_a_form_that_adds_a_name_pattern_fails(self):
        for name in ("sysml-checkout-tests", "settings-tests"):
            row = copy.deepcopy(self.row(self.rows, name))
            row["filter"] = row["filter"].replace(" -v", " -v -k x", 1).replace(" -q", " -q -k x", 1)
            self.assertNotEqual(step_findings(row), [], name)

    def test_a_step_of_the_run_that_selects_no_tests_is_left_out_only_where_listed(self):
        row = copy.deepcopy(self.row(self.rows, "sysml-checkout-tests"))
        row["run"] = "python $HARNESS_PATH/core/skills/sysml-authoring/scripts/sysml.py traces && " + row["run"]
        self.assertNotEqual(step_findings(row), [])

    WRAPPER = "python project-settings/tools/ic7300_simulator.py -- python project-settings/tools/band_simulator.py band --"
    CARGO = "cargo test --locked -p wsjt-rust-shack -- --ignored --test-threads=1"

    def wrapped(self, run_wrapper, form_wrapper):
        return {"suite": "shack-simulator", "run": f"{run_wrapper} {self.CARGO}".strip(),
                "filter": f"{form_wrapper} python {HELPER_ARG} shack-simulator {{filter}} @libtest {self.CARGO}".strip()}

    def test_a_form_may_run_its_helper_inside_the_tools_that_wrap_its_run(self):
        self.assertEqual(step_findings(self.wrapped(self.WRAPPER, self.WRAPPER)), [])

    def test_a_form_whose_tools_are_not_those_of_its_run_fails(self):
        other = self.WRAPPER.replace(" band --", " runner --")
        for run_wrapper, form_wrapper in ((self.WRAPPER, ""), ("", self.WRAPPER), (self.WRAPPER, other),
                                          (self.WRAPPER, "python project-settings/tools/ic7300_simulator.py --")):
            with self.subTest(run=run_wrapper, form=form_wrapper):
                self.assertNotEqual(step_findings(self.wrapped(run_wrapper, form_wrapper)), [])


if __name__ == "__main__":
    unittest.main()
