"""project-settings/tools/simulator_identity.py: the identity of the reservation `simulator` names
every simulator a simulator suite starts, so a TestRun does not count after either changed; a change
of its Markdown texts alone alters nothing.

The simulators' Pythons are stood in for; the checkouts are temporary folders with git. No
simulator, station, radio or network.
"""
import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("simulator_identity", ROOT / "project-settings" / "tools" / "simulator_identity.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)
RUN = tool.run


class Identity(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="simulator-identity-")
        self.addCleanup(self.dir.cleanup)
        self.folders = []
        for name in ("FT-8-Simulator", "IC-7300 simulator"):
            folder = Path(self.dir.name) / name
            (folder / "docs").mkdir(parents=True)
            for file, text in (("requirements.lock.txt", "pinned\n"), ("simulator.py", "a = 1\n"), ("docs/FSD.md", "text\n"),
                               (".gitignore", "artifacts/\n")):
                (folder / file).write_text(text, encoding="utf-8", newline="\n")
            self.git(folder, "init", "-q")
            self.commit(folder)
            self.folders.append(folder)

    def git(self, folder, *command):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.autocrlf=false", "-c", "core.hooksPath=", *command],
                       cwd=folder, check=True, capture_output=True)

    def commit(self, folder):
        self.git(folder, "add", "-A")
        self.git(folder, "commit", "-q", "-m", "x")

    def run_python(self, folder, *command):
        return "Python 3.12.10\n" if command[-1] == "--version" else RUN(folder, *command)

    def identity(self):
        with mock.patch.object(tool, "run", self.run_python):
            return tool.identities(self.folders)

    def test_the_default_names_both_simulators_of_the_suites(self):
        self.assertEqual([Path(f).name for f in tool.FOLDERS], ["FT-8-Simulator", "IC-7300 simulator"])

    def test_altered_code_of_either_simulator_changes_the_identity_before_and_after_its_commit(self):
        for folder in self.folders:
            with self.subTest(changed=folder.name):
                first = self.identity()
                (folder / "simulator.py").write_text("a = 2\n", encoding="utf-8", newline="\n")
                altered = self.identity()
                self.assertNotEqual(altered, first)
                self.commit(folder)
                self.assertEqual(self.identity(), altered)

    def test_a_new_a_removed_and_a_renamed_file_change_the_identity(self):
        folder = self.folders[0]
        seen = [self.identity()]
        (folder / "new.py").write_text("b = 1\n", encoding="utf-8")
        seen.append(self.identity())
        (folder / "new.py").rename(folder / "other.py")
        seen.append(self.identity())
        (folder / "simulator.py").unlink()
        seen.append(self.identity())
        self.assertEqual(len(set(seen)), 4)

    def test_markdown_texts_line_ends_and_ignored_files_change_nothing(self):
        first = self.identity()
        folder = self.folders[1]
        (folder / "docs/FSD.md").write_text("another text\n", encoding="utf-8")
        (folder / "docs/new.md").write_text("a new text\n", encoding="utf-8")
        (folder / "simulator.py").write_bytes(b"a = 1\r\n")
        (folder / "artifacts").mkdir()
        (folder / "artifacts/log.txt").write_text("a run\n", encoding="utf-8")
        self.assertEqual(self.identity(), first)
        self.commit(folder)
        self.assertEqual(self.identity(), first)


if __name__ == "__main__":
    unittest.main()
