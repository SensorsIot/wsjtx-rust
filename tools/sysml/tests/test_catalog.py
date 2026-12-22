"""TR-10: the catalog reads every FR, clause and case and refuses the first fault; TR-20: the
BuildStatus and code links it reads; TR-19: the CaseLevel of a case.

Isolated fixtures in a temporary folder; every entry and message is written by hand from the
fixture lines below. `MODEL`, `CODE` and `make_tree` serve the other rule tests too.
"""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("catalog_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

REQUIREMENTS_KEY = "needs/Requirements.sysml"
CLOCK_KEY = "clock/Clock.sysml"
MODEL = {
    REQUIREMENTS_KEY: """package WstxRequirements {
    private import WstxModelBindings::*;
    requirement <'FR-001'> 'Station time kept' {
        subject shack : Shack;
        @BuildStatus { build = ImplementationStatus::partial; }
        require WsjtRustClockPart::'CL-001-01' { in :>> clock = shack.clock; }
        assume WsjtRustClockPart::'CL-001-02' { in :>> clock = shack.clock; }
    }
}
""",
    CLOCK_KEY: """package WsjtRustClockPart {
    private import WstxModelBindings::*;
    part def Clock {
        @ImplementedIn { module = "server/src/clock/clock.rs"; }
    }
    requirement <'CL-001-01'> 'Time follows the stations heard' {
        subject clock : Clock;
        doc /* The clock MUST follow the stations heard. */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }
    requirement <'CL-001-02'> 'Offset shown' {
        subject clock : Clock;
        @BuildStatus { build = ImplementationStatus::target; }
        @ImplementedIn { module = "server/src/clock/offset.rs"; }
    }
    verification <'TC-001-001'> 'A station\\'s offset followed' {
        subject clock : Clock;
        objective { verify 'CL-001-01'; }
        @CaseLevel { level = 2; }
    }
    verification <'TC-001-002'>
        'Time kept for the shack' {
        subject clock : Clock;
        objective { verify 'CL-001-01'; verify WstxRequirements::'FR-001'; }
        @CaseLevel { level = 4; }
    }
}
""",
}
CODE = {"server/src/clock/clock.rs": "pub fn follow() {}\n", "server/src/clock/offset.rs": "pub fn offset() {}\n"}
ENTRIES = {
    "FR-001": {"kind": "requirement", "file": REQUIREMENTS_KEY, "line": 3, "state": "partial", "own": [],
               "requires": ["CL-001-01"], "assumes": ["CL-001-02"], "cases": ["TC-001-002"]},
    "CL-001-01": {"kind": "requirement", "file": CLOCK_KEY, "line": 6, "state": "implemented", "own": [],
                  "requires": [], "assumes": [], "cases": ["TC-001-001", "TC-001-002"]},
    "CL-001-02": {"kind": "requirement", "file": CLOCK_KEY, "line": 11, "state": "target",
                  "own": ["server/src/clock/offset.rs"], "requires": [], "assumes": [], "cases": []},
    "TC-001-001": {"kind": "verification", "file": CLOCK_KEY, "line": 16, "refs": ["CL-001-01"], "level": 2},
    "TC-001-002": {"kind": "verification", "file": CLOCK_KEY, "line": 21, "refs": ["CL-001-01", "FR-001"], "level": 4},
}


def make_tree(test: unittest.TestCase, model=None, code=None) -> Path:
    """A temporary root with `model` below `docs/sysml` and `code` beside it, removed after `test`."""
    temporary = tempfile.TemporaryDirectory()
    test.addCleanup(temporary.cleanup)
    root = Path(temporary.name)
    for key, text in (model or MODEL).items():
        write(root / "docs/sysml" / key, text)
    for key, text in (code or CODE).items():
        write(root / key, text)
    return root


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


class CatalogTests(unittest.TestCase):
    def catalog(self, clock: str):
        root = make_tree(self, {**MODEL, CLOCK_KEY: clock})
        return tool.canonical_catalog(root / "docs/sysml", root)

    def refused(self, old: str, new: str, message: str):
        self.assertIn(old, MODEL[CLOCK_KEY])
        with self.assertRaises(ValueError) as raised:
            self.catalog(MODEL[CLOCK_KEY].replace(old, new, 1))
        self.assertEqual(str(raised.exception), message)

    def test_forms_are_read_into_the_catalog(self):
        """TV-094 (TR-10): the FR with its require and assume, the clauses with their states and
        own link, and the cases with their targets and levels are read; a title may hold an
        escaped quote and stand on the next line."""
        self.assertEqual(self.catalog(MODEL[CLOCK_KEY]), ENTRIES)

    def test_duplicate_identity_is_refused(self):
        """TV-095 (TR-10): an identity declared twice is refused."""
        self.refused("<'TC-001-002'>", "<'TC-001-001'>", "Duplicate canonical identity: TC-001-001")

    def test_wrong_kind_is_refused(self):
        """TV-096 (TR-10): a clause declared as a verification and a case declared as a requirement are refused."""
        self.refused("requirement <'CL-001-02'>", "verification <'CL-001-02'>", "Wrong canonical identity kind: CL-001-02")
        self.refused("verification <'TC-001-001'>", "requirement <'TC-001-001'>", "Wrong canonical identity kind: TC-001-001")

    def test_unreadable_form_is_refused(self):
        """TV-097 (TR-10): a definition, a typed declaration and a quoted name with an identity are refused."""
        for new in ("requirement def <'CL-001-02'> 'Offset shown' {", "requirement <'CL-001-02'> 'Offset shown' : Base {",
                    "requirement 'CL-001-02' {"):
            with self.subTest(new):
                self.refused("requirement <'CL-001-02'> 'Offset shown' {", new,
                             f"Unreadable canonical declaration: CL-001-02: {CLOCK_KEY}")

    def test_case_without_a_declared_requirement_to_verify_is_refused(self):
        """TV-098 (TR-10): a case that verifies an undeclared requirement, a case, or nothing is refused."""
        for new in ("objective { verify 'CL-001-09'; }", "objective { verify 'TC-001-002'; }", "objective { }"):
            with self.subTest(new):
                self.refused("objective { verify 'CL-001-01'; }", new, "Undefined or absent verification target: TC-001-001")


class StatedTests(unittest.TestCase):
    def catalog(self, clock: str):
        root = make_tree(self, {**MODEL, CLOCK_KEY: clock})
        return tool.canonical_catalog(root / "docs/sysml", root)

    def test_states_and_bindings_are_read_once_each(self):
        """TV-102 (TR-20): a state with package names and a code link of joined literals naming
        two modules are read."""
        clock = MODEL[CLOCK_KEY].replace("build = ImplementationStatus::implemented;",
                                         "build = WstxModelBindings::ImplementationStatus::implemented;")
        clock = clock.replace('module = "server/src/clock/offset.rs";',
                              'module = "server/src/clock/" + "offset.rs; server/src/clock/clock.rs";')
        entries = self.catalog(clock)
        self.assertEqual(entries["CL-001-01"]["state"], "implemented")
        self.assertEqual(entries["CL-001-02"]["own"], ["server/src/clock/offset.rs", "server/src/clock/clock.rs"])

    def test_each_fault_of_a_state_or_binding_is_refused(self):
        """TV-103 (TR-20): a missing, unknown, repeated or unread BuildStatus, a repeated, unread
        or missing code link, and a case that states either are refused."""
        status = "@BuildStatus { build = ImplementationStatus::implemented; }"
        link = '@ImplementedIn { module = "server/src/clock/offset.rs"; }'
        state = "Missing or invalid declared model state: CL-001-01"
        cases = (
            (status, "", state),
            (status, "@BuildStatus { build = ImplementationStatus::done; }", state),
            (status, status + " " + status, state),
            (status, "metadata BuildStatus { build = ImplementationStatus::implemented; }", state),
            (status, "@BuildStatus { state = ImplementationStatus::implemented; }", state),
            (link, link + " " + link, "Invalid implementation metadata: CL-001-02"),
            (link, "@ImplementedIn { module = 3; }", f"Invalid implementation metadata: {CLOCK_KEY}"),
            (link, '@ImplementedIn { path = "server/src/clock/offset.rs"; }', f"Invalid implementation metadata: {CLOCK_KEY}"),
            (link, '@ImplementedIn { module = "server/src/clock/missing.rs"; }',
             f"Missing or out-of-scope implementation/test binding: {CLOCK_KEY}: server/src/clock/missing.rs"),
            ("@CaseLevel { level = 2; }", "@CaseLevel { level = 2; } " + status,
             "VerificationCase states a BuildStatus or a code link: TC-001-001"),
            ("@CaseLevel { level = 2; }", "@CaseLevel { level = 2; } " + link,
             "VerificationCase states a BuildStatus or a code link: TC-001-001"),
        )
        for old, new, message in cases:
            with self.subTest(new):
                self.assertIn(old, MODEL[CLOCK_KEY])
                with self.assertRaises(ValueError) as raised:
                    self.catalog(MODEL[CLOCK_KEY].replace(old, new, 1))
                self.assertEqual(str(raised.exception), message)

    def test_tv293_binding_below_each_source_root(self):
        """TV-293 (TR-20): a code link to a file below each source root, `crates/` included, is
        read; one to a file outside them is refused."""
        link = 'module = "server/src/clock/offset.rs";'
        for path in ("client/clock.js", "crates/clock/src/lib.rs", "server/src/clock/offset.rs", "tests/clock.rs"):
            with self.subTest(path):
                root = make_tree(self, {**MODEL, CLOCK_KEY: MODEL[CLOCK_KEY].replace(link, f'module = "{path}";')},
                                 {**CODE, path: "pub fn offset() {}\n"})
                self.assertEqual(tool.canonical_catalog(root / "docs/sysml", root)["CL-001-02"]["own"], [path])
        root = make_tree(self, {**MODEL, CLOCK_KEY: MODEL[CLOCK_KEY].replace(link, 'module = "tools/clock.rs";')},
                         {**CODE, "tools/clock.rs": "pub fn offset() {}\n"})
        with self.assertRaises(ValueError) as raised:
            tool.canonical_catalog(root / "docs/sysml", root)
        self.assertEqual(str(raised.exception),
                         f"Binding outside declared source inputs: {CLOCK_KEY}: tools/clock.rs; "
                         "update HOW input coverage before admitting a new root")


class LevelTests(unittest.TestCase):
    def catalog(self, clock: str):
        root = make_tree(self, {**MODEL, CLOCK_KEY: clock})
        return tool.canonical_catalog(root / "docs/sysml", root)

    def test_levels_of_a_case_are_read(self):
        """TV-123 (TR-19): each level 1 to 4 of a case is read, with or without package names;
        a verification definition may state one."""
        for level in range(1, 5):
            for written in (f"@CaseLevel {{ level = {level}; }}", f"@WstxCaseLevel::CaseLevel {{ level = {level}; }}"):
                with self.subTest(written):
                    clock = MODEL[CLOCK_KEY].replace("@CaseLevel { level = 2; }", written)
                    clock = clock.replace("}\n}\n", "}\n    verification def Timed { @CaseLevel { level = 1; } }\n}\n")
                    self.assertEqual(self.catalog(clock)["TC-001-001"]["level"], level)

    def test_each_fault_of_a_level_is_refused(self):
        """TV-124 (TR-19): a case without level or with two, a level outside 1 to 4 or of another
        form, and a level on a requirement or a part definition are refused."""
        level = "@CaseLevel { level = 2; }"
        case = "Invalid case level: TC-001-001"
        cases = (
            (level, "", case),
            (level, level + " " + level, case),
            (level, "@CaseLevel { level = 0; }", case),
            (level, "@CaseLevel { level = 5; }", case),
            (level, "@CaseLevel { level = two; }", case),
            (level, "@CaseLevel { cost = 2; }", case),
            (level, "metadata CaseLevel { level = 2; }", case),
            ("subject clock : Clock;\n        doc", "subject clock : Clock;\n        " + level + "\n        doc",
             "Invalid case level: CL-001-01"),
            ("part def Clock {", "part def Clock {\n        " + level, f"Invalid case level: Clock: {CLOCK_KEY}"),
        )
        for old, new, message in cases:
            with self.subTest(new):
                self.assertIn(old, MODEL[CLOCK_KEY])
                with self.assertRaises(ValueError) as raised:
                    self.catalog(MODEL[CLOCK_KEY].replace(old, new, 1))
                self.assertEqual(str(raised.exception), message)


if __name__ == "__main__":
    unittest.main()
