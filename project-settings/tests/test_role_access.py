"""What the project adds to the roles (project-settings/config.yaml, `roles:`), judged by the harness's
role hook: the roles that build and judge read WSJT-X beside the checkout as a source, and all but the
coder and the TestWriter, who build each part anew, the old software beside it (the
tag old-software); no role writes either. The tester and the
test-writer write only the live folder of their own run.

The limits are those roles.access puts together from the config, judged with role_guard.allowed, the
function the PreToolUse hook calls. Nothing is run.
"""
import os
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, os.environ["HARNESS_PATH"] + "/core/tools")
import machine  # noqa: E402
import role_guard  # noqa: E402
import roles  # noqa: E402
from project import Project  # noqa: E402

BESIDE = machine.main_checkout(ROOT).parent.as_posix()
OLD = f"{BESIDE}/wsjtx-rust-old/server/src/receive/receive.rs"
WSJTX = f"{BESIDE}/wsjtx/lib/ft8/sync8.f90"
READERS = ("definer", "checker", "coder", "reviewer", "test-writer", "tester")
BUILDERS = ("coder", "test-writer")
SCOPE = {"issue": "1"}
SCRATCH = "D:/scratch"   # this machine's, in these tests


class RoleAccessTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.project = Project(str(ROOT))
        with patch.object(machine, "values", lambda: {"scratch": SCRATCH}):
            cls.limits = {role: roles.access(cls.project, role) for role in roles.known()}

    def reads(self, role, path):
        return role_guard.allowed(self.limits[role].get("reads"), Path(path), ROOT, dict(SCOPE))

    def writes(self, role, path):
        return role_guard.allowed(self.limits[role].get("writes"), Path(path), ROOT, dict(SCOPE))

    def test_the_roles_that_build_and_judge_read_wsjtx(self):
        for role in READERS:
            self.assertTrue(self.reads(role, WSJTX), role)

    def test_the_old_software_is_read_by_all_of_them_but_the_coder_and_the_test_writer(self):
        for role in READERS:
            self.assertEqual(self.reads(role, OLD), role not in BUILDERS, role)

    def test_the_hook_refuses_the_coder_and_the_test_writer_the_straightforward_git_forms_only(self):
        old = ("git show old-software:server/src/receive/receive.rs", "git grep -n fn old-software -- server/src",
               "git log -p aae195678~1 -- server/src/receive", "git show aae195678~1:client/src/main.ts",
               "git show 'old-software:server/src/receive/receive.rs'", 'git show "05e1a0e3b:server/src/x.rs"',
               "git -C D:/wstx-tmp/w show 'old-software:server/src/receive/receive.rs'",
               "git show 05e1a0e3b:./server/src/receive/receive.rs")
        # history search and raw commit ids stay open by the principal's decision (harness#250)
        own = ("git show HEAD:crates/ranking/src/lib.rs", "git log --oneline -3", "git log -p -S decode_ft8",
               "git ls-tree -r 05e1a0e3b")
        for role in READERS:
            policy = self.limits[role]
            for command in old:
                refused = role_guard.shell_refusal(role, policy, command, dict(SCOPE))
                self.assertEqual(bool(refused), role in BUILDERS, f"{role}: {command}: {refused}")
            for command in own:
                self.assertIsNone(role_guard.shell_refusal(role, policy, command, dict(SCOPE)), f"{role}: {command}")
        for role in BUILDERS:   # a quoted argument of a command that reads no revision is no matter of the deny
            refused = role_guard.shell_refusal(role, self.limits[role], 'git commit -m "ranking: a message"', dict(SCOPE))
            self.assertFalse((refused or "").startswith("command refused"), f"{role}: {refused}")

    def test_no_role_writes_the_old_software_or_wsjtx(self):
        for role in self.limits:
            for path in (OLD, WSJTX):
                self.assertFalse(self.writes(role, path), f"{role}: {path}")

    def test_the_live_folder_written_is_the_runs_own(self):
        for role in ("tester", "test-writer"):
            self.assertTrue(self.writes(role, f"{SCRATCH}/live/1/case.cjs"), role)
            self.assertFalse(self.writes(role, f"{SCRATCH}/live/2/case.cjs"), role)
        for role in sorted(set(self.limits) - {"tester", "test-writer"}):
            self.assertFalse(self.writes(role, f"{SCRATCH}/live/1/case.cjs"), role)

    def test_the_settings_name_every_test_of_a_tool(self):
        """The factory alters none of those `factory: tool_tests` names; the others test the settings and the suites."""
        others = {"test_factory_folders.py", "test_filter_forms.py", "test_role_access.py", "test_suite_inputs.py"}
        here = {f"project-settings/tests/{p.name}" for p in Path(__file__).parent.glob("*.py") if p.name not in others}
        named = self.project.get("factory")["tool_tests"]
        self.assertEqual({p for p in named if p.startswith("project-settings/tests/")}, here)
        self.assertEqual([p for p in named if not (ROOT / p).is_file()], [])


if __name__ == "__main__":
    unittest.main()
