"""project-settings/tools/ic7300_simulator.py, the IC-7300 simulator around a suite's tests: a missing
or forbidden serial port is refused before anything starts, COMMAND gets the port its tests open and
no variable of the real radio, the lines `TESTER:` on both of its streams are done, an
unprepared simulator gives 77 without running COMMAND, and the simulator is stopped and COMMAND
ended at the end, also after an abort.

A stand-in takes the simulator's place; settings files and the values of a PC stand in a temporary
folder, and every serial port is an invented name. No simulator, serial port, station, radio or
network.
"""
import _thread
import contextlib
import importlib.util
import io
import os
import re
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "project-settings" / "tools" / "ic7300_simulator.py"
spec = importlib.util.spec_from_file_location("ic7300_simulator", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

# As the tests with the simulator read it (crates/hamlib/tests/common/real.rs and
# crates/shack/tests/common/program.rs).
TESTS_PORT = "WSJT_RUST_TEST_SIMULATOR_PORT"
# The stand-in as the simulator's own program: it writes down that it was loaded and each port it opens.
SIMULATOR = """import sys
sys.path.insert(0, {tests!r})
from test_ic7300_simulator import Sim


def note(line):
    with open({started!r}, "a") as out:
        out.write(line + "\\n")


note("loaded")


class Simulator(Sim):
    def __init__(self, _records):
        super().__init__()

    def start_serial(self, port, baud):
        note(f"{{port}} {{baud}}")
        super().start_serial(port, baud)

    def start_tcp(self, port, echo):
        note(f"network {{port}} {{echo}}")
        return super().start_tcp(port, echo)
"""


class Radio:
    def __init__(self):
        self._fields = {"frequency_hz": 14_074_000, "mode": 1, "data_mode": False, "filter": 1, "ptt": False}
        self.plain = []

    def configure(self, **fields):
        self._fields.update(fields)
        return self.state()

    def state(self):
        return dict(self._fields)

    def _command(self, p):
        self.plain.append(bytes(p))
        return b"plain"


class Sim:
    """A stand-in of the simulator's class Simulator: what it was asked."""

    def __init__(self, opens=True):
        self.radio, self.opens, self.thread = Radio(), opens, None
        self.asked, self.stopped = [], False

    def start_serial(self, port, baud):
        self.asked.append(("start_serial", port, baud))
        if not self.opens:
            raise OSError(f"{port} is held")
        self.run()

    def start_tcp(self, port, echo):
        self.asked.append(("start_tcp", port, echo))
        if not self.opens:
            raise OSError("no port is free")
        self.run()
        return {"transport": {"endpoint": f"127.0.0.1:{port or 40001}"}}

    def run(self, seconds=60):
        self.thread = threading.Thread(target=threading.Event().wait, args=(seconds,), daemon=True)
        self.thread.start()

    def configure(self, fields):
        self.asked.append(("configure", fields))
        self.radio.configure(**fields)

    def fault(self, name):
        self.asked.append(("fault", name))

    def clear_fault(self, name):
        self.asked.append(("clear_fault", name))

    def stop(self):
        self.stopped = True


def python(code):
    return [sys.executable, "-c", code]


def bcd(value, size, little=False):
    digits = f"{value:0{size * 2}d}"
    out = bytes(int(digits[i]) << 4 | int(digits[i + 1]) for i in range(0, size * 2, 2))
    return out[::-1] if little else out


def unbcd(data, little=False):
    data = data[::-1] if little else data
    return int("".join(f"{b >> 4}{b & 15}" for b in data))


class Settings(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="ic7300-simulator-")
        self.addCleanup(self.dir.cleanup)
        self.marker = Path(self.dir.name) / "ran.txt"
        self.started = Path(self.dir.name) / "started.txt"

    def run_tool(self, entry, code="", options=("--pair",), **env):
        config = Path(self.dir.name) / "config.yaml"
        config.write_text(yaml.safe_dump({"simulator_runs": {"ic7300": entry}}), encoding="utf-8")
        command = python(f"open({str(self.marker)!r}, 'w').write('ran')\n{code}")
        return subprocess.run([sys.executable, str(TOOL), "--config", str(config), *options, "--", *command],
                              capture_output=True, text=True, timeout=120, env={**os.environ, **env})

    def entry(self, **changed):
        return {"folder": self.dir.name, "python": sys.executable, "port": "COM7", "tests_port": "COM8", "baud": 115200,
                "not_ports": ["COM3"], **changed}

    def with_simulator(self):
        """The folder holds a simulator that works: only a refusal keeps it from starting."""
        folder = Path(self.dir.name)
        text = SIMULATOR.format(tests=str(Path(__file__).resolve().parent), started=str(self.started))
        (folder / "simulator.py").write_text(text, encoding="utf-8")
        (folder / "ic7300.py").write_text("_bcd = _unbcd = None\n", encoding="utf-8")

    def refused(self, r, *reasons):
        self.assertEqual(r.returncode, 2, r.stderr)
        for reason in reasons:
            self.assertIn(reason, r.stderr)
        self.assertFalse(self.started.exists(), "the simulator was started")
        self.assertFalse(self.marker.exists(), "COMMAND ran")

    def this_pc(self, **values):
        """HARNESS_HOME of a PC with these values, `_` for `-` in a name."""
        given = {name.replace("_", "-"): value for name, value in values.items()}
        (Path(self.dir.name) / "machine.yaml").write_text(yaml.safe_dump(given), encoding="utf-8")
        return {"HARNESS_HOME": self.dir.name}

    def own_entry(self):
        """The project's own settings, on the stand-in."""
        return {**project_entry(), "folder": self.dir.name, "python": sys.executable}

    def test_a_simulator_that_is_not_there_is_inconclusive_and_the_command_does_not_run(self):
        r = self.run_tool(self.entry())      # the folder holds no simulator.py
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("INCONCLUSIVE", r.stderr)
        self.assertFalse(self.marker.exists())

    def test_either_port_that_is_one_of_not_ports_is_refused(self):
        self.with_simulator()
        for key in ("port", "tests_port"):
            for port, others in (("COM3", ["COM3"]), ("com3", ["COM3"]), ("COM3", ["com3"]), ("COM3", ["COM9", "Com3"])):
                with self.subTest(key=key, port=port, not_ports=others):
                    self.refused(self.run_tool(self.entry(**{key: port, "not_ports": others})), f"{key} {port}", "not_ports")

    def test_the_same_port_for_the_simulator_and_the_tests_is_refused(self):
        self.with_simulator()
        for port, tests_port in (("COM7", "COM7"), ("COM7", "com7"), ("com7", "COM7")):
            with self.subTest(port=port, tests_port=tests_port):
                r = self.run_tool(self.entry(port=port, tests_port=tests_port))
                self.refused(r, "port and tests_port", port)

    def test_settings_that_name_no_port_of_the_real_radio_are_refused(self):
        for others in (None, [], "COM3"):
            r = self.run_tool(self.entry(not_ports=others))
            self.assertEqual(r.returncode, 2, r.stderr)
            self.assertIn("not_ports", r.stderr)
            self.assertFalse(self.marker.exists())

    def test_each_port_this_pc_does_not_name_is_refused_with_its_name(self):
        self.with_simulator()
        ports = {"serial_pair_simulator": "COM7", "serial_pair_product": "COM8", "radio_port": "COM3"}
        for missing in ports:
            with self.subTest(missing=missing):
                home = self.this_pc(**{name: port for name, port in ports.items() if name != missing})
                self.refused(self.run_tool(self.own_entry(), **home), f"no value for {missing.replace('_', '-')}")

    def test_a_pc_whose_pair_holds_the_real_radios_port_is_refused(self):
        self.with_simulator()
        ports = {"serial_pair_simulator": "COM7", "serial_pair_product": "COM8", "radio_port": "COM3"}
        for name, key in (("serial_pair_simulator", "port"), ("serial_pair_product", "tests_port")):
            with self.subTest(name=name):
                home = self.this_pc(**{**ports, name: "com3"})
                self.refused(self.run_tool(self.own_entry(), **home), f"{key} com3", "not_ports")

    def test_the_command_gets_the_tests_port_for_an_inherited_one_and_no_variable_of_the_real_radio(self):
        self.with_simulator()
        home = self.this_pc(serial_pair_simulator="COM7", serial_pair_product="COM8", radio_port="COM3")
        names = [TESTS_PORT, "WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_RADIO_BAUD", "WSJT_RUST_TEST_IC7300_PLAY"]
        inherited = dict(zip(names, ("COM99", "COM3", "9600", "{codec}")))
        r = self.run_tool(self.own_entry(), f"import os, sys\nprint('GIVEN', [os.environ.get(n) for n in {names!r}])\nsys.exit(5)",
                          **home, **inherited)
        self.assertEqual(r.returncode, 5, r.stderr)
        self.assertIn("GIVEN ['COM8', None, None, None]", r.stdout)
        self.assertEqual(self.started.read_text().splitlines(), ["loaded", "COM7 115200"], "it serves its own end alone")

    def test_without_the_pair_the_command_gets_the_address_of_its_own_simulator(self):
        self.with_simulator()
        home = self.this_pc(serial_pair_simulator="COM7", serial_pair_product="COM8", radio_port="COM3")
        names = [TESTS_PORT, "WSJT_RUST_TEST_RADIO_PORT"]
        r = self.run_tool(self.own_entry(), f"import os\nprint('GIVEN', [os.environ.get(n) for n in {names!r}])", options=(),
                          **home, **dict(zip(names, ("COM99", "COM3"))))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("GIVEN ['127.0.0.1:40001', None]", r.stdout)
        self.assertEqual(self.started.read_text().splitlines(), ["loaded", "network 0 True"], "no serial port is opened")

    def test_one_line_names_both_ports_before_the_command_runs(self):
        self.with_simulator()
        r = self.run_tool(self.entry(), "print('COMMAND')")
        self.assertEqual(r.returncode, 0, r.stderr)
        lines = r.stdout.splitlines()
        named = [i for i, line in enumerate(lines) if line.startswith("ic7300_simulator:") and "COM7" in line and "COM8" in line]
        self.assertEqual(len(named), 1, r.stdout)
        self.assertLess(named[0], lines.index("COMMAND"))

    def test_a_simulator_that_cannot_be_built_is_inconclusive_and_the_command_does_not_run(self):
        folder = Path(self.dir.name)
        (folder / "simulator.py").write_text("class Simulator:\n    def __init__(self, root):\n"
                                             "        raise TypeError('another make')\n", encoding="utf-8")
        (folder / "ic7300.py").write_text("_bcd = _unbcd = None\n", encoding="utf-8")
        command = python(f"open({str(self.marker)!r}, 'w').write('ran')")
        r = subprocess.run([sys.executable, str(TOOL), "--serve", str(folder), "COM5", "115200", "--", *command],
                           capture_output=True, text=True, timeout=120)
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("another make", r.stderr)
        self.assertFalse(self.marker.exists())

    def test_a_setting_whose_port_is_missing_or_no_text_is_a_fault_of_the_suite(self):
        self.with_simulator()
        for key in ("port", "tests_port"):
            entry = self.entry()
            del entry[key]
            for case in (entry, *(self.entry(**{key: value}) for value in (None, "", 8, ["COM8"]))):
                with self.subTest(key=key, value=case.get(key, "missing")):
                    self.refused(self.run_tool(case), f"ic7300: {key} is not a text")


def project_entry():
    return yaml.safe_load((ROOT / "project-settings" / "config.yaml").read_text(encoding="utf-8"))["simulator_runs"]["ic7300"]


class ProjectSettings(unittest.TestCase):
    def test_both_ends_of_the_pair_and_the_real_radios_port_are_values_of_the_pc(self):
        entry = project_entry()
        self.assertEqual({key: entry.get(key) for key in ("port", "tests_port", "not_ports")},
                         {"port": "machine:serial-pair-simulator", "tests_port": "machine:serial-pair-product",
                          "not_ports": ["machine:radio-port"]})
        self.assertIsNone(re.search(r"\bCOM\d", yaml.safe_dump(entry), re.IGNORECASE), "a serial port written out")


class Environment(unittest.TestCase):
    def test_the_command_gets_no_variable_of_the_real_radio(self):
        base = {"PATH": "p", "WSJT_RUST_TEST_RADIO_PORT": "COM3", "WSJT_RUST_TEST_RADIO_BAUD": "9600",
                "WSJT_RUST_TEST_IC7300_PLAY": "{codec}", "wsjt_rust_test_ic7300_record": "{codec}",
                "WSJT_RUST_TEST_OTHER": "kept"}
        self.assertEqual(tool.environment(base), {"PATH": "p", "WSJT_RUST_TEST_OTHER": "kept"})


class Serve(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="ic7300-simulator-")
        self.addCleanup(self.dir.cleanup)

    def test_tester_lines_on_both_streams_are_done_and_the_exit_code_passes(self):
        sim = Sim()
        code = ("import sys; print('TESTER: the simulator answers nothing more', flush=True); "
                "print('TESTER: turn the dial of the simulator to 14.076500 MHz, at the simulator itself', "
                "file=sys.stderr, flush=True); sys.exit(3)")
        self.assertEqual(tool.serve(sim, "COM5", 115200, python(code), seconds=0), 3)
        self.assertIn(("start_serial", "COM5", 115200), sim.asked)
        self.assertIn(("fault", "civ_timeout"), sim.asked)
        self.assertIn(("configure", {"frequency_hz": 14_076_500}), sim.asked)
        self.assertTrue(sim.stopped)

    def test_a_simulator_whose_connection_has_ended_serves_the_same_address_again(self):
        sim, ended = Sim(), threading.Event()
        self.addCleanup(ended.set)
        sim.run = lambda: Sim.run(sim, 0.1)
        self.assertEqual(tool.open_port(sim, tool.NETWORK, 115200, ended, 0), "127.0.0.1:40001")
        until = time.monotonic() + 60
        while len(sim.asked) < 2 and time.monotonic() < until:
            time.sleep(0.05)
        self.assertEqual(sim.asked[:2], [("start_tcp", 0, True), ("start_tcp", 40001, True)])

    def test_a_port_that_cannot_be_served_is_inconclusive_and_the_command_does_not_run(self):
        sim, marker, out = Sim(opens=False), Path(self.dir.name) / "ran.txt", io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = tool.serve(sim, "COM5", 115200, python(f"open({str(marker)!r}, 'w')"), seconds=0)
        self.assertEqual(rc, tool.INCONCLUSIVE)
        self.assertEqual(out.getvalue(), "", "no line says that the port is served")
        self.assertFalse(marker.exists())

    def test_an_abort_ends_the_command_and_stops_the_simulator(self):
        sim, beat = Sim(), Path(self.dir.name) / "beat.txt"
        code = (f"import time\nwhile True:\n    open({str(beat)!r}, 'a').write('.')\n    time.sleep(0.1)")

        def interrupt():
            while not beat.exists():
                time.sleep(0.05)
            _thread.interrupt_main()

        threading.Thread(target=interrupt, daemon=True).start()
        with self.assertRaises(KeyboardInterrupt):
            tool.serve(sim, "COM5", 115200, python(code), seconds=0)
        self.assertTrue(sim.stopped)
        size = beat.stat().st_size
        time.sleep(0.5)
        self.assertEqual(beat.stat().st_size, size, "the command still runs")


class WaitFor(unittest.TestCase):
    """At Ctrl-C the child gets its time to set back what it started, and no more."""

    def interrupted(self, code, grace):
        child = subprocess.Popen(python(code))
        self.addCleanup(lambda: child.poll() is None and child.kill())
        threading.Timer(0.3, _thread.interrupt_main).start()
        return child, tool.wait_for(child, grace)

    def test_a_child_that_ends_within_its_grace_gives_its_exit_code(self):
        child, rc = self.interrupted("import time, sys; time.sleep(1.5); sys.exit(4)", 30)
        self.assertEqual(rc, 4)

    def test_a_child_past_its_grace_is_killed_and_the_interrupt_goes_on(self):
        child = subprocess.Popen(python("import time; time.sleep(60)"))
        self.addCleanup(lambda: child.poll() is None and child.kill())
        threading.Timer(0.3, _thread.interrupt_main).start()
        with self.assertRaises(KeyboardInterrupt):
            tool.wait_for(child, 0.5)
        self.assertIsNotNone(child.poll(), "the child still runs")


class Tester(unittest.TestCase):
    def test_a_raised_alc_is_lowered_again_after_its_time(self):
        sim = Sim()
        with mock.patch.object(tool, "ALC_SECONDS", 0.1):
            tool.Tester(sim).step("TESTER: raise the ALC of the simulator above 0 now, if it does not follow the audio")
            time.sleep(0.5)
        self.assertEqual([a for a in sim.asked if a[0] == "configure"],
                         [("configure", {"alc_raw": 40}), ("configure", {"alc_raw": None})])

    def test_a_raised_alc_is_lowered_when_asked_and_stays_so_for_the_next_one(self):
        sim = Sim()
        tester = tool.Tester(sim)
        with mock.patch.object(tool, "ALC_SECONDS", 0.3):
            tester.step("TESTER: raise the ALC of the simulator above 0 percent now")
            self.assertEqual(tester.step("TESTER: lower the ALC of the simulator again"), "done")
        tester.step("TESTER: raise the ALC of the simulator above 0 percent now")
        time.sleep(0.6)
        self.assertEqual([a[1]["alc_raw"] for a in sim.asked if a[0] == "configure"], [40, None, 40])

    def test_a_key_taken_is_not_followed_until_the_simulator_transmits_again(self):
        sim = Sim()
        tester = tool.Tester(sim)
        tester.step("TESTER: fault_inject: the simulator takes the key command (1C 00 01) and stays in receive")
        sim.radio.configure(ptt=True)
        self.assertFalse(sim.radio.state()["ptt"])
        tester.step("TESTER: fault_clear: the simulator transmits again at a key")
        sim.radio.configure(ptt=True)
        self.assertTrue(sim.radio.state()["ptt"])

    def test_a_line_it_does_not_know_does_nothing_and_says_so(self):
        sim = Sim()
        said = tool.Tester(sim).step("TESTER: the real IC-7300 on COM3: on, CI-V 9600 baud, address 94")
        self.assertEqual(said, "NOT KNOWN")
        self.assertEqual(sim.asked, [])


class Civ(unittest.TestCase):
    def setUp(self):
        self.radio = Radio()
        tool.add_civ(self.radio, bcd, unbcd)

    def test_the_second_vfo_keeps_its_own_frequency_and_the_exchange_swaps_them(self):
        hz = bcd(14_077_000, 5, True)
        self.assertEqual(self.radio._command(b"\x25\x01" + hz), b"\xfb")
        self.assertEqual(self.radio.state()["frequency_hz"], 14_074_000)
        self.assertEqual(self.radio._command(b"\x25\x01"), b"\x25\x01" + hz)
        self.assertEqual(self.radio._command(b"\x07\xb0"), b"\xfb")
        self.assertEqual(self.radio.state()["frequency_hz"], 14_077_000)
        self.assertEqual(self.radio._command(b"\x25\x01"), b"\x25\x01" + bcd(14_074_000, 5, True))

    def test_a_setting_read_back_is_the_one_set(self):
        self.assertEqual(self.radio._command(b"\x16\x46"), b"\x16\x46\x00")
        self.assertEqual(self.radio._command(b"\x16\x46\x01"), b"\xfb")
        self.assertEqual(self.radio._command(b"\x16\x46"), b"\x16\x46\x01")

    def test_a_command_of_another_length_goes_to_the_simulator(self):
        for p in (b"\x25\x01\x00", b"\x26\x00\x01", b"\x07\x02", b"\x03"):
            self.assertEqual(self.radio._command(p), b"plain")
        self.assertEqual(self.radio.plain, [b"\x25\x01\x00", b"\x26\x00\x01", b"\x07\x02", b"\x03"])


if __name__ == "__main__":
    unittest.main()
