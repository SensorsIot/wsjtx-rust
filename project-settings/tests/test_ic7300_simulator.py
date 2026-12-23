"""project-settings/tools/ic7300_simulator.py, the IC-7300 simulator around a suite's tests: COMMAND
gets no variable of the real radio, the lines `TESTER:` on both of its streams are done, an
unprepared simulator gives 77 without running COMMAND, and the simulator is stopped and COMMAND
ended at the end, also after an abort.

A stand-in takes the simulator's place; settings files stand in a temporary folder. No simulator,
serial port, station, radio or network.
"""
import _thread
import importlib.util
import os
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
        self.thread = threading.Thread(target=threading.Event().wait, args=(60,), daemon=True)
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

    def run_tool(self, entry):
        config = Path(self.dir.name) / "config.yaml"
        config.write_text(yaml.safe_dump({"simulator_runs": {"ic7300": entry}}), encoding="utf-8")
        command = python(f"open({str(self.marker)!r}, 'w').write('ran')")
        return subprocess.run([sys.executable, str(TOOL), "--config", str(config), "--", *command],
                              capture_output=True, text=True, timeout=120)

    def entry(self, **changed):
        return {"folder": self.dir.name, "python": sys.executable, "port": "COM5", "baud": 115200, "not_ports": ["COM3", "COM4"],
                "environment": {"WSJT_RUST_TEST_CABLE_PLAY": "{play}"}, **changed}

    def test_a_simulator_that_is_not_there_is_inconclusive_and_the_command_does_not_run(self):
        r = self.run_tool(self.entry())      # the folder holds no simulator.py
        self.assertEqual(r.returncode, tool.INCONCLUSIVE, r.stderr)
        self.assertIn("INCONCLUSIVE", r.stderr)
        self.assertFalse(self.marker.exists())

    def test_a_setting_that_points_the_tests_at_the_real_radio_is_refused(self):
        for name in ("WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_IC7300_PLAY", "wsjt_rust_test_radio_baud"):
            with self.subTest(name=name):
                r = self.run_tool(self.entry(environment={name: "COM3"}))
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn(name, r.stderr)
                self.assertFalse(self.marker.exists())

    def test_a_port_of_the_real_radio_or_of_the_product_is_refused(self):
        for port in ("COM3", "com4"):
            with self.subTest(port=port):
                r = self.run_tool(self.entry(port=port))
                self.assertEqual(r.returncode, 2, r.stderr)
                self.assertIn(port, r.stderr)
                self.assertFalse(self.marker.exists())

    def test_settings_that_name_no_port_of_the_real_radio_are_refused(self):
        for others in (None, [], "COM3"):
            r = self.run_tool(self.entry(not_ports=others))
            self.assertEqual(r.returncode, 2, r.stderr)
            self.assertIn("not_ports", r.stderr)
            self.assertFalse(self.marker.exists())

    def test_a_port_this_pc_does_not_name_is_refused_with_its_name(self):
        (Path(self.dir.name) / "machine.yaml").write_text("radio-port: COM5\n", encoding="utf-8")
        with mock.patch.dict(os.environ, {"HARNESS_HOME": self.dir.name}):
            r = self.run_tool(self.entry(port="machine:serial-pair"))
            self.assertEqual(r.returncode, 2, r.stderr)
            self.assertIn("gives no value for serial-pair", r.stderr)
            r = self.run_tool(self.entry(not_ports=["machine:radio-port"]))
            self.assertEqual(r.returncode, 2, r.stderr)
            self.assertIn("port COM5 is one of not_ports", r.stderr)
        self.assertFalse(self.marker.exists())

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

    def test_a_setting_without_a_port_is_a_fault_of_the_suite(self):
        entry = self.entry()
        del entry["port"]
        r = self.run_tool(entry)
        self.assertEqual(r.returncode, 2, r.stderr)
        self.assertFalse(self.marker.exists())


class Environment(unittest.TestCase):
    def test_the_command_gets_the_setting_and_no_variable_of_the_real_radio(self):
        base = {"PATH": "p", "WSJT_RUST_TEST_RADIO_PORT": "COM3", "WSJT_RUST_TEST_RADIO_BAUD": "9600",
                "WSJT_RUST_TEST_IC7300_PLAY": "{codec}", "wsjt_rust_test_ic7300_record": "{codec}",
                "WSJT_RUST_TEST_OTHER": "kept"}
        env = tool.environment(base, {"WSJT_RUST_TEST_CABLE_PLAY": "{play}"})
        self.assertEqual(env, {"PATH": "p", "WSJT_RUST_TEST_OTHER": "kept", "WSJT_RUST_TEST_CABLE_PLAY": "{play}"})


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

    def test_a_port_that_cannot_be_served_is_inconclusive_and_the_command_does_not_run(self):
        sim, marker = Sim(opens=False), Path(self.dir.name) / "ran.txt"
        rc = tool.serve(sim, "COM5", 115200, python(f"open({str(marker)!r}, 'w')"), seconds=0)
        self.assertEqual(rc, tool.INCONCLUSIVE)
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
