"""What the project adds to the roles (harness/project/config.yaml, `roles:`), judged by the harness's
role hook: the tester and the test-writer may run the candidate bench of their own issue with exactly
`-Start|-Stop|-Status -Issue <issue>`, switch the station with exactly `-To simulator|back`, run the
emulator with exactly `-Start|-Stop|-Status`, run a page script of their own live folder and write only
there; other arguments, another issue, a run without its scope and every other role are refused.
That the bench builds in the run's own CARGO_TARGET_DIR is candidate-bench.ps1's check, not the hook's.

The limits are those roles.access puts together from the config, judged with role_guard's
shell_refusal and allowed, the functions the PreToolUse hook calls. Nothing is run.
"""
import os
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "harness" / "general" / "core" / "tools"))
import role_guard  # noqa: E402
import roles  # noqa: E402
from project import Project  # noqa: E402

PS = "powershell -NoProfile -ExecutionPolicy Bypass -File "
BENCH = PS + "tools/test/powershell/candidate-bench.ps1"
RUN = PS + "tools/test/powershell/station-switch.ps1"
EMU = PS + "tools/test/powershell/emulator.ps1"
UP = PS + "D:/wstx-tmp/live/1/../../../Github/wsjtx-rust/tools/test/powershell/"
PREFLIGHT = PS + "tools/test/powershell/radio-preflight.ps1 -Status"
ALLOWED = (BENCH + " -Start -Issue 1", BENCH + " -Stop -Issue 1", BENCH + " -Status -Issue 1",
           RUN + " -To simulator", RUN + " -To back", EMU + " -Start", EMU + " -Stop", EMU + " -Status", PREFLIGHT,
           "node D:/wstx-tmp/live/1/case-2.cjs", "node D:/wstx-tmp/live/1/page_read.cjs")
REFUSED = (
    BENCH + " -Start -Issue 2",
    BENCH + " -Start",
    BENCH + " -Start -Issue 1 -Repo D:/wstx-tmp/live/1",
    BENCH + " -Start -Issue 1 -Station D:/wstx-tmp/live/1/station",
    BENCH + " -Start -Issue 1 -BuildRoot D:/x",
    BENCH + " -Start -Issue 1; " + BENCH + " -Stop -Issue 1",
    BENCH + " -Restart -Issue 1",
    BENCH + " -Start -Issue 12",
    UP + "candidate-bench.ps1 -Start -Issue 1",
    "node D:/wstx-tmp/live/2/case.cjs",
    "node D:/wstx-tmp/live/1/../2/case.cjs",
    "node D:/wstx-tmp/live/1/case.js",
    "node tools/test/node/bench-page.cjs",
    "node -e \"require('child_process')\"",
    "node D:/wstx-tmp/live/1/case.cjs && git push",
    PS + "harness/project/deploy/radio-preflight.ps1 -Status",
    PS + "harness/project/deploy/station-switch.ps1 -To back",
    PS + "harness/project/deploy/emulator.ps1 -Start",
    RUN,
    RUN + " -To simulator -DryRun",
    RUN + " -To back -DryRun",
    RUN + " -To simulator -Station D:/wstx-tmp/live/1/station",
    RUN + " -To back -Pin x.ps1",
    RUN + " -To simulator; " + RUN + " -To back",
    RUN + " -To Simulator2",
    RUN + " -To backup",
    UP + "station-switch.ps1 -To back",
    EMU,
    EMU + " -Start -DryRun",
    EMU + " -Start -Emulator D:/wstx-tmp/live/1/fake",
    EMU + " -Start -StateDir D:/wstx-tmp/live/1",
    EMU + " -Start -ReadySeconds 1",
    EMU + " -Start -Stop",
    EMU + " -Starts",
    EMU + " -Restart",
    EMU + " -Stop && " + RUN + " -To back",
    UP + "emulator.ps1 -Start",
)
OUTSIDE_THING_ROLES = ("tester", "test-writer")
SCOPE = {"issue": "1"}
RESERVE = "python harness/general/core/tools/reserve.py run simulator --by tester-1 -- "


class RoleAccessTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.project = Project(str(ROOT))
        cls.limits = {role: roles.access(cls.project, role) for role in roles.known()}

    def judge(self, role, command, scope=SCOPE):
        return role_guard.shell_refusal(role, self.limits[role], command, dict(scope))

    def writes(self, role, path, scope=SCOPE):
        return role_guard.allowed(self.limits[role].get("writes"), Path(path), ROOT, dict(scope))

    def test_the_outside_thing_roles_may_run_the_bench_switch_and_emulator_of_their_run(self):
        for role in OUTSIDE_THING_ROLES:
            for command in (*ALLOWED, *(c.replace("powershell ", "pwsh.exe ") for c in ALLOWED if c.startswith(PS))):
                self.assertIsNone(self.judge(role, command), f"{role}: {command}")

    def test_the_bench_runs_under_the_simulator_reservation(self):
        for role in OUTSIDE_THING_ROLES:
            for command in (BENCH + " -Start -Issue 1", RUN + " -To simulator"):
                self.assertIsNone(self.judge(role, RESERVE + command), f"{role}: {command}")
            self.assertIsNotNone(self.judge(role, RESERVE + BENCH + " -Start -Issue 2"), role)

    def test_other_arguments_another_issue_and_scripts_elsewhere_are_refused(self):
        for role in OUTSIDE_THING_ROLES:
            for command in REFUSED:
                self.assertIsNotNone(self.judge(role, command), f"{role}: {command}")

    def test_the_bench_the_preflight_and_page_scripts_need_the_runs_scope(self):
        for role in OUTSIDE_THING_ROLES:
            for command in (c for c in ALLOWED if not c.startswith((RUN, EMU))):
                self.assertIsNotNone(self.judge(role, command, scope={}), f"{role}: {command}")

    def test_every_other_role_is_refused(self):
        others = sorted(set(self.limits) - set(OUTSIDE_THING_ROLES))
        self.assertIn("coder", others)
        for role in others:
            for command in (*ALLOWED, *REFUSED):
                self.assertIsNotNone(self.judge(role, command), f"{role}: {command}")

    def test_the_live_folder_written_is_the_runs_own(self):
        for role in OUTSIDE_THING_ROLES:
            self.assertTrue(self.writes(role, "D:/wstx-tmp/live/1/case.cjs"), role)
            self.assertFalse(self.writes(role, "D:/wstx-tmp/live/2/case.cjs"), role)
            self.assertFalse(self.writes(role, "D:/wstx-tmp/live/1/case.cjs", scope={}), role)
        for role in sorted(set(self.limits) - set(OUTSIDE_THING_ROLES)):
            self.assertFalse(self.writes(role, "D:/wstx-tmp/live/1/case.cjs"), role)


if __name__ == "__main__":
    unittest.main()
