"""harness/project/tools/simulator_identity.py: the identity of the reservation `simulator` names
every simulator a simulator suite starts, so a TestRun does not count after either changed.

git and the simulators' Pythons are stood in for; the checkouts are temporary folders. No
simulator, station, radio or network.
"""
import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("simulator_identity", ROOT / "harness" / "project" / "tools" / "simulator_identity.py")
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


if __name__ == "__main__":
    unittest.main()
