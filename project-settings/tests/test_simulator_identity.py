"""project-settings/tools/simulator_identity.py: the identity of the reservation `simulator` names
every simulator a simulator suite starts, so a TestRun does not count after either changed; and the
settings of the simulators but their serial ports, so a pass on one pair of ports counts on another.

git and the simulators' Pythons are stood in for; the checkouts, the settings and the values of the
PC are temporary folders and files. No simulator, station, radio or network.
"""
import copy
import importlib.util
import json
import os
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("simulator_identity", ROOT / "project-settings" / "tools" / "simulator_identity.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)


class Identity(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="simulator-identity-")
        self.addCleanup(self.dir.cleanup)
        self.commits = {}
        self.folders = []
        for name in ("FT-8-Simulator", "IC-7300 simulator"):
            folder = Path(self.dir.name) / name
            folder.mkdir()
            (folder / "requirements.lock.txt").write_text("pinned\n", encoding="utf-8")
            self.commits[folder.name] = "1" * 40
            self.folders.append(str(folder))

    def run_git(self, folder, *command):
        if command[1:3] == ("rev-parse", "HEAD"):
            return self.commits[Path(folder).name] + "\n"
        return "Python 3.12.10\n" if command[-1] == "--version" else ""

    def identity(self):
        with mock.patch.object(tool, "run", self.run_git):
            return tool.identities(self.folders)

    def test_the_default_names_both_simulators_of_the_suites(self):
        self.assertEqual([Path(f).name for f in tool.FOLDERS], ["FT-8-Simulator", "IC-7300 simulator"])

    def test_a_new_build_of_either_simulator_changes_the_identity(self):
        first = self.identity()
        self.assertIn("ic-7300-simulator " + "1" * 40, first)
        for name in ("IC-7300 simulator", "FT-8-Simulator"):
            with self.subTest(changed=name):
                self.commits[name] = "2" * 40
                self.assertNotEqual(self.identity(), first)
                self.commits[name] = "1" * 40


class SettingsOfThisPc(unittest.TestCase):
    """The project's own `simulator_runs`, with an invented file of the band simulator's server, on a PC
    whose values are invented."""

    PORTS = {"serial-pair-simulator": "COM7", "serial-pair-product": "COM8", "radio-port": "COM3"}

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="simulator-identity-")
        self.addCleanup(self.dir.cleanup)
        text = (ROOT / "project-settings" / "config.yaml").read_text(encoding="utf-8")
        self.runs = yaml.safe_load(text)["simulator_runs"]
        self.values = {**{name: "a value" for name in re.findall(r"machine:([\w-]+)", text)}, "decoder": "one", **self.PORTS}

    def identity(self, runs=None, **values):
        settings = Path(self.dir.name) / "project-settings"
        (settings / "mcp").mkdir(parents=True, exist_ok=True)
        (settings / "config.yaml").write_text(yaml.safe_dump({"simulator_runs": runs or self.runs}), encoding="utf-8")
        server = {"command": "python", "env": {"DECODER": "machine:decoder"}}
        (settings / "mcp" / "station.json").write_text(json.dumps({"mcpServers": {"band": server}}), encoding="utf-8")
        given = {**self.values, **{name.replace("_", "-"): value for name, value in values.items()}}
        (Path(self.dir.name) / "machine.yaml").write_text(yaml.safe_dump(given), encoding="utf-8")
        with mock.patch.object(tool, "ROOT", Path(self.dir.name)), mock.patch.dict(os.environ, {"HARNESS_HOME": self.dir.name}):
            return tool.of_this_pc()

    def test_other_serial_ports_leave_the_identity_as_it_is(self):
        first = self.identity()
        for other in ({"serial_pair_simulator": "COM17"}, {"serial_pair_product": "COM18"}, {"radio_port": "COM13"},
                      {"serial_pair_simulator": "COM17", "serial_pair_product": "COM18", "radio_port": "COM13"}):
            with self.subTest(other=other):
                self.assertEqual(self.identity(**other), first)

    def test_another_setting_of_either_simulator_changes_the_identity(self):
        first = self.identity()
        for name, key, value in (("ic7300", "baud", 9600), ("ic7300", "folder", "../another"), ("ic7300", "python", "../another.exe"),
                                 ("band", "prepare", {"seed": 2}), ("band", "server", "another")):
            with self.subTest(name=name, key=key):
                runs = copy.deepcopy(self.runs)
                self.assertNotEqual(runs[name][key], value)
                runs[name][key] = value
                self.assertNotEqual(self.identity(runs), first)
        self.assertNotEqual(self.identity(decoder="two"), first, "a value of the PC in the band simulator's environment")


if __name__ == "__main__":
    unittest.main()
