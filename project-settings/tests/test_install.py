"""Tests of the install tool: a PC without the program, an installed version, its next one, the startup command and
the way back.

The PC of the tests is that of install_stand_ins.py.
"""
import functools
import json
import os
import stat
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

import yaml
from install_stand_ins import NEW, NEXT, OLD, PC, Behaviour, Cut, calls_in, log_of, qso

from installer import limits, outcome, places

sys.path.append(os.environ["HARNESS_PATH"] + "/core/tools")
import quiet    # noqa: E402
import ship     # noqa: E402

SETTINGS = Path(__file__).resolve().parents[1]
REPOSITORY = SETTINGS.parent


class Case(unittest.TestCase):
    def cuts(self, prepare, act):
        """Do `act` on a prepared PC again and again, cut off after its first change, its second and so on; each such
        PC, until the act ends without a cut."""
        for number in range(1, 200):
            pc = PC(self)
            prepare(pc)
            pc.changes, pc.cut_after = 0, number
            try:
                act(pc)
            except Cut as cut:
                pc.cut_after = None
                with self.subTest(change=number, after=str(cut)):
                    yield pc
            else:
                self.assertGreater(number, 5)
                return
        self.fail("the act does not end")

    @staticmethod
    def after_the_start(pc, act):
        """Do `act` with the new version's program each time it has started."""
        start = pc.windows.start_program

        def start_and_act(places):
            start(places)
            if pc.runs() == [NEW]:
                act(pc.programs[0])
        pc.windows.start_program = start_and_act

    def assert_startup_refuses_while_unfinished(self, pc, commit=NEW):
        if pc.record["install"]:
            starts, runs = list(pc.starts), pc.runs()
            self.assertEqual(pc.do("startup", commit), 1)
            self.assertEqual((pc.starts, pc.runs()), (starts, runs))


class WithoutAProgram(Case):
    """An install on a PC where no version is installed."""

    def setUp(self):
        self.pc = PC(self)

    def assert_nothing_installed(self, pc):
        self.assertEqual((pc.files(pc.places.program_folder), pc.runs(), pc.windows.entry, pc.record["install"]),
                         ({}, [], None, None))
        self.assertFalse(pc.places.start_menu.exists())
        self.assertIn("Nothing is installed, as before", pc.output[-1])

    def test_the_program_has_its_first_values(self):
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual(self.pc.runs(), [NEW])
        self.assertFalse((self.pc.places.data / "shack_settings.json").exists())
        for words in ("first values", "Start menu entry", "New-NetFirewallRule"):
            self.assertIn(words, self.pc.report)
        self.assertEqual(self.pc.install(NEXT), 0, self.pc.said)
        self.assertEqual(self.pc.runs(), [NEXT])

    def test_files_of_the_program_in_the_data_directory_stay(self):
        """As after an uninstall."""
        for name in ("wsjt-rust-shacklog.adi", "wsjt-rust-shacklog-N0CALL.adi", "WSJT-Rust-ShackLog-ea8_n0call.ADI",
                     "wsjt-rust-shacklog-N0CALL.form-2-1.adi", "server.pem"):
            with self.subTest(name):
                self.pc = PC(self)
                self.pc.behaviours[NEW].callsign_logs = True
                self.pc.places.data.mkdir(parents=True)
                (self.pc.places.data / name).write_bytes(log_of("DL1AAA"))
                self.assertEqual(self.pc.install(), 0, self.pc.said)
                self.assertEqual(self.pc.runs(), [NEW])
                self.assertEqual({path: data for path, data in self.pc.files(self.pc.places.data).items()
                                  if "audio_last_names" not in path}, {f"wsjt-rust\\{name}": log_of("DL1AAA")})

    def test_another_wsjt_rust_or_too_little_time_is_a_reason_to_wait(self):
        for name, happens in {
                "another wsjt-rust": lambda pc: pc.run(NEXT, Path("elsewhere/wsjt-rust.exe")),
                "too little time": lambda pc: setattr(pc, "build_seconds", limits.TOTAL - limits.AFTER_CLOSING + 1),
                }.items():
            with self.subTest(name):
                pc = PC(self)
                pc.places.data.mkdir(parents=True)
                happens(pc)
                before = pc.files()
                self.assertEqual((pc.install(), pc.starts, pc.closings), (3, [], []), pc.said)
                self.assertEqual(pc.files(), before)

    def test_a_version_that_fails_its_proof_is_removed_and_the_next_install_passes(self):
        for name, behaviour in WayBack.FAULTS.items():
            with self.subTest(name):
                pc = PC(self)
                pc.places.data.mkdir(parents=True)
                (pc.places.data / "note.txt").write_text("mine", encoding="utf-8")
                before = pc.files()
                pc.behaviours[NEW] = behaviour
                self.assertEqual(pc.install(), 1)
                self.assertEqual(pc.files(), before)
                self.assert_nothing_installed(pc)
                self.assertLess(pc.clock.now() - 1000, limits.TOTAL)
                pc.behaviours[NEW] = Behaviour()
                self.assertEqual((pc.install(), pc.runs()), (0, [NEW]), pc.said)

    def test_qsos_logged_by_a_version_that_is_removed_are_counted(self):
        self.pc.behaviours[NEW] = Behaviour(names=NEXT)
        self.after_the_start(self.pc, lambda program: program.log_qso("S51DX"))
        self.assertEqual(self.pc.install(), 1)
        self.assert_nothing_installed(self.pc)
        self.assertEqual(calls_in(self.pc.set_aside()["wsjt-rust-shacklog.adi"]), ["S51DX"])
        self.assertIn(WayBack.LACKING.format(1), self.pc.output[-1])

    def test_an_install_cut_off_anywhere_ends_whole_with_the_next_command(self):
        for pc in self.cuts(lambda pc: None, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            logged = pc.runs() == [NEW]
            if logged:
                pc.programs[0].log_qso("S51DX")
            self.assertEqual(pc.install(), 0, pc.said)
            self.assertEqual((pc.runs(), pc.record["install"], pc.closings), ([NEW], None, []))
            log = pc.places.data / "wsjt-rust-shacklog.adi"
            self.assertEqual(calls_in(log.read_bytes()) if log.exists() else [], ["S51DX"] * logged)
            self.assertEqual(pc.do("startup", NEW), 0, pc.said)

    def test_a_failing_install_cut_off_anywhere_ends_whole_with_the_next_command(self):
        def prepare(pc):
            pc.behaviours[NEW] = Behaviour(names=NEXT)
        for pc in self.cuts(prepare, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            self.assertEqual(pc.install(), 1)
            self.assert_nothing_installed(pc)
            pc.behaviours[NEW] = Behaviour()
            self.assertEqual(pc.install(), 0, pc.said)
            self.assertEqual((pc.runs(), pc.record["install"]), ([NEW], None))


class NextVersion(Case):
    def setUp(self):
        self.pc = PC(self)

    def assert_waits(self, builds=1):
        before, output = self.pc.files(own=True), len(self.pc.output)
        self.assertEqual(self.pc.install(), 3)
        after = {path: data for path, data in self.pc.files(own=True).items() if not path.endswith("report.txt")}
        self.assertEqual(after, before)
        self.assertEqual((self.pc.closings, len(self.pc.builds)), ([], builds))
        self.assertGreater(len(self.pc.output), output)

    def test_the_next_version_takes_the_place_of_the_installed_one(self):
        self.pc.install_version()
        kept = self.pc.files(self.pc.places.data)
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.pc.runs(), self.pc.closings, self.pc.forced), ([NEW], [OLD], []))
        folder = self.pc.places.program_folder
        self.assertEqual(sorted(p.name for p in folder.iterdir() if p.is_file()),
                         ["libhamlib-4.dll", "start.ps1", "uninstall.ps1", "version.json", "wsjt-rust.exe"])
        self.assertEqual((folder / "previous" / "wsjt-rust.exe").read_text(), OLD)
        self.assertTrue((folder / "previous" / "old.dll").is_file())
        after = self.pc.files(self.pc.places.data)
        self.assertEqual({path: after[path] for path in kept if "audio_last_names" not in path},
                         {path: data for path, data in kept.items() if "audio_last_names" not in path})
        self.assertIsNone(self.pc.record["install"])
        self.assertEqual(self.pc.do("startup", NEW), 0, self.pc.said)

    def test_the_entries_name_the_version_installed(self):
        self.pc.install_version()
        for commit in (NEW, NEXT):
            self.assertEqual(self.pc.install(commit), 0, self.pc.said)
            self.assertEqual(self.pc.windows.entry, f"0.1.0+{commit[:12]}")
            self.assertTrue(self.pc.places.start_menu.is_file())

    def test_each_reason_to_wait_leaves_everything_as_it_is(self):
        def station(**values):
            return lambda pc: pc.stations["A"].update(values)

        def second_station(pc):
            pc.stations["B"] = {**pc.stations["A"], "station_letter": "B", "on_air": True}
        reasons = {
            "on air": station(on_air=True), "tune": station(tune_on=True),
            "message": station(message_to_send="CQ N0CALL JN36"), "QSO": station(other_callsign="DL1AAA"),
            "start": station(waiting_start={"callsign": "DL1AAA"}), "another station": second_station,
            "closing": lambda pc: pc.programs[0].values.update(shack_closing=True),
            "a state that cannot be read": lambda pc: pc.unreadable.add("on_air"),
            "a view that is missing": lambda pc: pc.unknown.add("other_callsign"),
            "a waiting start that cannot be read": lambda pc: pc.unreadable.add("waiting_start"),
            "no answer": lambda pc: setattr(pc.behaviours[OLD], "answers", False),
            "another wsjt-rust": lambda pc: pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))}
        for name, happens in reasons.items():
            with self.subTest(name):
                self.pc = PC(self)
                self.pc.install_version()
                happens(self.pc)
                self.assert_waits()

    def test_a_program_without_the_view_of_a_waiting_start_is_installed_over(self):
        self.pc.install_version()
        self.pc.unknown.add("waiting_start")
        self.assertEqual(self.pc.install(), 0, self.pc.said)

    def test_a_station_that_gets_busy_after_the_first_question_is_not_closed(self):
        self.pc.install_version()
        self.pc.at_question["waiting_start"] = [lambda: self.pc.stations["A"].update(on_air=True)]
        self.assert_waits()

    def test_auto_goes_on_again_where_it_was_on(self):
        self.pc.install_version()
        self.pc.stations["B"] = {**self.pc.stations["A"], "station_letter": "B"}
        self.pc.stations["A"]["auto_on"] = True
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.pc.auto_given, self.pc.stations["B"]["auto_on"]), ([(NEW, "A")], False))
        self.assertEqual(self.pc.output[-1], "station A has Auto on again")
        self.assertIsNone(self.pc.record["install"], "the install is finished before")

    def test_auto_that_was_off_stays_off(self):
        self.pc.install_version()
        self.assertEqual((self.pc.install(), self.pc.auto_given), (0, []))

    def test_auto_goes_on_with_the_version_before_where_the_new_one_does_not_work(self):
        self.pc.install_version()
        self.pc.stations["A"]["auto_on"] = True
        self.pc.behaviours[NEW].starts = False
        self.assertEqual((self.pc.install(), self.pc.auto_given), (1, [(OLD, "A")]), self.pc.said)

    def test_what_stands_against_auto_is_said_and_fails_no_install(self):
        def contest_ends(pc):
            pc.programs[0].values["selected_contest"] = {"name": "a contest"}
        against = {"does not receive yet": lambda pc: pc.stations["A"].update(receive_ready=False),
                   "refuses it": lambda pc: setattr(pc, "refuses_auto", True), "contest that was selected": contest_ends}
        for why, happens in against.items():
            with self.subTest(why):
                pc = PC(self)
                pc.install_version()
                pc.stations["A"]["auto_on"] = True
                happens(pc)
                self.assertEqual(pc.install(), 0, pc.said)
                self.assertIn(why, pc.output[-1])
                self.assertIn("switch it on yourself", pc.output[-1])
                self.assertFalse(pc.stations["A"]["auto_on"])

    def test_an_install_that_was_cut_off_switches_auto_on_nowhere(self):
        def prepare(pc):
            pc.install_version()
            pc.stations["A"]["auto_on"] = True
        for pc in self.cuts(prepare, lambda pc: pc.install()):
            given = list(pc.auto_given)
            pc.stations["A"]["auto_on"] = False
            pc.do("startup", NEW)
            self.assertEqual(pc.auto_given, given)

    def test_a_program_that_does_not_end_is_not_replaced(self):
        self.pc.install_version()
        self.pc.behaviours[OLD].ends = False
        before = self.pc.files()
        self.assertEqual(self.pc.install(), 3)
        self.assertEqual((self.pc.files(), self.pc.forced, self.pc.runs()), (before, [], [OLD]))
        self.assertIsNone(self.pc.record["install"])
        self.pc.programs.clear()                # it ends later
        self.assertEqual(self.pc.install(), 0, self.pc.said)

    def test_a_program_that_does_not_run_is_no_obstacle(self):
        self.pc.install_version(run=False)
        self.assertEqual((self.pc.install(), self.pc.runs()), (0, [NEW]), self.pc.said)

    def test_a_commit_that_is_installed_and_answers_is_left_alone(self):
        self.pc.install_version(NEW)
        self.pc.stations["A"]["auto_on"] = True
        before = self.pc.files()
        self.assertEqual(self.pc.install(), 0)
        self.assertEqual((self.pc.files(), self.pc.starts, self.pc.builds, self.pc.closings), (before, [], [], []))

    def test_a_commit_that_is_installed_and_stopped_is_only_started(self):
        self.pc.install_version(NEW, run=False)
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.pc.starts, self.pc.builds), ([NEW], []))

    def test_another_wsjt_rust_beside_the_installed_commit_that_answers_is_no_obstacle(self):
        self.pc.install_version(NEW)
        self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.pc.runs(), self.pc.starts, self.pc.builds, self.pc.closings), ([NEW, NEXT], [], [], []))

    def test_the_installed_commit_is_not_started_beside_another_wsjt_rust(self):
        self.pc.install_version(NEW, run=False)
        self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))
        self.assertEqual((self.pc.install(), self.pc.starts, self.pc.builds), (3, [], []))

    def test_read_only_files_of_the_operator_hold_no_install_up(self):
        self.pc.install_version()
        key = self.pc.places.data / "server.key.pem"
        key.write_text("mine", encoding="utf-8")
        key.chmod(stat.S_IREAD)
        for commit in (NEW, NEXT, OLD):
            self.assertEqual(self.pc.install(commit), 0, self.pc.said)
        self.assertEqual(key.read_text(encoding="utf-8"), "mine")

    def test_a_failing_build_leaves_the_program_running(self):
        self.pc.install_version()
        self.pc.builder.fails = True
        self.assertEqual(self.pc.install(), 1)
        self.assertEqual((self.pc.runs(), self.pc.closings), ([OLD], []))
        self.assertIn("the build fails", self.pc.output[-1])
        self.assertIn(f"wsjt-rust 0.1.0+{OLD[:12]} runs", self.pc.output[-1])

    def test_a_build_past_its_limit_waits_for_the_next_attempt(self):
        self.pc.install_version()
        self.pc.builder.late = True
        self.assert_waits()
        self.assertLess(self.pc.clock.now() - 1000, limits.TOTAL - limits.AFTER_CLOSING)
        self.pc.builder.late = False
        self.assertEqual(self.pc.install(), 0, self.pc.said)

    def test_no_program_is_closed_with_too_little_time_left(self):
        self.pc.install_version()
        self.pc.build_seconds = limits.TOTAL - limits.AFTER_CLOSING + 1
        self.assert_waits()

    def test_a_program_that_finds_a_file_unusable_as_before_passes(self):
        self.pc.install_version()
        self.pc.programs[0].values["unusable_saved"] = ["wanted_list"]
        self.pc.behaviours[NEW].unusable = ("wanted_list",)
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.pc.programs.clear()
        self.assertEqual(self.pc.do("startup", NEW), 0, self.pc.said)


def in_each_place(test):
    """Do the test on a PC whose logs stand in the data folder, and on one whose logs stand in a settings directory of
    the operator's own. No program runs yet."""
    @functools.wraps(test)
    def in_both(self):
        for name in (None, "my settings"):
            with self.subTest(settings_directory=name):
                pc = PC(self)
                pc.install_version(run=False, settings_directory=name and pc.places.local / name)
                test(self, pc)
    return in_both


class WayBack(Case):
    FAULTS = {
        "does not start": Behaviour(starts=False), "does not answer": Behaviour(answers=False),
        "names another commit": Behaviour(names=NEXT), "cannot read the log": Behaviour(log_read="read_error"),
        "does not read the log in time": Behaviour(log_read=None),
        "loses a file": Behaviour(unusable=("operating_strategies",))}

    def assert_as_before(self, pc, before, run=True):
        """The previous version and the operator's files are as they were, and it runs."""
        after = {p: d for p, d in pc.files().items() if "previous" not in p}
        audio = next(path for path in before if "audio_last_names" in path)
        self.assertEqual({**after, audio: before[audio]}, before)
        self.assertEqual(pc.runs(), [OLD] if run else [])
        self.assertIsNone(pc.record["install"])
        self.assertEqual(pc.windows.entry, f"0.1.0+{OLD[:12]}")

    def test_a_version_that_fails_its_proof_is_taken_back(self):
        for name, behaviour in self.FAULTS.items():
            with self.subTest(name):
                pc = PC(self)
                pc.install_version()
                pc.behaviours[NEW] = behaviour
                before = pc.files()
                self.assertEqual(pc.install(), 1)
                self.assert_as_before(pc, before)
                self.assertLess(pc.clock.now() - 1000, limits.TOTAL)
                self.assertIn("The previous version is back and runs", pc.output[-1])
                self.assertEqual(len(pc.forced), behaviour.answers is False)
                if behaviour.starts:
                    self.assertEqual(pc.set_aside(), {"audio_last_names.json": b'{"by": "bbbb"}'})
                self.assertEqual(pc.install(OLD), 0, pc.said)

    def test_a_program_that_does_not_only_receive_is_taken_back(self):
        pc = PC(self)
        pc.install_version()
        start = pc.windows.start_program

        def start_with_auto(places):
            start(places)
            pc.stations["A"]["auto_on"] = pc.runs() == [NEW]
        pc.windows.start_program = start_with_auto
        self.assertEqual((pc.install(), pc.runs()), (1, [OLD]))
        self.assertIn("station A has Auto on", pc.output[-1])

    def test_the_files_of_a_named_settings_directory_come_back(self):
        pc = PC(self)
        folder = pc.places.local / "my settings"
        pc.install_version(settings_directory=folder)
        pc.behaviours[NEW] = Behaviour(names=NEXT)
        before = pc.files(folder)
        self.assertEqual(pc.install(), 1)
        after = pc.files(folder)
        self.assertEqual(set(after), set(before))
        self.assertEqual(after["my settings\\shack_settings.json"], before["my settings\\shack_settings.json"])
        self.assertEqual(after["my settings\\holiday.txt"], b"not of the program")
        self.assertEqual(set(pc.set_aside()), {"audio_last_names.json"})

    def test_qsos_logged_by_the_version_taken_back_are_counted(self):
        pc = PC(self)
        pc.install_version()
        pc.behaviours[NEW] = Behaviour(names=NEXT)
        self.after_the_start(pc, lambda program: program.log_qso("I1CCC"))
        self.assertEqual(pc.install(), 1)
        self.assertEqual(calls_in((pc.places.data / "wsjt-rust-shacklog.adi").read_bytes()), ["DL1AAA"])
        self.assertEqual(calls_in(pc.set_aside()["wsjt-rust-shacklog.adi"]), ["DL1AAA", "I1CCC"])
        self.assertIn(self.LACKING.format(1), pc.output[-1])
        self.assertIn("set-aside", pc.output[-1])

    # One log for each callsign

    LACKING = ("The logs there hold {} QSOs that the present logs lack; log_import of each log file there takes them"
               " in")

    @staticmethod
    def logs(pc):
        """{name: bytes} of the files in the settings folder that are named like a log."""
        return {path.name: path.read_bytes() for path in pc.settings_folder.iterdir()
                if path.name.lower().startswith("wsjt-rust-shacklog")}

    def assert_taken_back(self, pc, act=lambda program: None):
        """An install fails whose new version keeps one log for each callsign and did `act` after its start."""
        pc.behaviours[NEW] = Behaviour(names=NEXT, callsign_logs=True)
        self.after_the_start(pc, act)
        self.assertEqual(pc.install(), 1)
        self.assertIn("The previous version is back and runs", pc.output[-1])

    @in_each_place
    def test_the_log_of_each_callsign_comes_back(self, pc):
        folder = pc.settings_folder
        (folder / "wsjt-rust-shacklog.adi").unlink()
        present, other = "wsjt-rust-shacklog-N0CALL.adi", "WSJT-Rust-ShackLog-ea8_n0call.ADI"
        beside = ("wsjt-rust-shacklog.aside-1.adi", "WSJT-RUST-SHACKLOG-N0CALL.FORM-2-1.ADI")
        for number, name in enumerate((present, other, *beside)):
            (folder / name).write_bytes(log_of(f"DL{number}AAA"))
        foreign = [folder / name for name in ("holiday.txt", "wsjt-rust-shacklog-N0CALL copy.adi",
                                              "wsjt-rust-shacklogs-N0CALL.adi")]
        for path in foreign:
            path.write_text("not of the program", encoding="utf-8")
        pc.behaviours[OLD].callsign_logs = True
        pc.run(OLD)
        before = self.logs(pc)

        def change(program):
            program.log_qso("I1CCC")
            program.log_qso("S51DX", own="EA8/N0CALL")
            program.log_qso("F1BBB", own="F/N0CALL")
            for name in beside:
                (folder / name).write_bytes(b"altered")
        self.assert_taken_back(pc, change)
        self.assertEqual(self.logs(pc), before)
        aside = pc.set_aside()
        self.assertEqual({name: calls_in(aside[name]) for name in aside if name.endswith("CALL.adi")}, {
            present: ["DL0AAA", "I1CCC"], "wsjt-rust-shacklog-EA8_N0CALL.adi": ["DL1AAA", "S51DX"],
            "wsjt-rust-shacklog-F_N0CALL.adi": ["F1BBB"]})
        self.assertIn(self.LACKING.format(3), pc.output[-1])
        for path in foreign:
            self.assertEqual(path.read_text(encoding="utf-8"), "not of the program")
            self.assertNotIn(path.name, aside)

    def test_a_file_of_the_operator_beside_his_logs_keeps_what_he_wrote_meanwhile(self):
        """In a settings directory of his own the files that are not the program's are not touched."""
        pc = PC(self)
        folder = pc.places.local / "my settings"
        pc.install_version(settings_directory=folder)
        names = ("holiday.txt", "wsjt-rust-shacklog-N0CALL copy.adi", "wsjt-rust-shacklogs-N0CALL.adi")

        def write(_):
            for name in names:
                (folder / name).write_text("written meanwhile", encoding="utf-8")
        self.assert_taken_back(pc, write)
        self.assertEqual({(folder / name).read_text(encoding="utf-8") for name in names}, {"written meanwhile"})

    def divided_and_taken_back(self, pc, *calls):
        """The version taken back divided the old log, whose first record names no own callsign and whose second names
        another one than the present, and logged a QSO with each of `calls`, the first under the present callsign
        and the second under the other one. The old log is back, and the divided ones are set aside."""
        old = log_of("DL1AAA") + qso("F1BBB", 1, "EA8/N0CALL").encode()
        (pc.settings_folder / "wsjt-rust-shacklog.adi").write_bytes(old)
        pc.run(OLD)

        def log(program):
            for call, own in zip(calls, ("N0CALL", "EA8/N0CALL")):
                program.log_qso(call, own=own)
        self.assert_taken_back(pc, log)
        self.assertEqual(self.logs(pc), {"wsjt-rust-shacklog.adi": old})
        aside = pc.set_aside()
        self.assertEqual(aside["wsjt-rust-shacklog.aside-1.adi"], old)
        self.assertIn(qso("DL1AAA", 0, "N0CALL").encode(), aside["wsjt-rust-shacklog-N0CALL.adi"])
        self.assertEqual([calls_in(aside[f"wsjt-rust-shacklog-{own}.adi"]) for own in ("N0CALL", "EA8_N0CALL")],
                         [["DL1AAA", *calls[:1]], ["F1BBB", *calls[1:]]])

    @in_each_place
    def test_an_old_log_that_was_divided_comes_back_and_lacks_no_qso(self, pc):
        self.divided_and_taken_back(pc)
        self.assertIn("set-aside", pc.output[-1])
        self.assertNotIn("QSOs", pc.output[-1])

    @in_each_place
    def test_new_qsos_in_the_logs_of_two_callsigns_are_both_counted(self, pc):
        self.divided_and_taken_back(pc, "I1CCC", "S51DX")
        self.assertIn(self.LACKING.format(2), pc.output[-1])

    @in_each_place
    def test_a_new_qso_that_stands_in_two_logs_counts_once(self, pc):
        self.divided_and_taken_back(pc, "I1CCC", "I1CCC")
        self.assertIn(self.LACKING.format(1), pc.output[-1])

    def test_no_program_starts_while_the_one_taken_back_runs(self):
        pc = PC(self)
        pc.install_version()
        before = pc.files()
        pc.behaviours[NEW] = Behaviour(names=NEXT, ends=False)
        self.assertEqual(pc.install(), 1)
        self.assertEqual((pc.runs(), pc.starts, pc.forced), ([NEW], [NEW], []))
        self.assertEqual(pc.record["install"]["way_back"], "begun")
        self.assert_startup_refuses_while_unfinished(pc)
        pc.behaviours[NEW].ends = True
        pc.programs[0].values["shack_closing"] = False
        self.assertEqual(pc.install(OLD), 0, pc.said)
        self.assert_as_before(pc, before)

    def test_a_busy_program_is_not_ended_by_a_way_back_that_is_completed(self):
        pc = PC(self)
        pc.install_version()
        pc.behaviours[NEW] = Behaviour(names=NEXT, ends=False)
        pc.install()
        pc.behaviours[NEW].ends = True
        pc.programs[0].values["shack_closing"] = False
        pc.stations["A"]["other_callsign"] = "DL1AAA"
        self.assertEqual((pc.install(OLD), pc.runs()), (3, [NEW]))
        self.assertEqual(pc.record["install"]["way_back"], "begun")
        pc.stations["A"]["other_callsign"] = None
        self.assertEqual((pc.install(OLD), pc.runs()), (0, [OLD]), pc.said)

    def test_a_way_back_cut_off_after_the_previous_version_started_keeps_its_new_qsos(self):
        found = 0

        def fails(pc):
            pc.install_version()
            pc.behaviours[NEW] = Behaviour(names=NEXT)
        for pc in self.cuts(fails, PC.install):
            install = pc.record["install"]
            if install and install["way_back"] == "restored" and pc.runs() == [OLD]:
                found += 1
                pc.programs[0].log_qso("I1CCC")
                self.assertEqual(pc.install(OLD), 0, pc.said)
                self.assertEqual(calls_in((pc.places.data / "wsjt-rust-shacklog.adi").read_bytes()),
                                 ["DL1AAA", "I1CCC"])
        self.assertGreater(found, 0)


class CutOff(Case):
    def test_an_install_cut_off_anywhere_ends_whole_with_the_next_command(self):
        for pc in self.cuts(PC.install_version, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            self.assertEqual(pc.install(), 0, pc.said)
            self.assertEqual((pc.runs(), pc.record["install"]), ([NEW], None))
            self.assertEqual((pc.places.previous / "wsjt-rust.exe").read_text(), OLD)
            self.assertEqual(calls_in((pc.places.data / "wsjt-rust-shacklog.adi").read_bytes()), ["DL1AAA"])
            self.assertEqual(pc.do("startup", NEW), 0, pc.said)

    def test_a_failing_install_cut_off_anywhere_leaves_the_version_before(self):
        before = []

        def prepare(pc):
            pc.install_version()
            pc.behaviours[NEW] = Behaviour(names=NEXT)
            before[:] = [pc.files()]
        for pc in self.cuts(prepare, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            pc.install(OLD)
            WayBack.assert_as_before(self, pc, before[0])
            self.assertEqual(pc.install(OLD), 0, pc.said)

    def test_a_version_in_use_since_the_cut_off_keeps_its_files_and_is_not_disturbed(self):
        for pc in self.cuts(PC.install_version, PC.install):
            if pc.runs() == [NEW]:
                pc.programs[0].log_qso("I1CCC")
                pc.stations["A"]["on_air"] = True
                unfinished = pc.record["install"] is not None
                self.assertEqual((pc.install(), pc.runs()), (3 if unfinished else 0, [NEW]), pc.said)
                pc.stations["A"]["on_air"] = False
                self.assertEqual(pc.install(), 0, pc.said)
                self.assertEqual(calls_in((pc.places.data / "wsjt-rust-shacklog.adi").read_bytes()),
                                 ["DL1AAA", "I1CCC"])


class Startup(Case):
    def setUp(self):
        self.pc = PC(self)

    def test_it_starts_the_installed_program_and_ends_none(self):
        self.pc.install_version(NEW, run=False)
        self.assertEqual((self.pc.do("startup", NEW), self.pc.starts), (0, [NEW]))
        self.pc.stations["A"]["auto_on"] = True
        self.assertEqual((self.pc.do("startup", NEW), self.pc.starts, self.pc.closings), (0, [NEW], []))

    def test_another_wsjt_rust_beside_the_installed_program_is_no_obstacle(self):
        self.pc.install_version(NEW)
        self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))
        self.assertEqual((self.pc.do("startup", NEW), self.pc.starts, self.pc.closings), (0, [], []), self.pc.said)

    def test_it_starts_nothing_beside_another_wsjt_rust(self):
        self.pc.install_version(NEW, run=False)
        self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))
        self.assertEqual((self.pc.do("startup", NEW), self.pc.starts), (1, []))

    def test_it_fails_for_a_commit_that_is_not_installed(self):
        self.assertEqual(self.pc.do("startup", NEW), 1)
        self.pc.install_version(OLD, run=False)
        self.assertEqual((self.pc.do("startup", NEW), self.pc.starts), (1, []))

    def test_it_fails_where_the_program_does_not_pass(self):
        for name, behaviour in WayBack.FAULTS.items():
            with self.subTest(name):
                pc = PC(self)
                pc.install_version(NEW, run=False)
                pc.behaviours[NEW] = behaviour
                self.assertEqual((pc.do("startup", NEW), pc.closings, pc.forced), (1, [], []))


class Settings(unittest.TestCase):
    def test_the_settings_name_the_commands_and_exits_of_the_tool(self):
        config = yaml.safe_load((SETTINGS / "config.yaml").read_text(encoding="utf-8"))
        said = config["factory"]["install"]
        for act, key in (("install", "command"), ("startup", "startup")):
            self.assertEqual(said[key], ["python", "project-settings/tools/install.py", act, "{commit}"])
        self.assertEqual((said["wait_exits"], said["reservations"]), ([3], ["IC-7300"]))
        self.assertLess(limits.TOTAL, said["timeout_minutes"] * 60)
        for path in said["paths"] + said["installation"]:
            self.assertTrue((REPOSITORY / path).exists(), path)
        self.assertEqual(said["installation"], ["project-settings/tools/install.py", "project-settings/tools/installer/"])
        simulator, = yaml.safe_load((SETTINGS / "suites" / "shack-simulator.yaml").read_text(encoding="utf-8"))
        self.assertEqual(said["paths"], [path for path in simulator["paths"]
                                         if not path.startswith("project-settings/") and "/tests/" not in path])

    def test_the_ship_bay_can_start_both_commands(self):
        """With a word that is no commit the tool refuses its call before it looks at the PC."""
        config = yaml.safe_load((SETTINGS / "config.yaml").read_text(encoding="utf-8"))
        project = SimpleNamespace(root=REPOSITORY, get=config.get)
        settings = ship.settings(project)
        for key in ("command", "startup"):
            with self.subTest(key), mock.patch.dict(os.environ, {quiet.INSIDE: "1"}):
                code, said = ship.run(project, settings[key], settings["timeout_minutes"], commit="no-commit")
                self.assertEqual(code, 2, said)
                self.assertIn("a commit is given by its 40 hex digits", said)

    def test_the_steps_after_a_closing_fit_into_the_time_kept_for_them(self):
        self.assertGreater(limits.TOTAL - limits.AFTER_CLOSING - limits.QUESTIONS, 15 * 60)

    def test_the_user_guide_says_what_the_tool_does(self):
        guide = (REPOSITORY / "docs" / "user" / "installing.md").read_text(encoding="utf-8")
        local = Path("C:/invented/Local")
        there = places.Places.of_user({"LOCALAPPDATA": str(local), "APPDATA": "C:/invented", "USERPROFILE": "C:/invented"})
        for path in (there.program_folder, there.data, there.own):
            self.assertIn(f"`{there.shown(path)}`", guide)
        for words in (f"| {outcome.DONE} |", f"| {outcome.NOT_NOW} |", places.CERTIFICATE, places.KEY, there.report.name,
                      "After a restart of the PC the program does not start by itself. Start it from the Start menu."):
            self.assertIn(words, guide)

    def test_a_record_that_tells_of_a_take_over_is_read_and_the_former_station_is_not_touched(self):
        pc = PC(self)
        pc.install_version()
        pc.places.own.mkdir()
        pc.places.record.write_text(json.dumps({
            "form": 1, "install": None, "unusable_before": ["wanted_list"],
            "taken_over": {"commit": OLD, "at": "20250102T000000Z", "former_log_left": False}}), encoding="utf-8")
        report = pc.places.own / "take-over.txt"
        report.write_text("what came over", encoding="utf-8")
        station = pc.places.local / "WstxRust" / "station"
        station.mkdir(parents=True)
        (station / "active.json").write_text("{}", encoding="utf-8")
        before = pc.files(station.parent)
        self.assertEqual(pc.do("startup", OLD), 0, pc.said)
        for commit in (NEW, NEXT):
            self.assertEqual(pc.install(commit), 0, pc.said)
        self.assertEqual((pc.files(station.parent), report.read_text(encoding="utf-8")), (before, "what came over"))

    def test_the_record_is_json_a_person_can_read(self):
        pc = PC(self)
        pc.install_version()
        pc.install()
        self.assertEqual(json.loads(pc.places.record.read_text(encoding="utf-8"))["form"], 1)


if __name__ == "__main__":
    unittest.main()
