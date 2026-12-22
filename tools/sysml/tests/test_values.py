"""TR-16: model values, names and variables against the code, on a temporary root with model
and code files.

The accepted fixture finds each value one way (V1): its constant `D::F`, `d::F` or module
`F`, a JavaScript `D.F`; a literal, wire name, command field or variable. A constant found
unequal is refused, so is a name found twice in one code; an element its code does not hold
is not compared. Expected lines are written by hand: message, file key and line.
"""
import importlib.util
from pathlib import Path
import tempfile
import unittest

TOOL = Path(__file__).resolve().parents[2] / "sysml.py"
spec = importlib.util.spec_from_file_location("values_tool", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

KEY = "clock/StationClock.sysml"
CLOCK = "docs/sysml/" + KEY
AIR = "server/src/clock/air.rs"
CHECK = "server/src/clock/check.rs"
SHARED = "server/src/shared/clock_values.rs"
AIR_CLOCK = """pub struct AirClock {
    votes: Vec<i64>,
}

impl AirClock {
    pub const MAX_AGE_SECONDS: u64 = 60;
    pub const WINDOW_SECONDS: u64 = 2 * 60;
}
"""
WARNING_RULE = """pub mod warning_rule {
    pub const MAX_OFFSET_MS: i64 = 400;
}
"""
FILES = {
    "docs/sysml/clock/Clock.sysml": """package WsjtRustClockPart {
    part def ClockService {
        @ImplementedIn {
            module = "server/src/clock/air.rs; server/src/clock/check.rs; client/src/clock/clock.js";
        }
    }
}
""",
    CLOCK: """package WsjtRustStationClock {
    private import ScalarValues::*;
    private import WsjtRustClockPart::ClockService;

    requirement <'CL-043-01'> 'Station time' {
        subject clock : ClockService;
        doc /* The clock holds station time as the PC clock plus its correction (TimeBase). */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def TimeBase {
        attribute startCorrectionMs : Integer = 0;
    }

    requirement <'CL-043-02'> 'Restart after a step' {
        subject clock : ClockService;
        doc /* The clock restarts its correction after a step of the PC clock (StepRule). */
        @BuildStatus { build = ImplementationStatus::implemented; }
    }

    attribute def StepRule {
        attribute restartMs : Integer = 3000;
    }

    attribute def AirClock {
        attribute maxAgeSeconds : Integer = 60;
        attribute windowSeconds : Integer = 120;
    }

    attribute def Correction {
        attribute maxAgeSeconds : Integer = 90;
        attribute slewRate : Real = 200.0;
        attribute gain : Real = 0.33;
        attribute holdSeconds : Integer = 2;
        attribute maxStepMs : Integer = 50 * 2;
    }

    attribute def TimeServerCheck {
        doc /* The environment variable WSJT_RUST_SNTP_SERVERS gives another list of servers. */
        attribute maxOffsetMs : Integer = 500;
    }

    attribute def WarningRule {
        attribute maxOffsetMs : Integer = 400;
    }

    attribute def ClockDisplay {
        attribute refreshMs : Integer = 250;
    }

    attribute def Drift {
        attribute limitMs : Integer = 7;
    }

    verification <'TC-043-001'> 'Station time held' {
        subject clock : ClockService;
        objective { verify 'CL-043-01'; }
        @CaseLevel { level = 2; }
    }

    verification <'TC-043-002'> 'Correction restarted' {
        subject clock : ClockService;
        objective { verify 'CL-043-02'; }
        @CaseLevel { level = 2; }
    }
}
""",
    "docs/sysml/web/StationTime.sysml": """package WsjtRustStationTime {
    requirement <'CL-044-01'> 'Drift bounded' {
        doc /* The station time stays within WsjtRustStationClock::Drift. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
""",
    "docs/sysml/web/StationLink.sysml": """package WstxStationLink {
    private import ScalarValues::*;

    attribute def WireNames {
        doc /* The control interfaces: WstxTransmitControl. */
    }

    item def Heartbeat {
        attribute 'type' : String = "heartbeat";
        attribute sentAt : Integer;
        attribute qsoID : Integer;
    }
}
""",
    "docs/sysml/tx/TransmitControl.sysml": """package WstxTransmitControl {
    private import ScalarValues::*;

    item def HoldTx {
        attribute holdSlot : Boolean = false;
        attribute treat73AsCQ : Boolean = false;
    }
}
""",
    AIR: """use std::time::Duration;

""" + AIR_CLOCK + """
pub enum Correction {
    Hold,
    Move(i64),
}

impl Correction {
    pub const MAX_AGE_SECONDS: u64 = 90;
    pub const SLEW_RATE: f64 = 200.;
    pub const GAIN: f64 = 1.0 / 3.0;
    pub const HOLD_SECONDS: Duration = Duration::from_millis(2_000);
    pub const MAX_STEP_MS: i64 = 100;
}

pub mod time_server_check {
    pub const MAX_OFFSET_MS: i64 = 500;
}

""" + WARNING_RULE,
    CHECK: """pub const START_CORRECTION_MS: i64 = 0;

pub fn servers() -> String {
    std::env::var("WSJT_RUST_SNTP_SERVERS").unwrap_or_default()
}

pub fn beacon(now: u64) -> serde_json::Value {
    serde_json::json!({"type": "heartbeat", "sent_at": now, "qso_id": 1, "hold_slot": false,
                       "treat_73_as_cq": false})
}
""",
    "client/src/clock/clock.js": """export const ClockDisplay = Object.freeze({
  REFRESH_MS: 250,
});
""",
    SHARED: "pub fn unused() {}\n",
}


class ValuesTest(unittest.TestCase):
    def faults(self, edits=(), added=None, notes=None) -> list[str]:
        """The fault lines of the fixture after each (path, old, new) edit, each old text
        replaced once, with the `added` files (text, or bytes written as they stand); the
        catalog and the tests that prove each case read as `checked_entries` reads them."""
        files = dict(FILES)
        files.update(added or {})
        for path, old, new in edits:
            self.assertEqual(files[path].count(old), 1, old)
            files[path] = files[path].replace(old, new)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for path, text in files.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                if isinstance(text, bytes):
                    (root / path).write_bytes(text)
                else:
                    (root / path).write_text(text, encoding="utf-8", newline="\n")
            entries = tool.canonical_catalog(root / "docs/sysml", root)
            tests = tool.case_tests(root)
            for identity, entry in entries.items():
                if entry["kind"] == "verification":
                    entry["tests"] = tests.get(identity, [])
            model = tool.Model(root / "docs/sysml")
            links, link_faults = tool.code_links(model, entries)
            self.assertEqual(link_faults, [])
            found = []
            lines = tool.fault_lines(tool.value_faults(model, entries, links, root, found))
            if notes is not None:
                notes.extend(tool.fault_lines(found))
            return lines

    def check(self, cases: dict):
        for name, (edits, expected) in cases.items():
            with self.subTest(name):
                self.assertEqual(self.faults(edits), expected)

    def test_every_way_of_verifying_is_accepted(self):
        """TV-144 (TR-16): constants with expressions, `200.`, a rounded Real and `from_millis`;
        `A::F`, `B::F` and `a::F`, `b::F` in one module; a module `F`; a JavaScript `D.F`; a
        literal, wire name with a run of capitals and a special wire name, variable and command
        field found: all accepted."""
        self.assertEqual(self.faults(), [])

    def test_unequal_constant_is_refused(self):
        """TV-145 (TR-16): a constant unequal to its model value is refused."""
        self.check({
            "unequal": ([(AIR, "2 * 60;", "2 * 60 + 1;")],
                        [f"Model and code differ: WsjtRustStationClock::AirClock::windowSeconds: model 120, code 2 * 60 + 1: {KEY}:27"]),
            "swapped between A::F and B::F": (
                [(AIR, "MAX_AGE_SECONDS: u64 = 60;\n    pub const WINDOW", "MAX_AGE_SECONDS: u64 = 90;\n    pub const WINDOW"),
                 (AIR, "MAX_AGE_SECONDS: u64 = 90;\n    pub const SLEW", "MAX_AGE_SECONDS: u64 = 60;\n    pub const SLEW")],
                [f"Model and code differ: WsjtRustStationClock::AirClock::maxAgeSeconds: model 60, code 90: {KEY}:26",
                 f"Model and code differ: WsjtRustStationClock::Correction::maxAgeSeconds: model 90, code 60: {KEY}:31"]),
        })

    def test_element_its_code_does_not_hold_is_not_compared(self):
        """TV-146 (TR-16): a constant, literal, wire name or variable its code does not hold is
        not compared and gives no fault."""
        self.check({
            "constant removed": ([(CHECK, "pub const START_CORRECTION_MS: i64 = 0;\n", "")], []),
            "literal": ([(CHECK, '"heartbeat"', '"pulse"')], []),
            "wire name": ([(CHECK, '"sent_at"', '"sent"')], []),
            "variable": ([(CHECK, '"WSJT_RUST_SNTP_SERVERS"', '"WSJT_RUST_TIME_SERVERS"')], []),
        })

    def test_wire_name_in_the_snake_form(self):
        """TV-257 (TR-16): a wire name is found in the form `WstxStationLink::WireNames` writes:
        a run of capitals is one word, its last capital begins the next word where a small
        letter follows, digits stay with the word before them, and the special names keep their
        own form; the general rule's other forms are not taken."""
        self.assertEqual([tool.snake(name) for name in ("sentAt", "qsoID", "rxDFOffset", "utcHHMM", "treat73AsCQ",
                                                        "onePlusPer3000Km", "onePlusPer500KmUp")],
                         ["sent_at", "qso_id", "rx_df_offset", "utc_hhmm", "treat_73_as_cq", "one_plus_per_3000_km",
                          "one_plus_per_500_km_up"])
        self.assertNotIn(tool.snake("qsoID"), ("qso_i_d", "qso_i_d_"))
        self.assertNotEqual(tool.snake("treat73AsCQ"), "treat73_as_cq")

    def test_name_twice_is_a_note(self):
        """TV-149 (TR-16): a value with two candidates, or whose only module `F` stands where another
        value of that name has its code, gives a note line and no fault."""
        cases = {
            "two candidates": ([(AIR, "use std::time::Duration;\n", "use std::time::Duration;\n\npub const START_CORRECTION_MS: i64 = 0;\n")],
                               [f"Name twice in one code: START_CORRECTION_MS: {KEY}:12"]),
            "A::f, B::f of one module, the value on one F": (
                [(AIR, "    pub const MAX_AGE_SECONDS: u64 = 60;\n", ""),
                 (AIR, "use std::time::Duration;\n", "use std::time::Duration;\n\npub const MAX_AGE_SECONDS: u64 = 60;\n")],
                [f"Name twice in one code: MAX_AGE_SECONDS: {KEY}:26"]),
        }
        for name, (edits, expected) in cases.items():
            with self.subTest(name):
                notes = []
                self.assertEqual(self.faults(edits, notes=notes), [])
                self.assertEqual(notes, expected)

    def test_unbuilt_value_is_not_compared(self):
        """TV-264 (TR-16): an unequal value whose own element states `@BuildStatus` partial, or
        whose definition states it target, is a known difference and gives no fault."""
        unequal = (AIR, "2 * 60;", "2 * 60 + 1;")
        self.check({
            "element partial": ([unequal, (CLOCK, "attribute windowSeconds : Integer = 120;",
                                           "attribute windowSeconds : Integer = 120 {\n"
                                           "            @BuildStatus { build = ImplementationStatus::partial; } }")], []),
            "definition target": ([unequal, (CLOCK, "attribute def AirClock {",
                                             "attribute def AirClock {\n"
                                             "        @BuildStatus { build = ImplementationStatus::target; }")], []),
        })

    def test_built_or_unrelated_status_lets_no_difference_stand(self):
        """TV-265 (TR-16): an unequal value whose element states `@BuildStatus` implemented, or
        whose sibling element alone states partial, is refused."""
        unequal = (AIR, "2 * 60;", "2 * 60 + 1;")
        line = f"Model and code differ: WsjtRustStationClock::AirClock::windowSeconds: model 120, code 2 * 60 + 1: {KEY}:27"
        self.check({
            "element implemented": ([unequal, (CLOCK, "attribute windowSeconds : Integer = 120;",
                                               "attribute windowSeconds : Integer = 120 { "
                                               "@BuildStatus { build = ImplementationStatus::implemented; } }")], [line]),
            "sibling partial": ([unequal, (CLOCK, "attribute maxAgeSeconds : Integer = 60;",
                                           "attribute maxAgeSeconds : Integer = 60 { "
                                           "@BuildStatus { build = ImplementationStatus::partial; } }")], [line]),
        })

    def test_tv298_values_against_a_module_below_crates(self):
        """TV-298 (TR-16): a Rust module outside `server/src/` that a part definition's
        `@ImplementedIn` names is the part's code: its equal constants are accepted, an unequal
        one is refused."""
        crate = "crates/clock/src/air.rs"
        moved = [("docs/sysml/clock/Clock.sysml", "server/src/clock/air.rs", crate), (AIR, FILES[AIR], "")]
        self.assertEqual(self.faults(moved, added={crate: FILES[AIR]}), [])
        self.assertEqual(self.faults(moved, added={crate: FILES[AIR].replace("2 * 60;", "2 * 60 + 1;")}),
                         [f"Model and code differ: WsjtRustStationClock::AirClock::windowSeconds: model 120, code 2 * 60 + 1: {KEY}:27"])

    def test_tv299_constant_on_a_unit_struct(self):
        """TV-299 (TR-16): `D::F` on a unit struct `D` is compared: equal is accepted, unequal
        refused."""
        unit = (AIR, "pub struct AirClock {\n    votes: Vec<i64>,\n}\n", "#[derive(Debug)]\npub struct AirClock;\n")
        self.check({
            "equal": ([unit], []),
            "unequal": ([unit, (AIR, "MAX_AGE_SECONDS: u64 = 60;", "MAX_AGE_SECONDS: u64 = 61;")],
                        [f"Model and code differ: WsjtRustStationClock::AirClock::maxAgeSeconds: model 60, code 61: {KEY}:26"]),
        })

    def test_constant_outside_its_code_is_not_compared(self):
        """TV-150 (TR-16): an unequal `D::F` or `d::F` outside its code, `D::F` on a type `D` its
        code does not declare and `F` in a `mod` named after no owner are not compared and give
        no fault."""
        unequal_clock = AIR_CLOCK.replace("= 60;", "= 61;")
        self.check({
            "D::F outside its code": ([(AIR, AIR_CLOCK, ""), (SHARED, "pub fn unused() {}\n", unequal_clock)], []),
            "d::F outside its code": ([(AIR, WARNING_RULE, ""),
                                       (SHARED, "pub fn unused() {}\n", WARNING_RULE.replace("400", "401"))], []),
            "D::F on an undeclared type": ([(AIR, "pub struct AirClock {\n    votes: Vec<i64>,\n}\n", ""),
                                            (AIR, "MAX_AGE_SECONDS: u64 = 60;", "MAX_AGE_SECONDS: u64 = 61;")], []),
            "F in a mod named after no owner": ([(AIR, "pub mod time_server_check {\n    pub const MAX_OFFSET_MS: i64 = 500;",
                                                  "pub mod server_check {\n    pub const MAX_OFFSET_MS: i64 = 501;")], []),
        })


if __name__ == "__main__":
    unittest.main()
