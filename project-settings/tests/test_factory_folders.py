"""The project's own limit for the factory's folders (project-settings/config.yaml, `gate: max_factory_gb`),
judged by the harness's own build_prune.py: the status warns only above 150 GB, a GB being 1e9 bytes.

The size of the folders is replaced; no real folder is measured. How the warning works for any limit is
covered by the harness's test_build_prune.py.
"""
import os
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, os.environ["HARNESS_PATH"] + "/core/tools")
import build_prune  # noqa: E402
from project import Project  # noqa: E402

GB = 10 ** 9


class TheLimitOfTheFactoryFolders(unittest.TestCase):
    def line(self, size):
        """The status line when the factory's folders hold `size` bytes, with the project's settings as they stand."""
        with patch.object(build_prune, "factory_folders", return_value=[Path("replaced-folder")]), \
                patch.object(build_prune, "tree_bytes", return_value=size):
            return build_prune.folder_gb(Project(ROOT))[1]

    def test_the_usual_size_of_57_8_gb_does_not_warn(self):
        line = self.line(578 * GB // 10)
        self.assertIn("57.8 GB", line)
        self.assertNotIn("WARNING", line)

    def test_exactly_150_gb_does_not_warn(self):
        line = self.line(150 * GB)
        self.assertIn("150.0 GB", line)
        self.assertNotIn("WARNING", line)

    def test_one_byte_above_150_gb_warns_and_names_the_limit(self):
        line = self.line(150 * GB + 1)
        self.assertTrue(line.startswith("WARNING"), line)
        self.assertIn("limit of 150 GB", line)


if __name__ == "__main__":
    unittest.main()
