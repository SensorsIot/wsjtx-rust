"""harness/project/tools/band_simulator.py, the FT-8 Band Simulator around a suite's tests: each
test runs with the band in its mode, the band is stopped after each run, also after an error, a
band that cannot be prepared makes the run INCONCLUSIVE (77) and a test that fails stays a FAIL.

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
import subprocess
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[3]
TOOL = ROOT / "harness" / "project" / "tools" / "band_simulator.py"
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
               environment=(("WSTX_TEST_BAND_PLAY", "{play}"),)):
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
        return ("import os, sys; print(os.environ['WSTX_TEST_BAND_PLAY']); runner = [v for k, v in os.environ.items()"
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
        for name in ("WSTX_TEST_RADIO_PORT", "WSTX_TEST_IC7300_PLAY", "wstx_test_radio_baud",
                     "WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_IC7300_PLAY", "wsjt_rust_test_radio_baud"):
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
                           env={**os.environ, "WSTX_TEST_RADIO_PORT": "COM3", "WSTX_TEST_IC7300_PLAY": "{codec}",
                                "WSJT_RUST_TEST_RADIO_PORT": "COM3", "WSJT_RUST_TEST_IC7300_PLAY": "{codec}"})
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


if __name__ == "__main__":
    unittest.main()
