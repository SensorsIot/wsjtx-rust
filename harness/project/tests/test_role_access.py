"""What the project adds to the roles (harness/project/config.yaml, `roles:`), judged by the harness's
role hook: the roles that build and judge read the old software at D:/Github/wsjtx-rust-old (the tag
old-software) and WSJT-X at D:/Github/wsjtx as sources; no role writes either. The tester and the
test-writer write only the live folder of their own run.

The limits are those roles.access puts together from the config, judged with role_guard.allowed, the
function the PreToolUse hook calls. Nothing is run.
"""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "harness" / "general" / "core" / "tools"))
import role_guard  # noqa: E402
import roles  # noqa: E402
from project import Project  # noqa: E402

OLD = "D:/Github/wsjtx-rust-old/server/src/receive/receive.rs"
WSJTX = "D:/Github/wsjtx/lib/ft8/sync8.f90"
READERS = ("definer", "checker", "coder", "reviewer", "test-writer", "tester")
SCOPE = {"issue": "1"}


class RoleAccessTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.project = Project(str(ROOT))
        cls.limits = {role: roles.access(cls.project, role) for role in roles.known()}

    def reads(self, role, path):
        return role_guard.allowed(self.limits[role].get("reads"), Path(path), ROOT, dict(SCOPE))

    def writes(self, role, path):
        return role_guard.allowed(self.limits[role].get("writes"), Path(path), ROOT, dict(SCOPE))

    def test_the_roles_that_build_and_judge_read_the_old_software_and_wsjtx(self):
        for role in READERS:
            for path in (OLD, WSJTX):
                self.assertTrue(self.reads(role, path), f"{role}: {path}")

    def test_no_role_writes_the_old_software_or_wsjtx(self):
        for role in self.limits:
            for path in (OLD, WSJTX):
                self.assertFalse(self.writes(role, path), f"{role}: {path}")

    def test_the_live_folder_written_is_the_runs_own(self):
        for role in ("tester", "test-writer"):
            self.assertTrue(self.writes(role, "D:/wstx-tmp/live/1/case.cjs"), role)
            self.assertFalse(self.writes(role, "D:/wstx-tmp/live/2/case.cjs"), role)
        for role in sorted(set(self.limits) - {"tester", "test-writer"}):
            self.assertFalse(self.writes(role, "D:/wstx-tmp/live/1/case.cjs"), role)


if __name__ == "__main__":
    unittest.main()
