"""project-settings/tools/band_simulator.py, the FT-8 Band Simulator around a suite's tests: each
test runs with the band in its mode, the band is stopped after each run, also after an error, a
band that cannot be prepared makes the run INCONCLUSIVE (77) and a test that fails stays a FAIL. The
PSK Reporter simulator does the command's lines `TESTER:` and is stopped at the end.

The test programs are Python scripts that list and run nothing; a stand-in of the band
simulator's MCP session records the calls, and settings files stand in a temporary folder. The
run through cargo's runner variable needs rustc. No simulator, audio device, station, radio or
network.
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
import types
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "project-settings" / "tools" / "band_simulator.py"
spec = importlib.util.spec_from_file_location("band_simulator", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

FT8 = "program::tc_005_008_simulator::the_program_on_the_simulators"
FT4 = "program::tc_000_001_ft4_simulator::a_qso_in_ft4"
DEVICES = {"inputs": [{"device_key": "in", "host_api": "Windows WASAPI", "name": "hears"}],
           "outputs": [{"device_key": "out", "host_api": "Windows WASAPI", "name": "plays"},
                       {"device_key": "mme", "host_api": "MME", "name": "plays"}]}
SETTING = {"hears": "hears", "plays": "plays", "prepare": {"dut_call": "K1ABC"}, "server": {"command": "x"}}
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


class Session:
    """A stand-in of the MCP session: records each call; `devices` is what band_devices gives,
    `stations` the frequency of each station band_prepare gives, by its call."""

    def __init__(self, devices=DEVICES, events=(), stations=None):
        self.calls, self.devices, self.events = [], devices, list(events)
        self.stations = [{"call": c, "frequency_hz": f} for c, f in (stations or {}).items()]

    @contextlib.asynccontextmanager
    async def opened(self, server):
        async def call(name, **values):
            self.calls.append((name, values))
            if name == "band_events":     # one event a call, as if the band made one at a time
                cursor = values["cursor"]
                return {"records": self.events[cursor:cursor + 1], "next": cursor + 1}
            if name == "band_prepare":
                return {"band": {"stations": self.stations}}
            return self.devices if name == "band_devices" else {}
        yield call

    def names(self):
        return [name for name, _ in self.calls if name not in ("band_devices", "band_events")]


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

    def modes(self, session):
        return [values["mode"] for name, values in session.calls if name == "band_prepare"]

    def test_each_test_runs_with_the_band_in_its_mode_and_the_band_stops_after_each(self):
        session = Session()
        rc = tool.runner(SETTING, self.argv([FT8, FT4], "--ignored"), session.opened)
        self.assertEqual(rc, 0)
        self.assertEqual(self.ran(), [[FT8], [FT4]])
        self.assertEqual(session.names(), ["band_prepare", "band_start", "band_stop"] * 2)
        self.assertEqual(self.modes(session), ["FT8", "FT4"])
        self.assertIn(("band_prepare", {"dut_call": "K1ABC", "mode": "FT8"}), session.calls)
        self.assertIn(("band_start", {"input_device_key": "in", "output_device_key": "out"}), session.calls)

    def test_a_station_below_the_lowest_frequency_moves_to_it_before_the_band_starts_and_no_other(self):
        session = Session(stations={"XF4TMJ": 200, "W1AW": 299.9, "A2XAA": 300, "D2UY": 450})
        self.assertEqual(tool.runner(SETTING, self.argv([FT4]), session.opened), 0)
        self.assertEqual(session.names(), ["band_prepare", "station_configure", "station_configure",
                                           "band_start", "band_stop"])
        self.assertEqual([values for name, values in session.calls if name == "station_configure"],
                         [{"call": c, "fields": {"frequency_hz": 300}} for c in ("XF4TMJ", "W1AW")])

    def test_a_test_whose_name_holds_another_modes_test_name_runs_in_its_own_mode(self):
        session, ft8, ft4 = Session(), "m::a_qso", "m::a_qso_in_ft4"
        self.assertEqual(tool.runner(SETTING, self.argv([ft8, ft4], "--ignored"), session.opened), 0)
        self.assertEqual(self.ran(), [[ft8], [ft4]])
        self.assertEqual(self.modes(session), ["FT8", "FT4"])

    def test_a_name_filter_of_the_command_narrows_each_mode_and_an_exact_one_holds(self):
        session = Session()
        self.assertEqual(tool.runner(SETTING, self.argv([FT8, FT4, "m::other"], "tc_"), session.opened), 0)
        self.assertEqual(self.ran(), [[FT8], [FT4]])
        self.assertEqual(tool.runner(SETTING, self.argv([FT8, FT4], "--exact", FT4), session.opened), 0)
        self.assertEqual(self.ran()[2:], [[FT4]])

    def test_a_test_whose_name_holds_ft4_in_any_case_runs_in_ft4(self):
        self.assertEqual(tool.mode_of("program::TC_000_001_FT4_simulator::x"), "FT4")
        self.assertEqual(tool.mode_of(FT4), "FT4")
        self.assertEqual(tool.mode_of(FT8), "FT8")

    def test_a_listing_and_a_program_without_tests_run_without_a_band(self):
        session = Session()
        self.assertEqual(tool.runner(SETTING, self.argv([FT8], "--list"), session.opened), 0)
        self.assertEqual(tool.runner(SETTING, self.argv([], "--ignored"), session.opened), 0)
        self.assertEqual(session.calls, [])
        self.assertEqual(self.ran(), [[]])

    def test_a_failing_test_fails_the_run_is_reported_and_the_other_mode_still_runs(self):
        session, said = Session(), Path(self.dir.name) / "report.txt"
        with mock.patch.dict(os.environ, {tool.REPORT: str(said)}):
            rc = tool.runner(SETTING, self.argv([FT8 + "_fails", FT4 + "_fails"]), session.opened)
        self.assertEqual(rc, 101)
        self.assertEqual(len(self.ran()), 2)
        self.assertEqual(session.names().count("band_stop"), 2)
        self.assertEqual(said.read_text().splitlines(), [f"failed: {sys.executable} exit 101"] * 2)

    def test_a_mode_that_fails_before_one_that_passes_fails_the_run(self):
        session = Session()
        self.assertEqual(tool.runner(SETTING, self.argv([FT8 + "_fails", FT4]), session.opened), 101)
        self.assertEqual(self.ran(), [[FT8 + "_fails"], [FT4]])

    def test_each_event_of_the_band_is_written_once_in_order_while_the_tests_run(self):
        session = Session(events=[{"kind": "transcript", "text": f"K1ABC W{i}XYZ"} for i in range(3)])
        err = io.StringIO()
        with mock.patch.object(tool, "EVENT_SECONDS", 0.05), contextlib.redirect_stderr(err):
            rc = asyncio.run(tool.with_band(SETTING, "FT4", python("import time; time.sleep(0.5)"), session.opened))
        self.assertEqual(rc, 0)
        lines = [line for line in err.getvalue().splitlines() if line.startswith("band_simulator: event ")]
        self.assertEqual([json.loads(line.split(" ", 2)[2])["text"] for line in lines],
                         ["K1ABC W0XYZ", "K1ABC W1XYZ", "K1ABC W2XYZ"])
        self.assertEqual(session.names(), ["band_prepare", "band_start", "band_stop"])

    def test_events_that_cannot_be_read_leave_the_run_and_its_exit_code(self):
        session = Session()
        async def failing(name, **values):
            raise RuntimeError("no events")
        @contextlib.asynccontextmanager
        async def opened(server):
            async with session.opened(server) as call:
                yield lambda name, **values: failing(name) if name == "band_events" else call(name, **values)
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            rc = asyncio.run(tool.with_band(SETTING, "FT8", python("import sys; sys.exit(5)"), opened))
        self.assertEqual(rc, 5)
        self.assertIn("events cannot be read: no events", err.getvalue())
        self.assertEqual(session.names(), ["band_prepare", "band_start", "band_stop"])

    def test_the_band_stops_after_an_error_of_the_run(self):
        session = Session()
        with self.assertRaises(OSError):
            asyncio.run(tool.with_band(SETTING, "FT8", [str(Path(self.dir.name) / "missing.exe")], session.opened))
        self.assertEqual(session.names(), ["band_prepare", "band_start", "band_stop"])

    def test_a_device_that_is_not_there_leaves_the_band_unprepared_and_the_tests_unrun(self):
        for devices in ({"inputs": [], "outputs": DEVICES["outputs"]},
                        {"inputs": DEVICES["inputs"], "outputs": [d for d in DEVICES["outputs"] if d["host_api"] == "MME"]}):
            session = Session(devices)
            with self.assertRaises(tool.Unprepared):
                tool.runner(SETTING, self.argv([FT8]), session.opened)
            self.assertNotIn("band_start", session.names())
            self.assertEqual(self.ran(), [])


class Command(unittest.TestCase):
    """The tool as the suites call it, on settings whose server is this Python."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="band-simulator-")
        self.addCleanup(self.dir.cleanup)

    def config(self, folder=None, command=sys.executable, script="import sys; sys.exit(1)",
               environment=(("WSJT_RUST_TEST_BAND_PLAY", "{play}"),)):
        folder = Path(folder or self.dir.name)
        folder.mkdir(exist_ok=True)
        server = folder / "server.py"
        server.write_text(script, encoding="utf-8")
        mcp = folder / "station.json"
        mcp.write_text(json.dumps({"mcpServers": {"band": {"command": command, "args": [str(server)]}}}), encoding="utf-8")
        config = folder / "config.yaml"
        config.write_text(yaml.safe_dump({"simulator_runs": {"band": {
            "mcp": str(mcp), "server": "band", "hears": "h", "plays": "p", "tone": "t",
            "prepare": {}, "environment": dict(environment)}}}), encoding="utf-8")
        return config

    def run_tool(self, config, *argv):
        return subprocess.run([sys.executable, str(TOOL), "--config", str(config), *argv],
                              capture_output=True, text=True, timeout=120)

    def test_a_band_server_that_does_not_start_is_inconclusive_and_the_report_names_it(self):
        marker = Path(self.dir.name) / "report.txt"
        program = [sys.executable, "-c", "print('program::one_test: test')"]
        r = subprocess.run([sys.executable, str(TOOL), "--config", str(self.config()), "runner", *program,
                            "--ignored"], capture_output=True, text=True, timeout=120,
                           env={**os.environ, tool.REPORT: str(marker)})
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("unprepared: the band in FT8", marker.read_text(encoding="utf-8"))

    def reporting(self, *lines):
        """A command that checks it has cargo's runner, writes these lines to the report and fails."""
        return ("import os, sys; print(os.environ['WSJT_RUST_TEST_BAND_PLAY']); runner = [v for k, v in os.environ.items()"
                " if k.startswith('CARGO_TARGET_') and k.endswith('_RUNNER')]; assert runner, 'no runner';"
                f" open(os.environ[{tool.REPORT!r}], 'a').write({''.join(line + chr(10) for line in lines)!r});"
                " sys.exit(101)")

    def test_a_run_whose_runner_could_not_prepare_its_band_is_inconclusive(self):
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c",
                          self.reporting("unprepared: the band in FT8: no device"))
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("{play}", r.stdout)
        self.assertIn("no device", r.stderr)

    def test_a_test_program_that_failed_stays_a_fail_beside_an_unprepared_band(self):
        r = self.run_tool(self.config(), "band", "--", sys.executable, "-c",
                          self.reporting("failed: program.exe exit 101", "unprepared: the band in FT4: no device"))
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


class RealRadio(Command):
    def test_a_setting_that_points_the_tests_at_the_real_radio_is_refused(self):
        marker = Path(self.dir.name) / "ran.txt"
        for name in ("WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_IC7300_PLAY", "wsjt_rust_test_radio_baud"):
            with self.subTest(name=name):
                config = self.config(environment=((name, "COM3"),))
                r = self.run_tool(config, "band", "--", sys.executable, "-c", f"open({str(marker)!r}, 'w')")
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn(name, r.stderr)
                self.assertFalse(marker.exists())

    def test_the_command_gets_no_variable_of_the_real_radio(self):
        code = "import os; print(sorted(k for k in os.environ if 'TEST_RADIO' in k.upper() or 'TEST_IC7300' in k.upper()))"
        r = subprocess.run([sys.executable, str(TOOL), "--config", str(self.config()), "band", "--", sys.executable, "-c", code],
                           capture_output=True, text=True, timeout=120,
                           env={**os.environ, "WSJT_RUST_TEST_RADIO_PORT": "COM3", "WSJT_RUST_TEST_IC7300_PLAY": "{codec}"})
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("[]", r.stdout)


class Tone(unittest.TestCase):
    """The tone with a stand-in of sounddevice: its stream is closed after the command."""

    def setUp(self):
        self.streams = []
        test = self

        class Stream:
            def __init__(self, **kwargs):
                self.kwargs, self.started, self.closed = kwargs, False, False
                test.streams.append(self)

            def start(self):
                self.started = True

            def close(self):
                self.closed = True

        self.sd = types.SimpleNamespace(
            query_hostapis=lambda: [{"name": "MME"}, {"name": "Windows WASAPI"}],
            query_devices=lambda: [{"hostapi": 0, "max_output_channels": 2, "name": "t"},
                                   {"hostapi": 1, "max_output_channels": 2, "name": "t"}],
            OutputStream=Stream, PortAudioError=OSError)
        patcher = mock.patch.dict(sys.modules, {"sounddevice": self.sd, "numpy": types.ModuleType("numpy")})
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_the_tone_plays_on_the_wasapi_device_while_the_command_runs_and_stops_after(self):
        self.assertEqual(tool.tone("t", [sys.executable, "-c", "import sys; sys.exit(3)"], dict(os.environ)), 3)
        [stream] = self.streams
        self.assertEqual(stream.kwargs["device"], 1)
        self.assertTrue(stream.started and stream.closed)

    def test_the_tone_stops_after_an_error_of_the_command(self):
        with self.assertRaises(OSError):
            tool.tone("t", [str(Path(tempfile.gettempdir()) / "missing-program.exe")], dict(os.environ))
        self.assertTrue(self.streams[0].closed)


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
            setting = {**SETTING, "server": {"command": sys.executable}, "environment": {}}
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
