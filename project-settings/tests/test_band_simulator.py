"""project-settings/tools/band_simulator.py, the FT-8 Band Simulator around a suite's tests: each
test runs with the band in its mode, the band is stopped after each run, also after an error, a
band that cannot be prepared makes the run INCONCLUSIVE (77), a test that fails stays a FAIL, and
a loss in the band's sound fails a run whose tests passed, an error of the simulator in its
sound makes the run INCONCLUSIVE, and each run has a folder of its own for the simulator's records.

The test programs are Python scripts that list and run nothing; a stand-in of the band simulator's
module records the calls, and settings files stand in a temporary folder. The run through cargo's
runner variable needs rustc. No simulator, audio device, station, radio or network but a listener
on 127.0.0.1. The sound itself is tested in test_band_sound.py.
"""
import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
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

    # A run is a process of its own. It asks for the simulator twice, as for tests in two modes, writes a
    # record and stays until it is told to end; the second one ends by an error.
    RUN = """import importlib.util, json, os, sys
from pathlib import Path
spec = importlib.util.spec_from_file_location("band_simulator", sys.argv[1])
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)
server = json.loads(sys.argv[2])
seen = {tool.simulator(server).SEEN, os.environ["FT8_SIM_ARTIFACTS"], tool.simulator(server).SEEN, os.environ["FT8_SIM_ARTIFACTS"]}
Path(min(seen), sys.argv[3]).write_text("a record")
print(json.dumps(sorted(seen)), flush=True)
input()
if sys.argv[3] == "second":
    raise RuntimeError("an error of the run")
"""

    def test_two_runs_at_once_have_a_folder_each_for_the_records_that_goes_with_the_run(self):
        with tempfile.TemporaryDirectory(prefix="band-simulator-") as folder:
            named = Path(folder) / "artifacts"      # the one folder the settings name for every run
            named.mkdir()
            (Path(folder) / "band_runtime.py").write_text("import os\nSEEN = os.environ['FT8_SIM_ARTIFACTS']\n", encoding="utf-8")
            server = {"args": [str(Path(folder) / "simulator.py")], "env": {"FT8_SIM_ARTIFACTS": str(named)}}
            runs, folders = [], []
            for name in ("first", "second"):
                run = subprocess.Popen([*python(self.RUN), str(TOOL), json.dumps(server), name],
                                       stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                self.addCleanup(run.communicate)
                self.addCleanup(run.kill)
                runs.append(run)
            for run in runs:
                line = run.stdout.readline()
                self.assertTrue(line, "the run ended early")
                seen = json.loads(line)
                self.assertEqual(len(seen), 1, "one folder for the whole run, set before the module is loaded")
                folders.append(Path(seen[0]))
            self.assertEqual(len({*folders, named}), 3, folders)
            for own, name in zip(folders, ("first", "second")):
                self.assertEqual([p.name for p in own.iterdir()], [name])
            runs[0].communicate("\n", timeout=60)
            self.assertFalse(folders[0].exists(), "the first run's folder stays")
            self.assertTrue((folders[1] / "second").exists(), "the other run's records are gone")
            runs[1].communicate("\n", timeout=60)
            self.assertFalse(folders[1].exists(), "the second run's folder stays")
            self.assertEqual(list(named.iterdir()), [])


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


if __name__ == "__main__":
    unittest.main()
