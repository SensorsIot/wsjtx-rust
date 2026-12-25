"""project-settings/tools/band_simulator.py, the FT-8 Band Simulator around a suite's tests: each
test runs with the band in its mode, the band is stopped after each run, also after an error, a
band that cannot be prepared makes the run INCONCLUSIVE (77), a test that fails stays a FAIL, and
a loss in the band's sound fails a run whose tests passed, and an error of the simulator in its
sound makes the run INCONCLUSIVE. The PSK Reporter simulator does the command's lines `TESTER:` and
is stopped at the end.

The test programs are Python scripts that list and run nothing; a stand-in of the band simulator's
module, or of its MCP session, records the calls, and settings files stand in a temporary folder. The run through cargo's
runner variable needs rustc. No simulator, audio device, station, radio or network but a listener
on 127.0.0.1. The sound itself is tested in test_band_sound.py.
"""
import asyncio
import contextlib
import importlib.util
import io
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "project-settings" / "tools" / "band_simulator.py"
spec = importlib.util.spec_from_file_location("band_simulator", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

FT8 = "program::tc_005_008_simulator::the_program_on_the_simulators"
FT4 = "program::tc_000_001_ft4_simulator::a_qso_in_ft4"
SETTING = {"prepare": {"dut_call": "K1ABC"}, "server": {"command": "x", "args": ["x/simulator.py"]}}
RUN = ["prepare", "start", "stop", "close"]
# A test program that selects its tests as libtest does: a name filter or a --skip matches a
# substring of a test's path, or the whole path under --exact, given once. It lists them at
# --list, else writes the tests it ran; a test whose name holds `fails` fails.
PROGRAM = """import json, sys
names, args = json.loads(sys.argv[1]), sys.argv[3:]
if args.count("--exact") > 1:
    sys.exit("error: Option 'exact' given more than once")
filters, skips, i = [], [], 0
while i < len(args):
    if args[i] == "--skip":
        skips.append(args[i + 1])
        i += 1
    elif not args[i].startswith("-"):
        filters.append(args[i])
    i += 1
match = (lambda f, n: f == n) if "--exact" in args else (lambda f, n: f in n)
chosen = [n for n in names if (not filters or any(match(f, n) for f in filters)) and not any(match(s, n) for s in skips)]
if "--list" in args:
    print("\\n".join(f"{n}: test" for n in chosen) + "\\n\\n0 benchmarks")
else:
    open(sys.argv[2], "a").write(json.dumps(chosen) + "\\n")
    sys.exit(101 if any("fails" in n for n in chosen) else 0)
"""


def python(code):
    return [sys.executable, "-c", code]


class Band:
    """A stand-in of the simulator's module band_runtime and of its one band: records each call.
    `stations` is the frequency of each station by its call; `takes` is what becomes of the
    stations given back to it; `lost` is why its sound is lost, `fault` its own error in it."""

    def __init__(self, events=(), stations=None, takes=lambda stations: stations, lost=None, fault=None,
                 starts=True):
        self.calls, self.records, self.takes, self.starts = [], list(events), takes, starts
        self.lost, self.fault = lost, fault
        self.stations = [{"call": c, "frequency_hz": f} for c, f in (stations or {}).items()]

    def BandRuntime(self, root, audio):     # noqa: N802 (the simulator's name)
        self.root, self.audio = root, audio
        return self

    def devices(self, audio):
        assert audio is self.audio
        return {"inputs": [{"device_key": "in"}], "outputs": [{"device_key": "out"}]}

    def prepare(self, **values):
        self.calls.append(("prepare", values))
        return {"band": {"stations": self.takes(values["stations"]) if "stations" in values else self.stations}}

    def start(self, *keys):
        self.calls.append(("start", keys))
        if not self.starts:
            raise RuntimeError("no start")

    def events(self, cursor, _limit):     # one event a call, as if the band made one at a time
        return {"records": self.records[cursor:cursor + 1], "next": cursor + 1}

    def stop(self):
        self.calls.append(("stop", None))
        self.audio.lost, self.audio.fault = self.lost, self.fault

    def close(self):
        self.calls.append(("close", None))

    def names(self):
        return [name for name, _ in self.calls]

    def prepared(self):
        return [values for name, values in self.calls if name == "prepare"]


class Runner(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="band-simulator-")
        self.addCleanup(self.dir.cleanup)
        self.program = Path(self.dir.name) / "program.py"
        self.program.write_text(PROGRAM, encoding="utf-8")
        self.runs = Path(self.dir.name) / "runs.txt"

    def argv(self, names, *args):
        return [sys.executable, str(self.program), json.dumps(names), str(self.runs), *args]

    def ran(self):
        return [json.loads(line) for line in self.runs.read_text().splitlines()] if self.runs.exists() else []

    def run_with(self, band, argv):
        with mock.patch.object(tool, "simulator", lambda _server: band):
            return tool.runner(SETTING, argv)

    def modes(self, band):
        return [values["mode"] for values in band.prepared()]

    def test_each_test_runs_with_the_band_in_its_mode_and_the_band_stops_after_each(self):
        band = Band()
        self.assertEqual(self.run_with(band, self.argv([FT8, FT4], "--ignored")), 0)
        self.assertEqual(self.ran(), [[FT8], [FT4]])
        self.assertEqual(band.names(), RUN * 2)
        self.assertEqual(self.modes(band), ["FT8", "FT4"])
        self.assertEqual(band.prepared()[0], {"dut_call": "K1ABC", "mode": "FT8"})
        self.assertIn(("start", ("in", "out")), band.calls)
        self.assertFalse(band.root.exists(), "the band's own files are gone")

    def test_a_station_below_the_lowest_frequency_is_prepared_anew_at_it_and_no_other_moves(self):
        band = Band(stations={"XF4TMJ": 200, "W1AW": 299.9, "A2XAA": 300, "D2UY": 450})
        self.assertEqual(self.run_with(band, self.argv([FT4])), 0)
        self.assertEqual(band.names(), ["prepare", *RUN])
        self.assertEqual({s["call"]: s["frequency_hz"] for s in band.prepared()[1]["stations"]},
                         {"XF4TMJ": 300, "W1AW": 300, "A2XAA": 300, "D2UY": 450})
        self.assertEqual({k: v for k, v in band.prepared()[1].items() if k != "stations"}, band.prepared()[0])

    def test_stations_the_simulator_does_not_take_back_stay_as_it_makes_them(self):
        def refuses(_stations):
            raise ValueError("no stations")
        for takes in (refuses, lambda _s: [{"call": "XF4TMJ", "frequency_hz": 200}], lambda _s: [{"call": "W1AW", "frequency_hz": 300}]):
            band, err = Band(stations={"XF4TMJ": 200}, takes=takes), io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(self.run_with(band, self.argv([FT4])), 0)
            self.assertEqual(band.names(), ["prepare", "prepare", *RUN])
            self.assertEqual(band.prepared()[2], band.prepared()[0])
            self.assertIn("the stations stay below 300 Hz", err.getvalue())

    def test_a_test_whose_name_holds_another_modes_test_name_runs_in_its_own_mode(self):
        band, ft8, ft4 = Band(), "m::a_qso", "m::a_qso_in_ft4"
        self.assertEqual(self.run_with(band, self.argv([ft8, ft4], "--ignored")), 0)
        self.assertEqual(self.ran(), [[ft8], [ft4]])
        self.assertEqual(self.modes(band), ["FT8", "FT4"])

    def test_a_name_filter_of_the_command_narrows_each_mode_and_an_exact_one_holds(self):
        self.assertEqual(self.run_with(Band(), self.argv([FT8, FT4, "m::other"], "tc_")), 0)
        self.assertEqual(self.ran(), [[FT8], [FT4]])
        self.assertEqual(self.run_with(Band(), self.argv([FT8, FT4], "--exact", FT4)), 0)
        self.assertEqual(self.ran()[2:], [[FT4]])

    def test_a_test_whose_name_holds_ft4_in_any_case_runs_in_ft4(self):
        self.assertEqual(tool.mode_of("program::TC_000_001_FT4_simulator::x"), "FT4")
        self.assertEqual(tool.mode_of(FT4), "FT4")
        self.assertEqual(tool.mode_of(FT8), "FT8")

    def test_a_listing_and_a_program_without_tests_run_without_a_band(self):
        band = Band()
        self.assertEqual(self.run_with(band, self.argv([FT8], "--list")), 0)
        self.assertEqual(self.run_with(band, self.argv([], "--ignored")), 0)
        self.assertEqual(band.calls, [])
        self.assertEqual(self.ran(), [[]])

    def test_a_failing_test_fails_the_run_is_reported_and_the_other_mode_still_runs(self):
        band, said = Band(), Path(self.dir.name) / "report.txt"
        with mock.patch.dict(os.environ, {tool.REPORT: str(said)}):
            rc = self.run_with(band, self.argv([FT8 + "_fails", FT4 + "_fails"]))
        self.assertEqual(rc, 101)
        self.assertEqual(len(self.ran()), 2)
        self.assertEqual(band.names().count("stop"), 2)
        self.assertEqual(said.read_text().splitlines(), [f"failed: {sys.executable} exit 101"] * 2)

    def test_a_mode_that_fails_before_one_that_passes_fails_the_run(self):
        self.assertEqual(self.run_with(Band(), self.argv([FT8 + "_fails", FT4])), 101)
        self.assertEqual(self.ran(), [[FT8 + "_fails"], [FT4]])

    def test_a_loss_in_the_sound_fails_a_run_whose_tests_passed_and_is_reported(self):
        said, err = Path(self.dir.name) / "report.txt", io.StringIO()
        with mock.patch.dict(os.environ, {tool.REPORT: str(said)}), contextlib.redirect_stderr(err):
            self.assertEqual(self.run_with(Band(lost="block 7 came changed"), self.argv([FT8])), 1)
        self.assertEqual(said.read_text().splitlines(), [f"failed: {sys.executable} exit 1"])
        self.assertIn("block 7 came changed", err.getvalue())

    # The program loses the band's sound with it, so its tests may fail for no fault of their own.
    def test_an_error_of_the_simulator_in_its_sound_makes_passed_and_failed_tests_inconclusive(self):
        said = Path(self.dir.name) / "report.txt"
        for name in (FT8, FT8 + "_fails"):
            with self.subTest(name=name), mock.patch.dict(os.environ, {tool.REPORT: str(said)}):
                band = Band(fault="RuntimeError('no band')")
                with self.assertRaisesRegex(tool.Unprepared, "the sound of the band in FT8.*no band"):
                    self.run_with(band, self.argv([name]))
                self.assertEqual(band.names(), RUN)
        self.assertFalse(said.exists(), "no test program is reported as failed")

    def test_a_band_that_does_not_start_leaves_the_tests_unrun_and_is_closed(self):
        band = Band(starts=False)
        with self.assertRaisesRegex(tool.Unprepared, "the band in FT8.*no start"):
            self.run_with(band, self.argv([FT8]))
        self.assertEqual(band.names(), ["prepare", "start", "close"])
        self.assertEqual(self.ran(), [])


class WithBand(unittest.TestCase):
    def with_band(self, band, argv):
        err = io.StringIO()
        with mock.patch.object(tool, "simulator", lambda _server: band), contextlib.redirect_stderr(err):
            return tool.with_band(SETTING, "FT4", argv), err.getvalue()

    def test_each_event_of_the_band_is_written_once_in_order_while_the_tests_run(self):
        band = Band(events=[{"kind": "transcript", "text": f"K1ABC W{i}XYZ"} for i in range(3)])
        with mock.patch.object(tool, "EVENT_SECONDS", 0.05):
            rc, err = self.with_band(band, python("import time; time.sleep(0.5)"))
        self.assertEqual(rc, 0)
        lines = [line for line in err.splitlines() if line.startswith("band_simulator: event ")]
        self.assertEqual([json.loads(line.split(" ", 2)[2])["text"] for line in lines],
                         ["K1ABC W0XYZ", "K1ABC W1XYZ", "K1ABC W2XYZ"])
        self.assertEqual(band.names(), RUN)

    def test_events_that_cannot_be_read_leave_the_run_and_its_exit_code(self):
        band = Band()
        band.events = mock.Mock(side_effect=RuntimeError("no events"))
        rc, err = self.with_band(band, python("import sys; sys.exit(5)"))
        self.assertEqual(rc, 5)
        self.assertIn("events cannot be read: no events", err)
        self.assertEqual(band.names(), RUN)

    def test_the_band_stops_after_an_error_of_the_run(self):
        band = Band()
        with self.assertRaises(OSError):
            self.with_band(band, [str(Path(tempfile.gettempdir()) / "missing-program.exe")])
        self.assertEqual(band.names(), RUN)

    def test_the_program_gets_the_address_of_the_sound_and_nothing_of_the_simulators_environment(self):
        code = (f"import os, socket; host, port = os.environ[{tool.SOUND!r}].split(':');"
                " socket.create_connection((host, int(port)), 5).close();"
                " assert 'FT8_SIM_TEST' not in os.environ")
        band = Band()

        def simulator(_server):
            os.environ["FT8_SIM_TEST"] = "x"
            return band
        with mock.patch.dict(os.environ), mock.patch.object(tool, "simulator", simulator):
            self.assertEqual(tool.with_band(SETTING, "FT8", python(code)), 0)


class Simulator(unittest.TestCase):
    def test_the_module_comes_from_the_folder_of_the_servers_program_with_its_environment(self):
        with tempfile.TemporaryDirectory(prefix="band-simulator-") as folder:
            (Path(folder) / "band_runtime.py").write_text("import os\nSEEN = os.environ['FT8_SIM_TEST']\n", encoding="utf-8")
            server = {"args": [str(Path(folder) / "simulator.py")], "env": {"FT8_SIM_TEST": "given"}}
            with mock.patch.dict(os.environ), mock.patch.object(sys, "path", list(sys.path)), mock.patch.dict(sys.modules):
                self.assertEqual(tool.simulator(server).SEEN, "given")


class Command(unittest.TestCase):
    """The tool as the suites call it, on settings whose server is this Python."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="band-simulator-")
        self.addCleanup(self.dir.cleanup)

    def config(self, folder=None, command=sys.executable):
        folder = Path(folder or self.dir.name)
        folder.mkdir(exist_ok=True)
        mcp = folder / "station.json"
        server = {"command": command, "args": [str(folder / "simulator.py")]}
        mcp.write_text(json.dumps({"mcpServers": {"band": server}}), encoding="utf-8")
        config = folder / "config.yaml"
        config.write_text(yaml.safe_dump({"simulator_runs": {"band": {"mcp": str(mcp), "server": "band", "prepare": {}}}}),
                          encoding="utf-8")
        return config

    def run_tool(self, config, *argv, **env):
        return subprocess.run([sys.executable, str(TOOL), "--config", str(config), *argv],
                              capture_output=True, text=True, timeout=120, env={**os.environ, **env})

    def test_a_simulator_that_cannot_be_loaded_is_inconclusive_and_the_report_names_it(self):
        marker = Path(self.dir.name) / "report.txt"
        r = self.run_tool(self.config(), "runner", sys.executable, "-c", "print('program::one_test: test')", "--ignored",
                          **{tool.REPORT: str(marker)})
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("unprepared: the band in FT8", marker.read_text(encoding="utf-8"))

    def reporting(self, *lines):
        """A command that checks it has cargo's runner, writes these lines to the report and fails."""
        return ("import os, sys; runner = [v for k, v in os.environ.items()"
                " if k.startswith('CARGO_TARGET_') and k.endswith('_RUNNER')]; assert runner, 'no runner';"
                f" open(os.environ[{tool.REPORT!r}], 'a').write({''.join(line + chr(10) for line in lines)!r});"
                " sys.exit(101)")

    def test_a_run_whose_runner_could_not_prepare_its_band_is_inconclusive(self):
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c",
                          self.reporting("unprepared: the band in FT8: no simulator"))
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("no simulator", r.stderr)

    def test_a_test_program_that_failed_stays_a_fail_beside_an_unprepared_band(self):
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c",
                          self.reporting("failed: program.exe exit 101", "unprepared: the band in FT4: no simulator"))
        self.assertEqual(r.returncode, 101, r.stderr)

    def test_a_run_that_fails_with_its_bands_prepared_stays_a_fail(self):
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c", "import sys; sys.exit(101)")
        self.assertEqual(r.returncode, 101, r.stderr)

    def test_a_path_with_a_space_cannot_be_cargos_runner(self):
        r = self.run_tool(self.config(Path(self.dir.name) / "with space"), "band", "--", sys.executable, "-c", "pass")
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertIn("space", r.stderr)

    def test_a_band_simulator_whose_python_is_not_there_is_inconclusive(self):
        config = self.config(command=str(Path(self.dir.name) / "python.exe"))
        r = self.run_tool(config, "band", "--", sys.executable, "-c", "pass")
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)

    def test_a_setting_without_its_server_is_a_fault_of_the_suite(self):
        config = self.config()
        data = yaml.safe_load(config.read_text(encoding="utf-8"))
        data["simulator_runs"]["band"]["server"] = "other"
        config.write_text(yaml.safe_dump(data), encoding="utf-8")
        r = self.run_tool(config, "band", "--", sys.executable, "-c", "pass")
        self.assertEqual(r.returncode, 2, r.stderr)

    def test_the_command_gets_no_variable_of_the_real_radio(self):
        code = "import os; print(sorted(k for k in os.environ if 'TEST_RADIO' in k.upper() or 'TEST_IC7300' in k.upper()))"
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c", code,
                          WSJT_RUST_TEST_RADIO_PORT="COM3", WSJT_RUST_TEST_IC7300_PLAY="{codec}")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("[]", r.stdout)


class Pskr(unittest.TestCase):
    """The PSK Reporter simulator with a stand-in of the MCP session and of its answer to the probe."""

    PROBE = ("127.0.0.1", 1883, b"", b"")

    def setUp(self):
        self.calls, self.refuses, self.ended = [], {}, False
        self.out, self.err = io.StringIO(), io.StringIO()

    @contextlib.asynccontextmanager
    async def opened(self, server):
        async def call(name, **values):
            self.calls.append((name, values))
            if self.refuses.get(name, 0):      # so many times
                self.refuses[name] -= 1
                raise RuntimeError(f"{name}: no")
        try:
            yield call
        finally:
            self.ended = True

    def run_with(self, *steps, command=None, silence=lambda *probe: None, end="", spot_seconds=0.05):
        """The exit code of a command that writes each of `steps`, a line or the seconds it waits."""
        code = ["import sys, time"]
        for step in steps:
            code.append(f"time.sleep({step})" if isinstance(step, float) else
                        f"print({step!r}, file=sys.stderr, flush=True)")
        with (mock.patch.object(tool, "SPOT_SECONDS", spot_seconds), contextlib.redirect_stdout(self.out),
              contextlib.redirect_stderr(self.err)):
            return asyncio.run(tool.with_pskr(SETTING, self.PROBE, silence, command or python("\n".join([*code, end])),
                                              dict(os.environ), self.opened))

    def names(self):
        """The calls in their order, a repeated one once."""
        names = [name for name, _ in self.calls]
        return [n for i, n in enumerate(names) if names[i - 1:i] != [n]]

    def test_each_line_is_done_in_its_order_and_the_simulator_stops_at_the_end(self):
        rc = self.run_with("TESTER: pskr_start", "TESTER: pskr_spot", 0.5, "TESTER: pskr_stop", "TESTER: pskr_start")
        self.assertEqual(rc, 0, self.err.getvalue())
        # The first line finds it running, the last one starts it again after the stop.
        self.assertEqual(self.names(), ["pskr_start", "pskr_spot", "pskr_stop", "pskr_start", "pskr_stop"])
        self.assertEqual(self.calls[0], ("pskr_start", {"port": 1883}))
        self.assertIn(("pskr_spot", {"sender_call": "HB9BLA", "sender_grid": "JN37VL", "receiver_call": "K1ABC",
                                     "receiver_grid": "FN42", "frequency_hz": 14075500, "snr_db": -12, "mode": "FT8",
                                     "band": "20m"}), self.calls)
        self.assertIn("TESTER: pskr_spot", self.err.getvalue())
        self.assertIn("band_simulator: pskr_spot: done", self.out.getvalue())
        self.assertTrue(self.ended)

    def test_the_spot_repeats_until_the_next_line_and_ends_there(self):
        for following in ("TESTER: pskr_start", "TESTER: something else"):
            with self.subTest(following=following):
                self.calls.clear()
                self.run_with("TESTER: pskr_spot", 0.5, following, 3.0)
                repeated = [name for name, _ in self.calls].count("pskr_spot")
                self.assertGreaterEqual(repeated, 2)
                # Some 10 before the line; the 3 s after it would hold some 60 more.
                self.assertLess(repeated, 40)
                self.assertEqual(self.names(), ["pskr_start", "pskr_spot", "pskr_stop"])

    def test_the_spot_is_published_at_once_and_ends_with_the_command(self):
        self.run_with("TESTER: pskr_spot", 0.5, spot_seconds=60)
        self.assertEqual([name for name, _ in self.calls], ["pskr_start", "pskr_spot", "pskr_stop"])

    def test_the_spot_comes_again_within_5_seconds(self):
        self.assertLess(tool.SPOT_SECONDS, 5)

    def test_an_unknown_line_is_said_and_nothing_is_done(self):
        self.assertEqual(self.run_with("TESTER: pskr_dance"), 0)
        self.assertIn("NOT KNOWN: pskr_dance", self.out.getvalue())
        self.assertEqual(self.names(), ["pskr_start", "pskr_stop"])

    def test_the_output_passes_through_and_the_exit_code_too(self):
        rc = self.run_with("said on stderr", end="sys.stdout.write('without an end'); sys.exit(77)")
        self.assertEqual(rc, 77)
        self.assertIn("without an end", self.out.getvalue())
        self.assertIn("said on stderr", self.err.getvalue())

    def test_an_answer_never_stands_inside_a_line_of_the_command(self):
        # libtest writes a test's name before it runs and its result after it, on one line.
        self.run_with(end="sys.stdout.write('test one ... '); sys.stdout.flush();"
                          " print('TESTER: pskr_stop', file=sys.stderr, flush=True); time.sleep(0.5); print('FAILED')")
        lines = self.out.getvalue().splitlines()
        self.assertIn("test one ... FAILED", lines)
        self.assertIn("band_simulator: pskr_stop: done", lines)

    def test_a_line_passes_before_the_command_ends(self):
        shown, told = io.StringIO(), []
        read, write = os.pipe()
        passing = threading.Thread(target=tool.pass_through, args=(open(read, "rb"), shown, told.append))
        passing.start()
        os.write(write, b"TESTER: pskr_stop\n")
        until = time.monotonic() + 10
        while not told and time.monotonic() < until:
            time.sleep(0.01)
        self.assertEqual((shown.getvalue(), told), ("TESTER: pskr_stop\n",) + (["TESTER: pskr_stop\n"],))
        os.close(write)
        passing.join(10)

    def test_a_step_the_simulator_refuses_is_said_and_the_command_goes_on(self):
        self.refuses = {"pskr_spot": 1, "pskr_stop": 1}
        rc = self.run_with("TESTER: pskr_spot", 0.5, "TESTER: pskr_stop", end="sys.exit(5)")
        self.assertEqual(rc, 5)
        self.assertIn("refused pskr_spot: pskr_spot: no", self.err.getvalue())
        self.assertIn("refused pskr_stop: pskr_stop: no", self.err.getvalue())
        self.assertEqual([name for name, _ in self.calls].count("pskr_stop"), 2, "it still ran at the end")

    def test_a_stop_refused_at_the_end_leaves_the_exit_code(self):
        self.refuses = {"pskr_stop": 1}
        self.assertEqual(self.run_with(end="sys.exit(5)"), 5)
        self.assertTrue(self.ended)

    def test_the_simulator_stops_after_an_error_of_the_command(self):
        with self.assertRaises(OSError):
            self.run_with(command=[str(Path(tempfile.gettempdir()) / "missing-program.exe")])
        self.assertEqual(self.names(), ["pskr_start", "pskr_stop"])
        self.assertTrue(self.ended)

    def test_the_command_and_the_simulator_end_when_the_run_is_interrupted(self):
        async def interrupted():
            run = asyncio.ensure_future(tool.with_pskr(SETTING, self.PROBE, lambda *probe: None, python(
                "import sys, time; print('TESTER: pskr_spot', flush=True); time.sleep(60)"), dict(os.environ), self.opened))
            while ("pskr_spot", tool.SPOT) not in self.calls:
                await asyncio.sleep(0.01)
            run.cancel()
            await run
        begun = time.monotonic()
        with contextlib.redirect_stdout(self.out), self.assertRaises(asyncio.CancelledError):
            asyncio.run(asyncio.wait_for(interrupted(), 30))
        self.assertLess(time.monotonic() - begun, 30)
        self.assertEqual(self.names(), ["pskr_start", "pskr_spot", "pskr_stop"])
        self.assertTrue(self.ended)

    def unprepared(self, marker, silence=lambda *probe: None):
        with self.assertRaises(tool.Unprepared) as raised:
            self.run_with(command=python(f"open({str(marker)!r}, 'w')"), silence=silence)
        self.assertFalse(marker.exists(), "the command does not run")
        return str(raised.exception)

    def test_a_start_that_fails_or_a_probe_without_an_answer_runs_nothing(self):
        with tempfile.TemporaryDirectory(prefix="band-simulator-") as folder:
            marker = Path(folder) / "ran.txt"
            with mock.patch.object(tool, "PROBE_SECONDS", 0.1):
                self.assertIn("nobody", self.unprepared(marker, lambda *probe: "nobody"))
            self.assertEqual(self.names(), ["pskr_start", "pskr_stop"])
            self.calls.clear()
            self.refuses = {"pskr_start": 1}
            self.assertIn("pskr_start: no", self.unprepared(marker))
            self.assertEqual(self.names(), ["pskr_start"])

    def test_a_simulator_that_still_starts_is_asked_again(self):
        whys = ["still starting", None]
        self.assertEqual(self.run_with(silence=lambda *probe: whys.pop(0)), 0)
        self.assertEqual(whys, [])

    def test_the_probe_is_the_one_of_the_settings_and_the_exit_code_is_77(self):
        with socket.create_server(("127.0.0.1", 0)) as server:
            port = server.getsockname()[1]
        with tempfile.TemporaryDirectory(prefix="band-simulator-") as folder:
            config = Path(folder) / "config.yaml"
            config.write_text(yaml.safe_dump({"simulator_answers": {tool.PSKR: {
                "tcp": f"127.0.0.1:{port}", "send": "10", "expect": "20"}}}), encoding="utf-8")
            setting = {**SETTING, "server": {"command": sys.executable}}
            with (mock.patch.object(tool, "settings", lambda config: setting), mock.patch.object(tool, "PROBE_SECONDS", 0.1),
                  mock.patch.object(tool.pskr, "__defaults__", (self.opened,)), contextlib.redirect_stderr(self.err)):
                rc = tool.main(["--config", str(config), "pskr", "--", sys.executable, "-c", "pass"])
                self.assertEqual(rc, tool.INCONCLUSIVE, self.err.getvalue())
                self.assertIn(f"no answer at 127.0.0.1:{port}", self.err.getvalue())
                self.assertEqual(self.calls, [("pskr_start", {"port": port}), ("pskr_stop", {})])
                config.write_text("simulator_answers: {}", encoding="utf-8")
                rc = tool.main(["--config", str(config), "pskr", "--", sys.executable, "-c", "pass"])
                self.assertEqual(rc, 2, "a probe the settings do not describe is a fault of the suite")

    def test_only_this_way_reads_the_probe(self):
        code = (f"import sys; sys.path.insert(0, {str(TOOL.parent)!r}); import band_simulator;"
                " sys.exit('simulator_ready' in sys.modules)")
        self.assertEqual(subprocess.run(python(code)).returncode, 0)


if __name__ == "__main__":
    unittest.main()
