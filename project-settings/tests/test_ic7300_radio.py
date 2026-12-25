"""project-settings/tools/ic7300_radio.py: COMMAND gets the port and the rate of the real IC-7300 only
where the gate was given the radio and the PC has its port, and a run whose failed tests could judge
nothing is INCONCLUSIVE. The commands are Python scripts that write what libtest writes. No radio, and
no serial port is opened."""
import contextlib
import importlib.util
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import yaml

TOOL = Path(__file__).resolve().parents[1] / "tools" / "ic7300_radio.py"
spec = importlib.util.spec_from_file_location("ic7300_radio", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

ENTRY = {"device": "IC-7300", "port": "COM3", "baud": 9600}


def libtest(*tests, code=101):
    """A command that writes what libtest writes of these tests, {name: the message of its panic}."""
    lines = [f"running {len(tests)} tests", *(f"test {name} ... FAILED" for name, _ in tests), "", "failures:", ""]
    for name, message in tests:
        lines += [f"---- {name} stdout ----", "", f"thread '{name}' (1) panicked at x.rs:1:1:", message, ""]
    lines.append(f"test result: FAILED. 0 passed; {len(tests)} failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s")
    return [sys.executable, "-c", f"import sys; print({chr(10).join(lines)!r}); sys.exit({code})"]


class Judged(unittest.TestCase):
    def judged(self, command):
        with mock.patch.object(sys, "stdout", io.TextIOWrapper(io.BytesIO())) as out:
            rc = tool.judged(command, dict(os.environ))
            out.flush()
            return rc, out.buffer.getvalue().decode()

    def test_a_run_whose_failed_tests_all_judged_nothing_is_inconclusive_and_its_output_passes_through(self):
        rc, said = self.judged(libtest(("a", "inconclusive: the radio is off"), ("b", "inconclusive: no free spot")))
        self.assertEqual(rc, tool.INCONCLUSIVE)
        self.assertIn("inconclusive: no free spot", said)

    def test_one_test_that_judged_and_failed_keeps_the_run_a_fail(self):
        self.assertEqual(self.judged(libtest(("a", "inconclusive: the radio is off"), ("b", "Po 0.0")))[0], 101)

    def test_another_exit_code_of_the_command_stays(self):
        for code in (0, 3):
            self.assertEqual(self.judged([sys.executable, "-c", f"import sys; sys.exit({code})"])[0], code)


class Command(unittest.TestCase):
    def run_tool(self, entry=ENTRY, device="IC-7300", ports=("COM3", "COM4")):
        with tempfile.TemporaryDirectory(prefix="ic7300-radio-") as folder:
            config = Path(folder) / "config.yaml"
            config.write_text(yaml.safe_dump({"radio_runs": {"ic7300": entry}}), encoding="utf-8")
            err, judged = io.StringIO(), mock.Mock(return_value=0)
            with mock.patch.dict(os.environ, {"HARNESS_DEVICE": device}), contextlib.redirect_stderr(err), \
                    mock.patch.object(tool, "ports", lambda: set(ports)), mock.patch.object(tool, "judged", judged):
                rc = tool.main(["--config", str(config), "--", "cargo", "test"])
            return rc, judged, err.getvalue()

    def test_the_command_gets_the_port_and_the_rate(self):
        rc, judged, _ = self.run_tool()
        self.assertEqual(rc, 0)
        [(command, env)] = [call.args for call in judged.call_args_list]
        self.assertEqual(command, ["cargo", "test"])
        self.assertEqual((env[tool.PORT], env[tool.BAUD]), ("COM3", "9600"))

    def test_without_the_radio_given_or_there_the_command_does_not_run(self):
        for changed, said in (({"device": ""}, "not given the IC-7300"), ({"device": "simulator"}, "not given the IC-7300"),
                              ({"ports": ("COM4",)}, "no IC-7300 at COM3"), ({"ports": ()}, "no serial port")):
            with self.subTest(changed):
                rc, judged, err = self.run_tool(**changed)
                self.assertEqual(rc, tool.INCONCLUSIVE)
                judged.assert_not_called()
                self.assertIn(said, err)

    def test_a_setting_left_out_is_a_fault_of_the_suite(self):
        for key in ENTRY:
            with self.subTest(key):
                rc, judged, err = self.run_tool({k: v for k, v in ENTRY.items() if k != key})
                self.assertEqual(rc, 2)
                judged.assert_not_called()
                self.assertIn(key, err)

    def test_the_ports_of_this_pc_are_read(self):
        self.assertTrue(all(isinstance(port, str) for port in tool.ports()))


if __name__ == "__main__":
    unittest.main()
