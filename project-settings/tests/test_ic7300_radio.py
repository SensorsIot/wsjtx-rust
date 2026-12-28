"""project-settings/tools/ic7300_radio.py: whether the real IC-7300 is there, and a command run while the installed
program is ended and started again after it.

No radio, no serial port is opened, and the installed program of this PC is never asked: each call of `main` gets a
Station of its own. In most tests that is the PC of install_stand_ins.py, whose one clock moves the tool and the
process that starts the program again. In InTheJobObject the tool runs inside the job object of the harness, with a
small program that rustc builds here under the name wsjt-rust.exe, in a temporary folder.
"""
import contextlib
import importlib.util
import io
import json
import os
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

import yaml

from install_stand_ins import NEXT, OLD, PC, Clock, remove_folder

SETTINGS = Path(__file__).resolve().parents[1]
TOOL = SETTINGS / "tools" / "ic7300_radio.py"
spec = importlib.util.spec_from_file_location("ic7300_radio", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

import processes                                                # noqa: E402 (of the harness, known through the tool)
from installer import limits, windows                           # noqa: E402
from installer.outcome import Failed                            # noqa: E402
from installer.places import Places                             # noqa: E402

# The settings but `live_folder`, which each test has in a temporary folder of its own.
ENTRY = {"device": "IC-7300", "port": "COM3", "baud": 9600}
FAILED = 101           # cargo's exit code where a test failed


def libtest(*tests, code=FAILED):
    """A command that writes what libtest writes of these tests, {name: the message of its panic}."""
    lines = [f"running {len(tests)} tests", *(f"test {name} ... FAILED" for name, _ in tests), "", "failures:", ""]
    for name, message in tests:
        lines += [f"---- {name} stdout ----", "", f"thread '{name}' (1) panicked at x.rs:1:1:", message, ""]
    lines.append(f"test result: FAILED. 0 passed; {len(tests)} failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s")
    return [sys.executable, "-c", f"import sys; print({chr(10).join(lines)!r}); sys.exit({code})"]


class Judged(unittest.TestCase):
    def judged(self, command):
        with mock.patch.object(sys, "stdout", io.TextIOWrapper(io.BytesIO())) as out, \
                contextlib.closing(processes.Group()) as group:
            rc = tool.judged(command, dict(os.environ), group)
            out.flush()
            return rc, out.buffer.getvalue().decode()

    def test_a_run_whose_failed_tests_all_judged_nothing_is_inconclusive_and_its_output_passes_through(self):
        rc, said = self.judged(libtest(("a", "inconclusive: the radio is off"), ("b", "inconclusive: no free spot")))
        self.assertEqual(rc, tool.INCONCLUSIVE)
        self.assertIn("inconclusive: no free spot", said)

    def test_one_test_that_judged_and_failed_keeps_the_run_a_fail(self):
        self.assertEqual(self.judged(libtest(("a", "inconclusive: the radio is off"), ("b", "Po 0.0")))[0], FAILED)

    def test_another_exit_code_of_the_command_stays(self):
        for code in (0, 3):
            self.assertEqual(self.judged([sys.executable, "-c", f"import sys; sys.exit({code})"])[0], code)


class Ports(unittest.TestCase):
    def test_the_ports_of_this_pc_are_read(self):
        self.assertTrue(all(isinstance(port, str) for port in tool.ports()))


class Frequency(unittest.TestCase):
    QUESTION, ANSWER = bytes.fromhex("FE FE 94 E0 03 FD"), bytes.fromhex("FE FE E0 94 03 00 40 07 14 00 FD")

    def test_the_whole_answer_tells_it_also_after_the_echo_of_the_question(self):
        for said in (self.ANSWER, self.QUESTION + self.ANSWER):
            self.assertTrue(tool.tells_frequency(said), said.hex(" "))

    def test_the_echo_a_cut_answer_and_a_refusal_do_not(self):
        refused = bytes.fromhex("FE FE E0 94 FA FD")
        for said in (b"", self.QUESTION, refused, *(self.QUESTION + self.ANSWER[:n] for n in range(len(self.ANSWER)))):
            self.assertFalse(tool.tells_frequency(said), said.hex(" "))


class OnThePC(unittest.TestCase):
    """The tool on the PC of install_stand_ins.py, with the version OLD installed. Nothing reaches this PC's own
    program, its Windows or a port."""

    def set_up(self, run=True):
        """A new PC, on which the installed program runs."""
        self.pc = PC(self)
        self.pc.install_version(run=run)
        self.station = tool.Station(self.pc.places, self.pc.windows, self.pc.clock)
        self.ports, self.radio = {"COM3", "COM4"}, mock.Mock(side_effect=AssertionError("the port is not asked"))
        self.commands, self.rc = [], 0          # what ran, and the exit code of the command
        self.happens = lambda: None             # while the command runs
        self.duty, self.duty_over, self.refusal = None, False, None
        self.events = []                        # [(time, what is done then)]
        self.pc.clock.sleep = self.sleep

    def setUp(self):
        self.set_up()
        folder = Path(tempfile.mkdtemp(prefix="ic7300-radio-"))
        self.addCleanup(remove_folder, folder)
        self.config, self.live = folder / "config.yaml", folder / "scratch" / "live"
        self.entry = {**ENTRY, "live_folder": str(self.live)}
        self.write_entry(self.entry)
        for name, stand_in in (("ports", lambda: self.ports), ("judged", self.judged), ("run_outside", self.run_outside),
                               ("radio_answers", lambda *asked: self.radio(*asked))):
            patch = mock.patch.object(tool, name, stand_in)
            patch.start()
            self.addCleanup(patch.stop)

    def write_entry(self, entry):
        self.config.write_text(yaml.safe_dump({"radio_runs": {"ic7300": entry}}), encoding="utf-8")

    # The stand-ins

    def sleep(self, seconds):
        """One second after the other: what the test has planned, and the look of the process outside."""
        for _ in range(int(seconds)):
            Clock.sleep(self.pc.clock, 1)
            for event in [e for e in self.events if e[0] <= self.pc.clock.now()]:
                self.events.remove(event)
                event[1]()
            if self.duty and not self.duty_over and self.duty.is_over():
                self.end_duty()

    def after(self, seconds, act):
        self.events.append((self.pc.clock.now() + seconds, act))

    def run_outside(self, argv, _folder):
        """In the place of the process outside the job object."""
        if self.refusal:
            raise self.refusal
        self.duty = tool.Duty(argv[-1], self.station)
        self.addCleanup(self.end_duty)

    def end_duty(self):
        if self.duty and not self.duty_over:
            self.duty_over = True
            self.duty.command.close()
            remove_folder(self.duty.folder)

    def judged(self, command, env, _group):
        """In the place of COMMAND: it takes five seconds."""
        starts = list(self.pc.starts)
        self.commands.append((command, env))
        self.sleep(5)
        self.assertEqual(self.pc.starts, starts, "nothing is started while the command runs")
        self.happens()
        return self.rc

    def do(self, *arguments, device="IC-7300", issue=None):
        """(exit code, output, error stream) of the tool, given this device and this ProductChangeRequest alone, whatever
        the environment of the tests holds."""
        out, err = io.StringIO(), io.StringIO()
        given = {"HARNESS_DEVICE": device, "HARNESS_ROLE_ISSUE": issue, tool.LIVE_FOLDER: None}
        with mock.patch.dict(os.environ), contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            for name, value in given.items():
                os.environ.pop(name, None)
                if value is not None:
                    os.environ[name] = value
            try:
                rc = tool.main(["--config", str(self.config), *arguments], station=self.station)
            except KeyboardInterrupt:
                rc = KeyboardInterrupt
        return rc, out.getvalue(), err.getvalue()

    def run_command(self, **named):
        rc, _, err = self.do("--", "cargo", "test", **named)
        return rc, err

    # What the tests say

    def end_program(self):
        """The program that was asked to close ends."""
        self.pc.programs.clear()

    def assert_left_alone(self):
        """The program was not asked to close, the command did not run, and nothing is started later either."""
        running = self.pc.runs()
        self.sleep(2 * limits.CLOSE)
        self.assertEqual((self.pc.closings, self.commands, self.pc.starts, self.pc.forced), ([], [], [], []))
        self.assertEqual(self.pc.runs(), running)
        self.assertTrue(self.duty is None or self.duty_over, "nothing waits for an end of the program")

    def assert_back(self, starts=(OLD,)):
        """The program was asked to close once and runs again, and the process outside has ended."""
        self.sleep(5)
        self.assertEqual((self.pc.closings, self.pc.starts, self.pc.runs()), ([OLD], list(starts), [OLD]))
        self.assertEqual(self.pc.forced, [])
        self.assertTrue(self.duty_over)


class IsThere(OnThePC):
    """--there"""

    def link(self, port="COM3", not_ready=()):
        """The settings name the port; the running program tells only whether it has its link."""
        settings = self.pc.settings_folder / "shack_settings.json"
        saved = json.loads(settings.read_text(encoding="utf-8")) if settings.exists() else {}
        settings.write_text(json.dumps({**saved, "cat_place": {"serial_port": port, "serial_rate": 9600}}), encoding="utf-8")
        self.pc.programs[0].values.update(radio_not_ready=list(not_ready))

    def held(self):
        self.radio = mock.Mock(side_effect=tool.Held())

    def assert_said(self, said):
        # Without HARNESS_DEVICE, which only the gate sets: the factory asks this by itself.
        rc, out, err = self.do("--there", device=None)
        if said is None:
            self.assertEqual((rc != 0, out.strip()), (True, ""), err)
            self.assertTrue(err.strip(), "the reason is told")
        else:
            self.assertEqual((rc, out.strip()), (0, said), err)
        self.assertEqual((self.pc.closings, self.pc.starts, self.commands, self.duty), ([], [], [], None))
        return err

    def test_the_program_that_holds_the_port_has_its_link_there(self):
        self.held()
        for not_ready in ([], ["key_not_confirmed"]):
            with self.subTest(not_ready):
                self.link(not_ready=not_ready)
                self.assert_said("there")

    def test_the_radio_answers_at_the_free_port(self):
        for run in (True, False):
            with self.subTest(program_runs=run):
                self.set_up(run)
                self.radio = mock.Mock(return_value=True)
                self.assert_said("there")
                self.radio.assert_called_once_with(ENTRY["port"], ENTRY["baud"])

    def test_without_the_port_or_an_answer_it_is_not_there(self):
        self.radio = mock.Mock(return_value=False)
        self.assert_said("not there")
        self.radio = mock.Mock(side_effect=AssertionError("a port that is not there is not opened"))
        for self.ports in ({"COM4"}, set()):
            self.assert_said("not there")

    def test_a_port_held_by_another_program_tells_nothing(self):
        for elsewhere in (False, True):
            with self.subTest(another_wsjt_rust=elsewhere):
                self.set_up(run=False)
                self.held()
                if elsewhere:
                    self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe"))
                self.assert_said(None)

    def test_the_program_that_holds_the_port_without_a_link_there_or_unreadable_tells_nothing(self):
        def settings(text):
            return lambda: (self.link(), (self.pc.settings_folder / "shack_settings.json").write_text(text, encoding="utf-8"))
        for name, happens in {
                "no link": lambda: self.link(not_ready=["link_missing"]), "a link at another port": lambda: self.link("COM77"),
                "no place": lambda: None, "settings without a place": settings('{"cat_place": null}'), "settings cut off": settings('{"cat_'),
                "radio_not_ready": lambda: (self.link(), self.pc.unreadable.add("radio_not_ready")),
                "no answer": lambda: (self.link(), setattr(self.pc.behaviours[OLD], "answers", False))}.items():
            with self.subTest(name):
                self.set_up()
                self.held()
                happens()
                self.assertNotIn("COM77", self.assert_said(None), "a value of the program's settings")

    def test_a_port_that_windows_does_not_open_tells_nothing(self):
        self.radio = mock.Mock(side_effect=OSError("invented"))
        self.assert_said(None)

    def test_the_settings_name_this_command_for_the_radio(self):
        settings = yaml.safe_load((SETTINGS / "config.yaml").read_text(encoding="utf-8"))
        device = settings["radio_runs"]["ic7300"]["device"]
        self.assertEqual(device, "IC-7300")
        program, script, *arguments = shlex.split(settings["real_devices"][device]["there"])
        self.assertEqual((program, (SETTINGS.parent / script).resolve(), arguments), ("python", TOOL, ["--there"]))


class Command(OnThePC):
    """-- COMMAND, before the program is ended and where it does not run."""

    def test_the_command_gets_the_port_and_the_rate(self):
        for run in (True, False):
            with self.subTest(program_runs=run):
                self.set_up(run)
                self.assertEqual(self.run_command()[0], 0)
                [(command, env)] = self.commands
                self.assertEqual(command, ["cargo", "test"])
                self.assertEqual((env[tool.PORT], env[tool.BAUD]), ("COM3", "9600"))

    def test_without_the_radio_given_or_there_the_command_does_not_run_and_the_program_runs_on(self):
        for device, ports, said in ((None, {"COM3"}, "not given the IC-7300"), ("simulator", {"COM3"}, "not given the IC-7300"),
                                    ("IC-7300", {"COM4"}, "no IC-7300 at COM3"), ("IC-7300", set(), "no serial port")):
            with self.subTest(device=device, ports=ports):
                self.set_up()
                self.ports = ports
                rc, err = self.run_command(device=device)
                self.assertEqual(rc, tool.INCONCLUSIVE)
                self.assertIn(said, err)
                self.assert_left_alone()

    def test_a_setting_left_out_is_a_fault_of_the_suite_and_the_program_runs_on(self):
        for key in self.entry:
            with self.subTest(key):
                self.write_entry({k: v for k, v in self.entry.items() if k != key})
                rc, err = self.run_command(issue="761")
                self.assertEqual(rc, 2)
                self.assertIn(key, err)
                self.assert_left_alone()
        self.config.unlink()
        self.assertEqual(self.run_command()[0], 2)
        self.assert_left_alone()

    def test_the_command_of_a_product_change_request_gets_its_folder_which_is_there(self):
        folder = self.live / "761"
        for name in ("made anew", "there from a run before"):
            with self.subTest(name):
                self.set_up()
                there = []
                self.happens = lambda there=there: there.append(folder.is_dir())
                self.assertEqual(self.run_command(issue="761")[0], 0)
                [(_, env)] = self.commands
                self.assertEqual((env[tool.LIVE_FOLDER], there), (str(folder), [True]))
                (folder / "kept").touch()
        self.assertEqual([p.name for p in self.live.iterdir()], ["761"])
        self.assertEqual([p.name for p in folder.iterdir()], ["kept"])

    def test_without_a_product_change_request_the_command_runs_and_no_folder_is_added(self):
        for issue in (None, "", "../761", "main"):
            with self.subTest(issue):
                self.set_up()
                self.assertEqual(self.run_command(issue=issue)[0], 0)
                [(_, env)] = self.commands
                self.assertNotIn(tool.LIVE_FOLDER, env)
                self.assertFalse(self.live.parent.exists(), "nothing is made")

    def test_where_the_folder_cannot_be_made_the_command_does_not_run_and_the_program_runs_on(self):
        self.live.parent.write_text("a file in the place of the folder", encoding="utf-8")
        rc, err = self.run_command(issue="761")
        self.assertEqual(rc, tool.INCONCLUSIVE)
        self.assertIn("the folder of the live run cannot be made", err)
        self.assert_left_alone()

    def test_a_program_that_did_not_run_is_not_started(self):
        for code in (0, tool.INCONCLUSIVE, FAILED):
            with self.subTest(code):
                self.set_up(run=False)
                self.rc = code
                self.assertEqual(self.run_command()[0], code)
                self.sleep(2 * limits.CLOSE)
                self.assertEqual((len(self.commands), self.pc.closings, self.pc.starts, self.pc.runs()), (1, [], [], []))


class Forbidden(OnThePC):
    """What forbids the closing of the program: 77, and everything stays as it is."""

    def assert_forbidden(self):
        rc, err = self.run_command()
        self.assertEqual(rc, tool.INCONCLUSIVE, err)
        self.assertIn("INCONCLUSIVE", err)
        self.assert_left_alone()

    def test_each_condition_alone(self):
        def station(**values):
            return lambda: self.pc.stations["A"].update(values)

        def second_station():
            self.pc.stations["B"] = {**self.pc.stations["A"], "station_letter": "B", "on_air": True}
        conditions = {
            "on air": station(on_air=True), "tuning": station(tune_on=True), "message": station(message_to_send="CQ N0CALL JN36"),
            "QSO": station(other_callsign="DL1AAA"),
            "another station": second_station,
            "closing": lambda: self.pc.programs[0].values.update(shack_closing=True),
            "no answer": lambda: setattr(self.pc.behaviours[OLD], "answers", False),
            "a view that is missing": lambda: self.pc.unknown.add("other_callsign"),
            "another wsjt-rust": lambda: self.pc.run(NEXT, Path("elsewhere/wsjt-rust.exe")),
            **{f"{view} cannot be read": lambda view=view: self.pc.unreadable.add(view) for view in (
                "shack_closing", "station_letter", "on_air", "tune_on", "message_to_send", "other_callsign")}}
        for name, happens in conditions.items():
            with self.subTest(name):
                self.set_up()
                happens()
                self.assert_forbidden()

    def test_a_station_that_gets_busy_after_the_first_question_is_not_closed(self):
        self.pc.at_question["other_callsign"] = [lambda: self.pc.stations["A"].update(on_air=True)]
        self.assert_forbidden()

    def test_nothing_could_start_the_program_again(self):
        self.refusal = Failed("Windows refuses")
        self.assert_forbidden()

    def test_ctrl_c_before_the_request_leaves_the_program_alone(self):
        def interrupt():
            raise KeyboardInterrupt
        self.pc.at_question["receive_ready"] = [interrupt]
        self.assertIs(self.run_command()[0], KeyboardInterrupt)
        # The tool's process has ended then. This one stands for it and runs on.
        with mock.patch.object(tool, "started", return_value=None):
            self.assert_left_alone()


class Ended(OnThePC):
    """The program is ended for the command and started again."""

    def test_auto_on_does_not_forbid_it(self):
        self.pc.stations["A"]["auto_on"] = True
        self.assertEqual(self.run_command()[0], 0)
        self.assertEqual(len(self.commands), 1)
        self.assert_back()

    def test_the_program_is_ended_before_the_command_and_runs_again_after_it(self):
        for code in (0, tool.INCONCLUSIVE, FAILED):
            with self.subTest(code):
                self.set_up()
                self.rc, during = code, []
                self.happens = lambda during=during: during.append(self.pc.runs())
                rc, err = self.run_command()
                self.assertEqual((rc, during), (code, [[]]))
                self.assertNotIn("not back", err)
                self.assert_back()

    def interrupt(self):
        raise KeyboardInterrupt

    def test_after_ctrl_c_in_the_command_it_runs_again(self):
        self.happens = self.interrupt
        rc, err = self.run_command()
        self.assertIs(rc, KeyboardInterrupt)
        self.assertNotIn("not back", err)
        self.assert_back()

    def test_after_ctrl_c_in_the_wait_for_its_end_it_runs_again_once_it_has_ended(self):
        self.pc.behaviours[OLD].ends = False
        self.after(10, self.interrupt)
        self.assertIs(self.run_command()[0], KeyboardInterrupt)
        self.sleep(2 * limits.CLOSE)
        self.assertEqual((self.commands, self.pc.starts), ([], []))
        self.end_program()
        self.assert_back()

    def test_a_program_that_runs_already_is_not_started_a_second_time(self):
        self.happens = lambda: self.pc.run(OLD)
        self.assertEqual(self.run_command()[0], 0)
        self.assert_back(starts=())

    def test_a_program_that_ends_just_within_the_limit_makes_room_for_the_command(self):
        self.pc.behaviours[OLD].ends = False
        self.after(limits.CLOSE - 1, self.end_program)
        self.assertEqual(self.run_command()[0], 0)
        self.assertEqual(len(self.commands), 1)
        self.assert_back()

    def test_a_program_that_ends_after_the_limit_is_started_then_and_the_command_does_not_run(self):
        for name, answers in (("it says that it closes", True), ("it says nothing more", False)):
            with self.subTest(name):
                self.set_up()
                self.pc.behaviours[OLD].ends = False
                self.after(5, lambda answers=answers: setattr(self.pc.behaviours[OLD], "answers", answers))
                rc, err = self.run_command()
                self.assertEqual((rc, self.commands), (tool.INCONCLUSIVE, []))
                self.assertIn("started again once it has ended", err)
                self.sleep(3600)
                self.assertEqual((self.pc.starts, self.pc.forced, self.duty_over), ([], [], False))
                self.end_program()
                self.assert_back()

    def test_a_request_that_did_not_arrive_ends_the_duty_so_that_a_later_end_starts_nothing(self):
        self.pc.behaviours[OLD].hears_closing = False
        rc, _ = self.run_command()
        self.assertEqual((rc, self.commands, self.pc.runs()), (tool.INCONCLUSIVE, [], [OLD]))
        self.sleep(5)
        self.assertTrue(self.duty_over)
        self.end_program()
        self.sleep(limits.CLOSE)
        self.assertEqual((self.pc.starts, self.pc.runs(), self.pc.forced), ([], [], []))


class NotBack(OnThePC):
    """The station after the command: the exit code and what is said."""

    def not_running(self):
        self.pc.behaviours[OLD].starts = False

    def not_answering(self):
        self.pc.behaviours[OLD].answers = False

    def not_receiving(self):
        self.pc.stations["A"]["receive_ready"] = False

    def test_a_station_that_is_not_back_leaves_no_run_passed_or_inconclusive(self):
        for lacks, said in (("not_running", "does not answer"), ("not_answering", "does not answer"),
                            ("not_receiving", "does not receive again")):
            for code, expected in ((0, 1), (tool.INCONCLUSIVE, 1), (FAILED, FAILED), (3, 3)):
                with self.subTest(lacks, code=code):
                    self.set_up()
                    self.happens, self.rc = getattr(self, lacks), code
                    rc, err = self.run_command()
                    self.assertEqual(rc, expected)
                    self.assertIn("the station is not back", err)
                    self.assertIn(said, err)

    def test_it_is_said_after_ctrl_c_too(self):
        def happens():
            self.not_receiving()
            raise KeyboardInterrupt
        self.happens = happens
        rc, err = self.run_command()
        self.assertIs(rc, KeyboardInterrupt)
        self.assertIn("the station is not back", err)

    def test_the_tool_waits_until_it_receives_again(self):
        def happens():
            self.not_receiving()
            self.after(limits.START - 10, lambda: self.pc.stations["A"].update(receive_ready=True))
        self.happens = happens
        rc, err = self.run_command()
        self.assertEqual((rc, self.events), (0, []))
        self.assertNotIn("not back", err)
        self.assert_back()

    def test_where_no_station_received_before_an_answer_is_enough(self):
        for name, before in (("it does not receive", self.not_receiving), ("no station", lambda: self.pc.stations.clear())):
            with self.subTest(name):
                self.set_up()
                before()
                rc, err = self.run_command()
                self.assertEqual(rc, 0)
                self.assertNotIn("not back", err)
                self.assert_back()


# It answers the questions of installer/program_link.py. Asked to close, it writes the file `closing` in its
# dataDirectory and ends once `may_end` stands there. It notes each start, and ends by itself after five minutes.
PROGRAM = r"""
#![windows_subsystem = "windows"]
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::{fs, process::exit, thread::sleep, time::Duration};

fn asked(stream: &mut TcpStream) -> Option<String> {
    let mut said = Vec::new();
    let mut part = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&said).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let head = head.to_lowercase();
            let length = head.split("content-length: ").nth(1).and_then(|l| l.lines().next()?.trim().parse().ok());
            if body.len() >= length.unwrap_or(0) {
                return Some(body.to_owned());
            }
        }
        match stream.read(&mut part) {
            Ok(count) if count > 0 => said.extend(&part[..count]),
            _ => return None,
        }
    }
}

fn main() {
    std::thread::spawn(|| {
        sleep(Duration::from_secs(300));
        exit(0);
    });
    let program = std::env::current_exe().unwrap();
    let data = program.ancestors().nth(3).unwrap().join("wsjt-rust");
    let mut starts = fs::OpenOptions::new().create(true).append(true).open(data.join("starts.txt")).unwrap();
    writeln!(starts, "{}", std::process::id()).unwrap();
    let settings = fs::read_to_string(data.join("shack_settings.json")).unwrap();
    let bind = settings.split('"').nth(3).unwrap().to_owned();
    let listener = loop {
        match TcpListener::bind(&bind) {
            Ok(listener) => break listener,
            Err(_) => sleep(Duration::from_millis(100)),
        }
    };
    let mut closing = false;
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let Some(body) = asked(&mut stream) else { continue };
        let of = |name: &str| body.split(&format!("\"{name}\": \"")).nth(1).and_then(|v| v.split('"').next());
        let to_close = body.contains("shack_close_answer");
        let result = match of("view") {
            _ if to_close => Some("{}".to_owned()),
            Some("shack_closing") => Some(closing.to_string()),
            _ if of("station") != Some("A") => None,
            Some("station_letter") => Some("\"A\"".to_owned()),
            Some("on_air" | "tune_on") => Some("false".to_owned()),
            Some("receive_ready" | "auto_on") => Some("true".to_owned()),
            Some("message_to_send" | "other_callsign") => Some("null".to_owned()),
            _ => None,
        };
        let status = if result.is_some() { 200 } else { 404 };
        let result = result.unwrap_or_else(|| "{}".to_owned());
        let said = format!(
            r#"{{"jsonrpc":"2.0","id":1,"result":{{"structuredContent":{{"v":1,"status":{status},"result":{result}}}}}}}"#
        );
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len());
        drop(stream);
        if to_close && !closing {
            closing = true;
            fs::write(data.join("closing"), "").unwrap();
            let may_end = data.join("may_end");
            std::thread::spawn(move || {
                while !may_end.exists() {
                    sleep(Duration::from_millis(50));
                }
                exit(0);
            });
        }
    }
}
"""

# The tool as a process of its own, on the folder argv[2]. Its Windows sees the programs of that folder alone, since the
# installed program may run on this PC, and the PC's serial ports are invented.
DRIVER = """
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import ic7300_radio as tool
import install
from installer.places import Places
from installer.windows import Windows

folder = Path(sys.argv[2])
local = folder / "Local"


class FolderWindows(Windows):
    def processes(self, name):
        return [p for p in super().processes(name) if p.path and folder in p.path.parents]


places = Places(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust", start_menu=folder / "menu.lnk",
                work=folder / "work", local=local)
tool.ports = lambda: {"COM3"}
sys.exit(tool.main(["--config", str(folder / "config.yaml"), "--", *sys.argv[3:]],
                   station=tool.Station(places, FolderWindows(), install.Clock())))
"""
# COMMAND: it says that it runs, and ends well once it may.
COMMAND = """
import pathlib, sys, time
folder = pathlib.Path(sys.argv[1])
(folder / "command runs").touch()
until = time.monotonic() + 300
while not (folder / "command may end").exists() and time.monotonic() < until:
    time.sleep(0.05)
"""
HANGS = 120         # seconds after which a test gives up


class InTheJobObject(unittest.TestCase):
    """The tool inside `processes.execute(..., alone=True)` of the harness in use, as the gate runs a suite."""

    @classmethod
    def setUpClass(cls):
        cls.built = Path(tempfile.mkdtemp(prefix="ic7300-radio-"))
        cls.addClassCleanup(remove_folder, cls.built)
        (cls.built / "main.rs").write_text(PROGRAM, encoding="utf-8")
        subprocess.run(["rustc", "--edition", "2021", "-o", "wsjt-rust.exe", "main.rs"], cwd=cls.built, check=True)

    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="ic7300-radio-")).resolve()
        self.addCleanup(remove_folder, self.folder)
        local = self.folder / "Local"
        self.places = Places(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust",
                             start_menu=self.folder / "menu.lnk", work=self.folder / "work",
                             local=local)
        self.places.program_folder.mkdir(parents=True)
        self.places.data.mkdir()
        (self.folder / "temp").mkdir()
        shutil.copy(self.built / "wsjt-rust.exe", self.places.program)
        shutil.copy(SETTINGS / "tools" / "installer" / "start.ps1", self.places.program_folder)
        with socket.create_server(("127.0.0.1", 0)) as free:
            bind = f"127.0.0.1:{free.getsockname()[1]}"
        (self.places.data / "shack_settings.json").write_text(json.dumps({"web_bind": bind}), encoding="utf-8")
        entry = {**ENTRY, "live_folder": str(self.folder / "live")}
        (self.folder / "config.yaml").write_text(yaml.safe_dump({"radio_runs": {"ic7300": entry}}), encoding="utf-8")
        (self.folder / "driver.py").write_text(DRIVER, encoding="utf-8")
        self.windows, self.said = windows.Windows(), io.BytesIO()
        self.addCleanup(self.end_all)
        first = subprocess.Popen([str(self.places.program)], cwd=self.places.program_folder)
        self.addCleanup(first.wait)
        self.addCleanup(first.kill)
        self.first = first.pid
        self.wait_for(lambda: self.starts() == [self.first], "the program runs")

    # What runs. Each is one of this test: its folder stands in its path or in its command line.

    def programs(self):
        return [p for p in self.windows.processes("wsjt-rust.exe") if windows.is_installed(p, self.places)]

    def outside(self):
        """The pids of the process that starts the program again."""
        said = self.windows._powershell(
            "Get-CimInstance Win32_Process -Filter \"Name LIKE 'py%'\" | Where-Object { $_.CommandLine -and"
            " $_.CommandLine.Contains($env:TEST_FOLDER) -and $_.CommandLine.Contains('do_duty') }"
            " | ForEach-Object { $_.ProcessId }", TEST_FOLDER=self.folder)
        return [int(pid) for pid in said.split()]

    def end_all(self):
        """The process outside first, as it would start the program once more."""
        for process in filter(None, map(windows._process, self.outside())):
            self.windows.end_by_force(process)
        for process in self.programs():
            self.windows.end_by_force(process)

    def starts(self):
        path = self.places.data / "starts.txt"
        return [int(pid) for pid in path.read_text(encoding="utf-8").split()] if path.exists() else []

    def wait_for(self, holds, what):
        until = time.monotonic() + HANGS
        while not (found := holds()):
            self.assertLess(time.monotonic(), until, f"not in its time: {what}\n{self.said.getvalue().decode(errors='replace')}")
            time.sleep(0.1)
        return found

    # The run

    def begin(self, limit_when=None):
        """Run the tool. Its time limit comes once `limit_when` holds, or never."""
        began = time.monotonic()

        def paused():       # seconds that do not count: all, until the moment of the test
            return 0 if limit_when and limit_when() or time.monotonic() - began > HANGS else 2 * HANGS
        env = {**os.environ, "HARNESS_DEVICE": "IC-7300",
               **dict.fromkeys(("TMPDIR", "TEMP", "TMP"), str(self.folder / "temp"))}
        argv = [sys.executable, str(self.folder / "driver.py"), str(TOOL.parent), str(self.folder),
                sys.executable, "-c", COMMAND, str(self.folder)]
        self.result = []
        self.run = threading.Thread(daemon=True, target=lambda: self.result.append(processes.execute(
            argv, sink=self.said, limit=1, alone=True, stop=threading.Event(), paused=paused, env=env)))
        self.run.start()

    def end(self):
        """The exit code the harness gives the run."""
        self.run.join(2 * HANGS)
        self.assertTrue(self.result, "the run ends")
        return self.result[0]

    def said_in(self, folder, name):
        return (folder / name).exists()

    def assert_runs_again(self):
        """One other process of the program runs, it was started once, and what started it is gone."""
        self.wait_for(lambda: len(self.starts()) == 2, "the program is started again")
        self.wait_for(lambda: not self.outside(), "the process that starts the program ends")
        self.assertEqual(list((self.folder / "temp").glob("wsjt-rust-radio-*")), [], "its folder is removed")
        self.assertEqual([p.pid for p in self.programs()], self.starts()[1:])
        self.assertNotEqual(self.starts()[1], self.first)

    def test_after_a_pass_the_exit_is_that_of_the_command_and_the_program_runs_on(self):
        (self.places.data / "may_end").touch()
        self.begin()
        self.wait_for(lambda: self.said_in(self.folder, "command runs"), "the command runs")
        self.assertEqual((self.programs(), self.starts()), ([], [self.first]), "the program has ended for the command")
        self.assertTrue(self.outside(), "the process that starts the program again stands there")
        self.assertEqual(len(list((self.folder / "temp").glob("wsjt-rust-radio-*"))), 1, "and has its folder")
        (self.folder / "command may end").touch()
        self.assertEqual(self.end()[0], 0, (self.result, self.said.getvalue().decode(errors="replace")))
        self.assert_runs_again()

    def test_at_the_time_limit_in_the_command_the_program_runs_again(self):
        (self.places.data / "may_end").touch()
        self.begin(limit_when=lambda: self.said_in(self.folder, "command runs"))
        self.assertEqual(self.end()[0], processes.TIMED_OUT, self.said.getvalue().decode(errors="replace"))
        self.assertTrue(self.said_in(self.folder, "command runs"))
        self.assert_runs_again()

    def test_at_the_time_limit_in_the_wait_for_the_closing_the_program_runs_again_once_it_has_ended(self):
        self.begin(limit_when=lambda: self.said_in(self.places.data, "closing"))
        self.assertEqual(self.end()[0], processes.TIMED_OUT, self.said.getvalue().decode(errors="replace"))
        self.assertTrue(self.said_in(self.places.data, "closing"))
        self.assertEqual([p.pid for p in self.programs()], [self.first], "it still closes")
        self.assertTrue(self.outside(), "the process that starts the program again outlives the run")
        self.assertFalse(self.said_in(self.folder, "command runs"))
        (self.places.data / "may_end").touch()
        self.assert_runs_again()


if __name__ == "__main__":
    unittest.main()
