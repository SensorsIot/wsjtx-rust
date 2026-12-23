"""The rules on a model of the marks form (package `WstxMarks`): the form (TR-01), the key order
(TR-02), the catalog (TR-10, TR-19), requirements and cases (TR-11), the FR status (TR-12), the
code links (TR-13), the tags (TR-14), model and code (TR-16), the markers (TR-20), the trace
listing (TR-23), the links (TR-25), the carriers (TR-28) and the ontology (TR-29).

Isolated fixtures in a temporary folder; every entry, line and message is written by hand from
the fixture lines below. `MARKS_MODEL`, `MARKS_CODE` and `marks_tree` serve the architecture test
of the marks form too.
"""
import contextlib
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location("marks_form_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

MARKS_KEY = "shared/Marks.sysml"
CARRIERS_KEY = "carriers/Carriers.sysml"
SHACK_KEY = "shack/Shack.sysml"
CLOCK_KEY = "clock/Clock.sysml"
CLAUSES_KEY = "clock/ClockRequirements.sysml"
NEEDS_KEY = "needs/Needs.sysml"
MARKS_MODEL = {
    MARKS_KEY: """package WstxMarks {
    private import ScalarValues::*;
    enum def BuildProgress { enum planned; enum partlyBuilt; enum built; }
    metadata def BuildStatus { attribute build : BuildProgress; }
    metadata def ImplementedIn { attribute module : String; }
    metadata def CaseLevel { attribute level : Integer; }
    metadata def FollowsSource { attribute reference : String; }
    metadata def LeftOpen { attribute what : String; }
    metadata def Debugging;
    metadata def DesignGoal;
}
""",
    CARRIERS_KEY: """package WsjtRustCarriers {
    abstract connection def RadioControlCarrier {
        end port shackSide;
        end port farSide;
    }
    connection def CAT :> RadioControlCarrier;
    connection def FlexRadioAPI :> RadioControlCarrier;
    connection def UDP {
        end port shackSide;
        end port farSide;
    }
}
""",
    SHACK_KEY: "\n".join([
        "package WsjtRustShack {",                                                                 # 1
        "    private import WsjtRustCarriers::*;",                                                 # 2
        "    private import WsjtRustClock::*;",                                                    # 3
        "    part def ShackEnvironment {",                                                     # 4
        "        part shack : Shack;",                                                         # 5
        "        part radio : Radio;",                                                         # 6
        "        part reporter : Reporter;",                                                   # 7
        "        connection cat : CatLink connect shack.controller to radio;",                 # 8
        "        connection reports : ReportLink connect shack.clock to reporter;",            # 9
        "    }",                                                                               # 10
        "    part def Shack {",                                                                # 11
        "        part clock : Clock;",                                                         # 12
        "        part controller : Controller;",                                               # 13
        "        connection tick connect clock to controller;",                                # 14
        "    }",                                                                               # 15
        "    part def Radio;",                                                                 # 16
        "    part def Reporter;",                                                              # 17
        "    connection def CatLink :> RadioControlCarrier {",                                 # 18
        "        end controller :>> shackSide;",                                               # 19
        "        end radio :>> farSide;",                                                      # 20
        "        doc /* The control link. */",                                                 # 21
        "    }",                                                                               # 22
        "    connection def ReportLink :> UDP {",                                              # 23
        "        end clock :>> shackSide;",                                                    # 24
        "        end reporter :>> farSide;",                                                   # 25
        "        doc /* The reports. */",                                                      # 26
        "    }",                                                                               # 27
        "}",                                                                                   # 28
    ]) + "\n",
    CLOCK_KEY: "\n".join([
        "package WsjtRustClock {",                                                                 # 1
        "    private import ScalarValues::*;",                                                 # 2
        "    private import WstxMarks::*;",                                                    # 3
        "    part def Clock {",                                                                # 4
        '        @ImplementedIn { module = "server/src/clock/clock.rs"; }',                    # 5
        "    }",                                                                               # 6
        "    part def Controller {",                                                           # 7
        '        @ImplementedIn { module = "server/src/clock/controller.rs"; }',               # 8
        "        part ticker : Ticker;",                                                       # 9
        "        ref part spare : Spare;",                                                     # 10
        "    }",                                                                               # 11
        "    part def Ticker;",                                                                # 12
        "    part def Spare;",                                                                 # 13
        "    attribute def Hold {",                                                            # 14
        "        attribute holdSeconds : Integer = 2;",                                        # 15
        "    }",                                                                               # 16
        "}",                                                                                   # 17
    ]) + "\n",
    CLAUSES_KEY: "\n".join([
        "package WsjtRustClockRequirements {",                                                     # 1
        "    private import WstxMarks::*;",                                                    # 2
        "    private import WsjtRustClock::*;",                                                    # 3
        "    private import WsjtRustShack::*;",                                                    # 4
        "    requirement <'CL-001-01'> 'Time held' {",                                         # 5
        "        subject clock : Clock;",                                                      # 6
        "        @BuildStatus { build = BuildProgress::built; }",                                 # 7
        "    }",                                                                               # 8
        "    requirement <'CL-001-02'> 'Time shown' {",                                        # 9
        "        subject clock : Clock;",                                                      # 10
        "        @BuildStatus { build = BuildProgress::partlyBuilt; }",                               # 11
        '        @ImplementedIn { module = "server/src/clock/shown.rs"; }',                    # 12
        "        assume 'CL-001-01';",                                                         # 13
        "    }",                                                                               # 14
        "    requirement <'CL-001-03'> 'Ticks counted' {",                                     # 15
        "        subject ticker : Ticker;",                                                    # 16
        "        @BuildStatus { build = BuildProgress::partlyBuilt; }",                               # 17
        "    }",                                                                               # 18
        "    requirement <'CL-001-04'> 'Radio kept' {",                                        # 19
        "        subject cat : CatLink;",                                                      # 20
        "        @BuildStatus { build = BuildProgress::planned; }",                               # 21
        "    }",                                                                               # 22
        "    verification <'TC-001-001'> 'Time held' {",                                       # 23
        "        subject clock : Clock;",                                                      # 24
        "        objective { verify 'CL-001-01'; }",                                           # 25
        "        @CaseLevel { level = 2; }",                                                   # 26
        "    }",                                                                               # 27
        "    verification <'TC-001-002'> 'Time shown' {",                                      # 28
        "        subject clock : Clock;",                                                      # 29
        "        objective { verify 'CL-001-02'; }",                                           # 30
        "        @WstxMarks::CaseLevel { level = 1; }",                                        # 31
        "    }",                                                                               # 32
        "}",                                                                                   # 33
    ]) + "\n",
    NEEDS_KEY: "\n".join([
        "package WsjtRustNeeds {",                                                                 # 1
        "    private import WstxMarks::*;",                                                    # 2
        "    private import WsjtRustShack::*;",                                                    # 3
        "    requirement <'FR-001'> 'Time kept' {",                                            # 4
        "        subject shack : Shack;",                                                      # 5
        "        @BuildStatus { build = BuildProgress::partlyBuilt; }",                               # 6
        "        require WsjtRustClockRequirements::'CL-001-01' { in :>> clock = shack.clock; }",  # 7
        "        require WsjtRustClockRequirements::'CL-001-03' { in :>> ticker = shack.controller.ticker; }",  # 8
        "    }",                                                                               # 9
        "}",                                                                                   # 10
    ]) + "\n",
}
MARKS_CODE = {
    "server/src/clock/clock.rs": "pub fn now() -> u64 {\n    0\n}\n",
    "server/src/clock/controller.rs": "pub struct Hold;\n\npub const HOLD_SECONDS: u64 = 2;\n",
    "server/src/clock/shown.rs": "pub fn shown() {}\n",
    "server/tests/clock.rs": "// Proves: TC-001-001-P\n#[test]\nfn held() {}\n",
}
ONTOLOGY = """# The terms of the fixture.
Clock:
  group: thing
  is: "What keeps the time of the shack."
  for: "Every slot starts on time."
  limits: "Only the shack sets it."
  not: [Ticker]
  has: [Ticker]
  source: ours
Ticker:
  group: thing
  is: "What counts the ticks."
  specializes: [Counter]
  replaces: [tick source]
  also: tick
Counter:
  group: act
  is: "Counting."
"""
ENTRIES = {
    "FR-001": {"kind": "requirement", "file": NEEDS_KEY, "line": 4, "state": "partlyBuilt", "own": [],
               "requires": ["CL-001-01", "CL-001-03"], "assumes": [], "cases": []},
    "CL-001-01": {"kind": "requirement", "file": CLAUSES_KEY, "line": 5, "state": "built", "own": [],
                  "requires": [], "assumes": [], "cases": ["TC-001-001"]},
    "CL-001-02": {"kind": "requirement", "file": CLAUSES_KEY, "line": 9, "state": "partlyBuilt",
                  "own": ["server/src/clock/shown.rs"], "requires": [], "assumes": ["CL-001-01"], "cases": ["TC-001-002"]},
    "CL-001-03": {"kind": "requirement", "file": CLAUSES_KEY, "line": 15, "state": "partlyBuilt", "own": [],
                  "requires": [], "assumes": [], "cases": []},
    "CL-001-04": {"kind": "requirement", "file": CLAUSES_KEY, "line": 19, "state": "planned", "own": [],
                  "requires": [], "assumes": [], "cases": []},
    "TC-001-001": {"kind": "verification", "file": CLAUSES_KEY, "line": 23, "refs": ["CL-001-01"], "level": 2},
    "TC-001-002": {"kind": "verification", "file": CLAUSES_KEY, "line": 28, "refs": ["CL-001-02"], "level": 1},
}


def marks_tree(test: unittest.TestCase, model=None, code=None, ontology=ONTOLOGY) -> Path:
    """A temporary root with `model` below `docs/sysml`, `ontology` as its `ontology.yaml`
    (None: none) and `code` beside it, removed after `test`."""
    temporary = tempfile.TemporaryDirectory()
    test.addCleanup(temporary.cleanup)
    root = Path(temporary.name)
    for key, text in (MARKS_MODEL if model is None else model).items():
        write(root / "docs/sysml" / key, text)
    if ontology is not None:
        write(root / "docs/sysml/ontology.yaml", ontology)
    for key, text in (MARKS_CODE if code is None else code).items():
        write(root / key, text)
    return root


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def edited(key: str, old: str, new: str, model=None) -> dict:
    """The model with `old` replaced by `new` once in the file `key`; fails when `old` does not
    stand there once."""
    model = dict(MARKS_MODEL if model is None else model)
    if model[key].count(old) != 1:
        raise AssertionError(f"edit does not target {key} once: {old}")
    model[key] = model[key].replace(old, new, 1)
    return model


class Fixture(unittest.TestCase):
    def catalog(self, model=None):
        root = marks_tree(self, model)
        return tool.canonical_catalog(root / "docs/sysml", root)

    def refused(self, model, message: str):
        with self.assertRaises(ValueError) as raised:
            self.catalog(model)
        self.assertEqual(str(raised.exception), message)

    def run_main(self, root: Path, *argv) -> tuple[int, str, str]:
        """`argv` on the tree `root`: (exit code, stdout, stderr)."""
        output, errors = io.StringIO(), io.StringIO()
        with mock.patch.object(tool, "ROOT", root), mock.patch.object(tool, "MODELS", root / "docs/sysml"), \
                mock.patch.object(tool, "FSD", root / "docs/FSD.md"), \
                mock.patch.object(tool, "validate", side_effect=AssertionError("validator invoked")), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
            status = tool.main(list(argv))
        return status, output.getvalue(), errors.getvalue()

    def links(self, model=None):
        root = marks_tree(self, model)
        models = root / "docs/sysml"
        origins = {}
        links, faults = tool.code_links(tool.Model(models), tool.canonical_catalog(models, root), origins)
        return links, tool.fault_lines(faults), origins


class FormTests(Fixture):
    def test_tv269_form_by_the_marks_package(self):
        """TV-269 (TR-01): a model that declares `WstxMarks` is read in the marks form; one that
        declares it and a package of the notes form, or none of them, is refused by each
        command that reads the model, exit 2, with its reason and nothing on stdout."""
        root = marks_tree(self)
        self.assertEqual(self.run_main(root, "status"),
                         (0, "FR-001 partlyBuilt: requires 2, 1 built, 1 partlyBuilt, 0 planned\n1 FRs: 0 built, 1 partlyBuilt, 0 planned\n",
                          ""))
        both = marks_tree(self, {**MARKS_MODEL, "shared/ModelBindings.sysml": "package WstxModelBindings {\n}\n"})
        neither = marks_tree(self, {key: text for key, text in MARKS_MODEL.items() if key != MARKS_KEY})
        reasons = {both: "Two model forms: the model declares WstxMarks and WstxModelBindings",
                   neither: "No model form: the model declares no package WstxMarks, WstxModelNotes, "
                            "WstxModelBindings or WstxCaseLevel"}
        for tree, reason in reasons.items():
            for command in ("status", "markers", "traces", "fingerprints", "check", "oracle"):
                with self.subTest(reason=reason, command=command):
                    self.assertEqual(self.run_main(tree, command), (2, "", f"SysML check failed: {reason}\n"))

    def test_tv270_files_go_to_the_pilot_in_key_order(self):
        """TV-270 (TR-02): the model files go to the Pilot in key order; `needs/Requirements.sysml`
        is not put first."""
        root = marks_tree(self, {**MARKS_MODEL, "needs/Requirements.sysml": "package WstxRequirements {\n}\n"})
        keys, paths = tool.model_keys(root / "docs/sysml")
        self.assertEqual(keys, [CARRIERS_KEY, CLOCK_KEY, CLAUSES_KEY, NEEDS_KEY, "needs/Requirements.sysml",
                                SHACK_KEY, MARKS_KEY])
        self.assertEqual(paths, [root / "docs/sysml" / key for key in keys])


class CatalogTests(Fixture):
    def test_tv271_marks_catalog_is_read(self):
        """TV-271 (TR-10, TR-19): the BuildProgress of each requirement (planned, partlyBuilt, built,
        with or without package names), the own code link and the links, and the cases with their
        targets and levels (`@WstxMarks::CaseLevel` included) are read."""
        self.assertEqual(self.catalog(), ENTRIES)
        named = edited(CLAUSES_KEY, "build = BuildProgress::built;", "build = WstxMarks::BuildProgress::built;")
        self.assertEqual(self.catalog(named)["CL-001-01"]["state"], "built")

    def test_tv291_each_entry_at_its_declaration_line_after_a_comment_of_several_lines(self):
        """TV-291 (TR-10): a comment of several lines above the declarations leaves each entry at
        the line of its declaration."""
        first = "    requirement <'CL-001-01'> 'Time held' {"
        model = edited(CLAUSES_KEY, first, "    doc /* The clauses of the clock,\n         on two more lines\n"
                                           "         of text. */\n" + first)
        lines = {identity: entry["line"] for identity, entry in self.catalog(model).items() if entry["file"] == CLAUSES_KEY}
        self.assertEqual(lines, {"CL-001-01": 8, "CL-001-02": 12, "CL-001-03": 18, "CL-001-04": 22,
                                 "TC-001-001": 26, "TC-001-002": 31})

    def test_tv272_each_fault_of_a_marks_state_is_refused(self):
        """TV-272 (TR-10, TR-19): a requirement without BuildStatus, with a state of the notes form
        or an unknown one, and a case that states a BuildStatus or a code link, or a level
        outside 1 to 4, are refused."""
        built = "@BuildStatus { build = BuildProgress::built; }"
        state = "Missing or invalid declared model state: CL-001-01"
        level = "@CaseLevel { level = 2; }"
        case = "VerificationCase states a BuildStatus or a code link: TC-001-001"
        for old, new, message in (
                (built, "", state),
                (built, "@BuildStatus { build = ImplementationStatus::implemented; }", state),
                (built, "@BuildStatus { build = BuildProgress::done; }", state),
                (built, built + " " + built, state),
                (level, level + " " + built, case),
                (level, level + ' @ImplementedIn { module = "server/src/clock/clock.rs"; }', case),
                (level, "@CaseLevel { level = 5; }", "Invalid case level: TC-001-001")):
            with self.subTest(new):
                self.refused(edited(CLAUSES_KEY, old, new), message)


class ClauseAndStatusTests(Fixture):
    def test_tv273_built_requirement_needs_a_case(self):
        """TV-273 (TR-11): a built requirement without a case is refused, `<ID> is built and has
        no case`; a partial or planned one without case is accepted."""
        root = marks_tree(self)
        models = root / "docs/sysml"
        self.assertEqual(tool.fault_lines(tool.clause_faults(tool.Model(models), tool.canonical_catalog(models, root))), [])
        model = edited(CLAUSES_KEY, "objective { verify 'CL-001-01'; }", "objective { verify 'CL-001-02'; }")
        model = edited(CLAUSES_KEY, "build = BuildProgress::partlyBuilt; }\n        @Impl", "build = BuildProgress::built; }\n        @Impl",
                       model)
        root = marks_tree(self, model)
        models = root / "docs/sysml"
        self.assertEqual(tool.fault_lines(tool.clause_faults(tool.Model(models), tool.canonical_catalog(models, root))),
                         [f"CL-001-01 is built and has no case: {CLAUSES_KEY}:5"])

    def test_tv274_status_counts_planned_partial_and_built(self):
        """TV-274 (TR-12): `status` prints each FR with the states of what it requires in the words
        of the marks form, then the counts of the FRs."""
        planned = edited(NEEDS_KEY, "build = BuildProgress::partlyBuilt;", "build = BuildProgress::planned;")
        planned = edited(CLAUSES_KEY, "requirement <'CL-001-03'> 'Ticks counted' {\n        subject ticker : Ticker;\n"
                         "        @BuildStatus { build = BuildProgress::partlyBuilt; }",
                         "requirement <'CL-001-03'> 'Ticks counted' {\n        subject ticker : Ticker;\n"
                         "        @BuildStatus { build = BuildProgress::planned; }", planned)
        cases = {"partial FR": (MARKS_MODEL, ["FR-001 partlyBuilt: requires 2, 1 built, 1 partlyBuilt, 0 planned",
                                              "1 FRs: 0 built, 1 partlyBuilt, 0 planned"]),
                 "planned FR": (planned, ["FR-001 planned: requires 2, 1 built, 0 partlyBuilt, 1 planned",
                                          "1 FRs: 0 built, 0 partlyBuilt, 1 planned"])}
        for name, (model, lines) in cases.items():
            with self.subTest(name):
                self.assertEqual(tool.status_lines(self.catalog(model), tool.MARKS_FORM), lines)


class CodeLinkTests(Fixture):
    def test_tv275_code_comes_from_the_requirement_its_subject_or_the_part_above(self):
        """TV-275 (TR-13): a requirement's own link wins; else its subject's part definition's or
        connection definition's; else that of the nearest part definition above the subject's
        definition through part usages, a `ref` usage not counting; a planned clause needs none."""
        links, faults, origins = self.links()
        self.assertEqual(faults, [])
        self.assertEqual(links, {"CL-001-01": ["server/src/clock/clock.rs"], "CL-001-02": ["server/src/clock/shown.rs"],
                                 "CL-001-03": ["server/src/clock/controller.rs"]})
        self.assertEqual(origins, {"CL-001-01": "Clock", "CL-001-03": "Controller"})
        link = '        @ImplementedIn { module = "server/src/clock/clock.rs"; }\n'
        connected = edited(SHACK_KEY, "        doc /* The control link. */\n",
                           "        doc /* The control link. */\n" + link)
        links, faults, origins = self.links(connected)
        self.assertEqual((faults, links["CL-001-04"], origins["CL-001-04"]), ([], ["server/src/clock/clock.rs"], "CatLink"))

    def test_tv276_each_fault_of_a_marks_code_link_is_refused(self):
        """TV-276 (TR-13): a link on an attribute definition, two candidates of the subject's
        definition and its supertype, two part definitions above at one level, and a delivered
        clause whose subject is held only by a `ref` usage are refused with their lines."""
        link = '@ImplementedIn { module = "server/src/clock/clock.rs"; }'
        cases = (
            (edited(CLOCK_KEY, "    attribute def Hold {", "    attribute def Hold {\n        " + link),
             [f"code link on attribute def Hold: {CLOCK_KEY}:15"]),
            (edited(CLOCK_KEY, "    part def Clock {", "    part def BaseClock { " + link + " }\n    part def Clock :> BaseClock {"),
             [f"CL-001-01 inherits two code links: Clock, BaseClock: {CLAUSES_KEY}:5"]),
            (edited(CLOCK_KEY, "    part def Spare;", "    part def Spare;\n    part def Holder {\n        " + link
                    + "\n        part second : Ticker;\n    }"),
             [f"CL-001-03 inherits two code links: Controller, Holder: {CLAUSES_KEY}:15"]),
            (edited(CLAUSES_KEY, "subject ticker : Ticker;", "subject ticker : Spare;"),
             [f"CL-001-03 is delivered and has no code link: {CLAUSES_KEY}:15"]),
        )
        for model, lines in cases:
            with self.subTest(lines[0]):
                self.assertEqual(self.links(model)[1], lines)

    def test_tv277_trace_listing_in_the_marks_form(self):
        """TV-277 (TR-23): the trace listing prints the BuildProgress words and the link of each
        requirement: `own`, `part` with the part or connection definition it comes from, or
        `none`."""
        link = '        @ImplementedIn { module = "server/src/clock/clock.rs"; }\n'
        root = marks_tree(self, edited(SHACK_KEY, "        doc /* The control link. */\n",
                                       "        doc /* The control link. */\n" + link))
        models = root / "docs/sysml"
        entries = tool.canonical_catalog(models, root)
        tests = tool.case_tests(root)
        for identity, entry in entries.items():
            if entry["kind"] == "verification":
                entry["tests"] = tests.get(identity, [])
        origins = {}
        tool.code_links(tool.Model(models), entries, origins)
        self.assertEqual(tool.trace_lines(entries, origins, root), [
            "FR-001 partlyBuilt requires CL-001-01,CL-001-03 assumes - cases - link none",
            "CL-001-01 built requires - assumes - cases TC-001-001 link part Clock",
            "CL-001-02 partlyBuilt requires - assumes CL-001-01 cases TC-001-002 link own shown.rs",
            "CL-001-03 partlyBuilt requires - assumes - cases - link part Controller",
            "CL-001-04 planned requires - assumes - cases - link part CatLink",
            "TC-001-001 level 2 verifies CL-001-01 tests rust held",
            "TC-001-002 level 1 verifies CL-001-02 tests -",
        ])

    def test_tv278_tags_against_the_marks_catalog(self):
        """TV-278 (TR-14): a tag naming a case of the marks model is accepted; a tag naming a case
        it does not declare is refused with its line."""
        root = marks_tree(self, code={**MARKS_CODE, "server/tests/other.rs":
                                      "// Proves: TC-001-002-E\n#[test]\nfn shown() {}\n\n// Proves: TC-001-009\n#[test]\nfn none() {}\n"})
        entries = tool.canonical_catalog(root / "docs/sysml", root)
        self.assertEqual(tool.tag_faults(entries, root),
                         ["Proves tag names an undeclared case: TC-001-009: server/tests/other.rs:5"])


class ValueTests(Fixture):
    def faults(self, model=None, code=None) -> list[str]:
        root = marks_tree(self, model, code)
        models = root / "docs/sysml"
        model = tool.Model(models)
        entries = tool.canonical_catalog(models, root)
        links, _faults = tool.code_links(model, entries)
        return tool.fault_lines(tool.value_faults(model, entries, links, root))

    def test_tv279_values_against_the_code_in_the_marks_form(self):
        """TV-279 (TR-16): an attribute value equal to its code is accepted, an unequal one is
        refused; an element stating `BuildProgress::partlyBuilt`, or whose definition states `planned`,
        is a known difference; one stating `built` is not."""
        unequal = {**MARKS_CODE, "server/src/clock/controller.rs": "pub struct Hold;\n\npub const HOLD_SECONDS: u64 = 3;\n"}
        line = f"Model and code differ: WsjtRustClock::Hold::holdSeconds: model 2, code 3: {CLOCK_KEY}:15"
        value = "        attribute holdSeconds : Integer = 2;"
        cases = {
            "equal": (MARKS_MODEL, MARKS_CODE, []),
            "unequal": (MARKS_MODEL, unequal, [line]),
            "element partial": (edited(CLOCK_KEY, value, value[:-1] + " { @BuildStatus { build = BuildProgress::partlyBuilt; } }"),
                                unequal, []),
            "definition planned": (edited(CLOCK_KEY, "    attribute def Hold {",
                                          "    attribute def Hold { @BuildStatus { build = BuildProgress::planned; }"), unequal, []),
            "element built": (edited(CLOCK_KEY, value, value[:-1] + " { @BuildStatus { build = BuildProgress::built; } }"),
                              unequal, [line]),
        }
        for name, (model, code, lines) in cases.items():
            with self.subTest(name):
                self.assertEqual(self.faults(model, code), lines)


class MarkerTests(Fixture):
    def test_tv280_markers_of_the_marks_package(self):
        """TV-280 (TR-20): `markers` lists the `WstxMarks` kinds but BuildStatus, ImplementedIn and
        CaseLevel, by key and line, then the counts; those three are refused as kinds."""
        model = edited(CLOCK_KEY, "    part def Ticker;", '    part def Ticker {\n        @LeftOpen { what = "the rate"; }\n'
                                                         '        @WstxMarks::FollowsSource { reference = "WSJT-X"; }\n'
                                                         "        @Debugging;\n    }")
        root = marks_tree(self, model)
        self.assertEqual(self.run_main(root, "markers"), (0, (
            f"{CLOCK_KEY}:13: LeftOpen: the rate\n{CLOCK_KEY}:14: FollowsSource: WSJT-X\n{CLOCK_KEY}:15: Debugging:\n"
            "3 markers: 1 Debugging, 0 DesignGoal, 1 FollowsSource, 1 LeftOpen\n"), ""))
        for kind in ("BuildStatus", "ImplementedIn", "CaseLevel"):
            with self.subTest(kind):
                self.assertEqual(self.run_main(root, "markers", kind), (2, "", f"SysML check failed: Unknown marker kind: {kind}\n"))


class LinkTests(Fixture):
    def faults(self, model=None) -> list[str]:
        root = marks_tree(self, model)
        return tool.fault_lines(tool.link_faults(tool.requirement_links(root / "docs/sysml"), tool.MARKS_FORM))

    def test_tv281_unbound_link_of_one_subject_type_is_accepted(self):
        """TV-281 (TR-25): a `require` or `assume` without `in :>>` to a requirement whose subject
        has the requirer's subject type is accepted, beside links that bind their subject."""
        required = edited(CLAUSES_KEY, "        assume 'CL-001-01';", "        require 'CL-001-01';")
        for name, model in {"assume": MARKS_MODEL, "require": required}.items():
            with self.subTest(name):
                self.assertEqual(self.faults(model), [])

    def test_tv282_each_fault_of_a_marks_link_is_refused(self):
        """TV-282 (TR-25): an unbound link to a requirement of another subject type, or to one with
        an `in ref`, a link naming no requirement, a link to a DesignGoal but for a need's `require` and a circle of `require`
        are refused with their lines."""
        cases = (
            (edited(CLAUSES_KEY, "        assume 'CL-001-01';", "        assume 'CL-001-03';"),
             [f"CL-001-02 assume CL-001-03: unbound ticker: {CLAUSES_KEY}:13"]),
            (edited(CLAUSES_KEY, "        subject clock : Clock;\n        @BuildStatus { build = BuildProgress::built; }",
                    "        subject clock : Clock;\n        in ref other : Clock;\n"
                    "        @BuildStatus { build = BuildProgress::built; }"),
             [f"CL-001-02 assume CL-001-01: unbound clock, other: {CLAUSES_KEY}:14",
              f"FR-001 require CL-001-01: unbound other: {NEEDS_KEY}:7"]),
            (edited(CLAUSES_KEY, "        assume 'CL-001-01';", "        assume 'CL-001-09';"),
             [f"CL-001-02 assume CL-001-09: names no requirement: {CLAUSES_KEY}:13"]),
            (edited(CLAUSES_KEY, "        @BuildStatus { build = BuildProgress::built; }",
                    "        @BuildStatus { build = BuildProgress::built; }\n        @DesignGoal;"),
             [f"CL-001-02 assume CL-001-01: a DesignGoal: {CLAUSES_KEY}:14"]),
            (edited(CLAUSES_KEY, "        @BuildStatus { build = BuildProgress::built; }",
                    "        @BuildStatus { build = BuildProgress::built; }\n        require 'CL-001-02';",
                    edited(CLAUSES_KEY, "        assume 'CL-001-01';", "        require 'CL-001-01';")),
             [f"require in a circle: CL-001-01 requires CL-001-02 requires CL-001-01: {CLAUSES_KEY}:5"]),
        )
        for model, lines in cases:
            with self.subTest(lines[0]):
                self.assertEqual(self.faults(model), lines)


class CarrierTests(Fixture):
    def faults(self, model=None) -> list[str]:
        root = marks_tree(self, model)
        return tool.fault_lines(tool.carrier_faults(tool.Model(root / "docs/sysml")))

    def test_tv283_carriers_of_the_form_are_accepted(self):
        """TV-283 (TR-28): the root's connections typed by their own definitions, each redefining
        the ends of its ConnectionCarrier: a direct specialization (ReportLink of UDP) and one of
        an abstract ConnectionCarrier that CAT and FlexRadioAPI specialize too (CatLink of
        RadioControlCarrier); a definition that specializes CAT, whose port ends are inherited,
        one written with `specializes` and a qualified name, one that also specializes a
        connection definition without port ends, and a connection inside the shack without type
        are accepted."""
        self.assertEqual(self.faults(), [])
        cases = (
            edited(SHACK_KEY, "    connection def CatLink :> RadioControlCarrier {",
                   "    connection def CatLink :> CAT {"),
            edited(SHACK_KEY, "    connection def ReportLink :> UDP {",
                   "    connection def ReportLink specializes WsjtRustCarriers::UDP {"),
            edited(SHACK_KEY, "    connection def ReportLink :> UDP {",
                   "    connection def Plain { end a; end b; }\n    connection def ReportLink :> Plain, UDP {"),
        )
        for model in cases:
            with self.subTest(model[SHACK_KEY].splitlines()[17:23]):
                self.assertEqual(self.faults(model), [])

    def test_tv284_each_fault_of_a_carrier_is_refused(self):
        """TV-284 (TR-28): a connection of the root without type or typed by a part definition;
        one typed by a ConnectionCarrier directly, one that declares port ends (UDP) and one that
        specializes another (CAT), and by a definition that redefines no end of its carrier, so
        is a kind of it; one typed by a connection definition that specializes no connection
        definition, only one without port ends, or two ConnectionCarriers; a connection inside
        the shack typed by a connection's own definition or by a ConnectionCarrier; and a part,
        an item and a port typed by a ConnectionCarrier or a connection's own definition are
        refused with their lines."""
        reports = f"reports : ReportLink: {SHACK_KEY}:9"
        none = "connection of the root typed by a connection definition that specializes no ConnectionCarrier: "
        direct = "connection of the root typed by a ConnectionCarrier: "
        ends = "        end controller :>> shackSide;\n        end radio :>> farSide;\n"
        cases = (
            (edited(SHACK_KEY, "connection reports : ReportLink connect", "connection reports connect"),
             [f"connection of the root typed by no connection definition: reports: {SHACK_KEY}:9"]),
            (edited(SHACK_KEY, "connection reports : ReportLink connect", "connection reports : Radio connect"),
             [f"connection of the root typed by no connection definition: reports: {SHACK_KEY}:9"]),
            (edited(SHACK_KEY, "connection reports : ReportLink connect", "connection reports : UDP connect"),
             [f"{direct}reports : UDP: {SHACK_KEY}:9"]),
            (edited(SHACK_KEY, "connection cat : CatLink connect", "connection cat : WsjtRustCarriers::CAT connect"),
             [f"{direct}cat : CAT: {SHACK_KEY}:8"]),
            (edited(SHACK_KEY, ends, "        doc /* No end of its own. */\n        doc /* None. */\n"),
             [f"{direct}cat : CatLink: {SHACK_KEY}:8"]),
            (edited(SHACK_KEY, "    connection def ReportLink :> UDP {", "    connection def ReportLink {"),
             [none + reports]),
            (edited(SHACK_KEY, "    connection def ReportLink :> UDP {",
                    "    connection def Plain { end a; end b; }\n    connection def ReportLink :> Plain {"),
             [none + reports]),
            (edited(SHACK_KEY, "    connection def ReportLink :> UDP {", "    connection def ReportLink :> UDP, CAT {"),
             ["connection of the root typed by a connection definition that specializes 2 ConnectionCarriers: "
              f"reports : ReportLink (UDP, CAT): {SHACK_KEY}:9"]),
            (edited(SHACK_KEY, "connection tick connect", "connection tick : ReportLink connect"),
             [f"carrier below the root: tick : ReportLink: {SHACK_KEY}:14"]),
            (edited(SHACK_KEY, "connection tick connect", "connection tick : WsjtRustCarriers::UDP connect"),
             [f"carrier below the root: tick : UDP: {SHACK_KEY}:14"]),
            (edited(SHACK_KEY, "        part reporter : Reporter;\n",
                    "        part reporter : Reporter;\n        part wire : WsjtRustCarriers::UDP;\n"),
             [f"part typed by a carrier type: wire : UDP: {SHACK_KEY}:8"]),
            (edited(SHACK_KEY, "        part reporter : Reporter;\n",
                    "        part reporter : Reporter;\n        port wire : WsjtRustCarriers::UDP;\n"),
             [f"port typed by a carrier type: wire : UDP: {SHACK_KEY}:8"]),
            (edited(SHACK_KEY, "        part controller : Controller;\n",
                    "        part controller : Controller;\n        item frame : CatLink;\n"),
             [f"item typed by a carrier type: frame : CatLink: {SHACK_KEY}:14"]),
        )
        for model, lines in cases:
            with self.subTest(lines[0]):
                self.assertEqual(self.faults(model), lines)


class OntologyTests(Fixture):
    def faults(self, ontology) -> list[str]:
        root = marks_tree(self, ontology=ontology)
        return tool.fault_lines(tool.ontology_faults(root / "docs/sysml"))

    def test_tv285_ontology_of_the_form_is_accepted(self):
        """TV-285 (TR-29): an ontology of terms with every field, string and list fields, members
        that name other terms and a `replaces` that names a word, is accepted."""
        self.assertEqual(self.faults(ONTOLOGY), [])

    def test_tv286_each_fault_of_the_ontology_is_refused(self):
        """TV-286 (TR-29): a missing file, a text that is no YAML or no mapping, a term twice, an
        entry that is no mapping, an unknown field, a field twice, a group outside thing, value
        and act, an entry without group or `is`, a text field that is no string, a list field
        that is no list of strings, a member naming no term or its own entry, and a circle of
        `specializes` or `has` are refused with their lines."""
        key = "ontology.yaml"
        counter = "Counter:\n  group: act\n  is: \"Counting.\"\n"
        cases = (
            (None, [f"ontology missing: {key}"]),
            ("Clock: [\n", [f"ontology not readable: expected the node content, but found '<stream end>': {key}:2"]),
            ("- Clock\n", [f"ontology is no mapping: {key}:1"]),
            (ONTOLOGY + "Clock:\n  group: thing\n  is: \"Twice.\"\n", [f"term stated twice: Clock: {key}:19"]),
            (ONTOLOGY + "Tick: thing\n", [f"entry is no mapping: Tick: {key}:19"]),
            (ONTOLOGY.replace("  source: ours\n", "  source: ours\n  kind: part\n"), [f"unknown field: Clock: kind: {key}:10"]),
            (ONTOLOGY.replace("  source: ours\n", "  source: ours\n  is: \"Again.\"\n"), [f"field stated twice: Clock: is: {key}:10"]),
            (ONTOLOGY.replace("  group: act\n", "  group: deed\n"), [f"group is not thing, value or act: Counter: deed: {key}:17"]),
            (ONTOLOGY.replace("  group: act\n", ""), [f"entry without group: Counter: {key}:16"]),
            (ONTOLOGY.replace("  is: \"Counting.\"\n", ""), [f"entry without is: Counter: {key}:16"]),
            (ONTOLOGY.replace("  also: tick\n", "  also: [tick]\n"), [f"field is no string: Ticker: also: {key}:15"]),
            (ONTOLOGY.replace("  source: ours\n", "  source: 3\n"), [f"field is no string: Clock: source: {key}:9"]),
            (ONTOLOGY.replace("  not: [Ticker]\n", "  not: Ticker\n"), [f"field is no list of strings: Clock: not: {key}:7"]),
            (ONTOLOGY.replace("  not: [Ticker]\n", "  not: [Ticker, 3]\n"), [f"field is no list of strings: Clock: not: {key}:7"]),
            (ONTOLOGY.replace("  not: [Ticker]\n", "  not: [Tick]\n"), [f"names no term: Clock: not: Tick: {key}:7"]),
            (ONTOLOGY.replace("  has: [Ticker]\n", "  has: [Clock]\n"), [f"names its own entry: Clock: has: {key}:8"]),
            (ONTOLOGY.replace(counter, counter.replace("  is:", "  specializes: [Ticker]\n  is:")),
             [f"specializes in a circle: Ticker specializes Counter specializes Ticker: {key}:10"]),
            (ONTOLOGY.replace("  specializes: [Counter]\n", "  specializes: [Counter]\n  has: [Clock]\n"),
             [f"has in a circle: Clock has Ticker has Clock: {key}:2"]),
        )
        for ontology, lines in cases:
            with self.subTest(lines[0]):
                self.assertEqual(self.faults(ontology), lines)

    def test_tv287_check_adds_carriers_and_ontology_in_the_marks_form_only(self):
        """TV-287 (TR-28, TR-29): the rules of the model text that `check` adds hold the carrier
        and ontology faults of a model of the marks form, and none of a model of the notes form."""
        model = edited(SHACK_KEY, "connection reports : ReportLink connect", "connection reports connect")
        root = marks_tree(self, model, ontology="- Clock\n")
        models = root / "docs/sysml"
        faults = tool.model_faults(tool.Model(models), tool.canonical_catalog(models, root), models)
        self.assertEqual([line for line in tool.fault_lines(faults) if line.startswith(("connection", "ontology"))],
                         ["connection of the root typed by no connection definition: reports: shack/Shack.sysml:9",
                          "ontology is no mapping: ontology.yaml:1"])
        notes = {key: text.replace("WstxMarks", "WstxModelBindings").replace("BuildProgress::", "ImplementationStatus::").replace("partlyBuilt", "partial")
                 .replace("planned", "target").replace("built", "implemented") for key, text in model.items()}
        root = marks_tree(self, notes, ontology="- Clock\n")
        models = root / "docs/sysml"
        faults = tool.model_faults(tool.Model(models), tool.canonical_catalog(models, root), models)
        self.assertEqual([fault for fault in faults if fault[0] in ("TR-28", "TR-29")], [])


PILOT_PASS = "OMG Pilot 0.62.0 syntax/name/semantic validation passed; behavior not executed.\n"


class OnePassTests(Fixture):
    def run_check(self, root: Path, pilot: tool.subprocess.CompletedProcess, *argv) -> tuple[int, str, str]:
        """`argv` on the tree `root` with the Pilot answering `pilot`, no oracle file and no git
        history: (exit code, stdout, stderr)."""
        output, errors = io.StringIO(), io.StringIO()
        with mock.patch.object(tool, "ROOT", root), mock.patch.object(tool, "MODELS", root / "docs/sysml"), \
                mock.patch.object(tool, "FSD", root / "docs/FSD.md"), \
                mock.patch.object(tool, "ORACLE", root / "tools/sysml/architecture-oracle.json"), \
                mock.patch.object(tool, "validate", return_value=pilot), \
                mock.patch.object(tool, "history_faults", return_value=([], 0, 0)), \
                mock.patch.object(tool, "identity_history", return_value=(set(), set())), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
            status = tool.main(list(argv))
        return status, output.getvalue(), errors.getvalue()

    def test_tv290_every_fault_of_a_run_in_one_pass(self):
        """TV-290 (TR-02, TR-09, TR-14, TR-28): a tag naming an undeclared case stops neither
        `traces` nor `check`: `traces` prints it beside a code-link fault, `check` beside the
        oracle's difference and the faults of the model text (carrier, dead definitions), or
        beside `Semantic validation failed` after the Pilot's lines when the Pilot refuses;
        each exits 2 with the count of all."""
        model = edited(SHACK_KEY, "connection reports : ReportLink connect", "connection reports connect")
        model = edited(CLOCK_KEY, '        @ImplementedIn { module = "server/src/clock/clock.rs"; }\n', "", model)
        code = {**MARKS_CODE, "server/tests/other.rs": "// Proves: TC-001-009\n#[test]\nfn none() {}\n"}
        root = marks_tree(self, model, code)
        tag = "Proves tag names an undeclared case: TC-001-009: server/tests/other.rs:1"
        link = f"CL-001-01 is delivered and has no code link: {CLAUSES_KEY}:5"
        carrier = f"connection of the root typed by no connection definition: reports: {SHACK_KEY}:9"
        dead = [f"definition named nowhere: Hold: {CLOCK_KEY}:13", f"definition named nowhere: ShackEnvironment: {SHACK_KEY}:4"]
        oracle = f"Architecture integrity: Architecture oracle unavailable: {root / 'tools/sysml/architecture-oracle.json'}"
        passed = tool.subprocess.CompletedProcess([], 0, PILOT_PASS, "")
        refused = tool.subprocess.CompletedProcess([], 1, "x.sysml:1: ERROR Couldn't resolve reference\n", "")
        code, output, errors = self.run_check(root, passed, "traces")
        self.assertEqual((code, errors.splitlines()[-1]), (2, "SysML check failed: 2 faults"), errors)
        self.assertEqual(output.splitlines(), [link, tag])
        code, output, errors = self.run_check(root, passed, "check")
        self.assertEqual((code, errors.splitlines()[-1]), (2, "SysML check failed: 6 faults"), output)
        self.assertEqual(output.splitlines(), [PILOT_PASS.strip(), oracle, link, tag, *dead, carrier])
        code, output, errors = self.run_check(root, refused, "check")
        self.assertEqual((code, errors.splitlines()[-1]), (2, "SysML check failed: 6 faults"), output)
        self.assertEqual(output.splitlines(), ["x.sysml:1: ERROR Couldn't resolve reference",
                                               "Semantic validation failed", link, tag, *dead, carrier])


if __name__ == "__main__":
    unittest.main()
