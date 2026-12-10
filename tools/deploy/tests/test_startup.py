"""startup.ps1: the ShipBay's startup procedure starts the task only when it does not run and
passes only on the installed package's own probe.

The git common dir, the scheduled task, the probe (powershell.exe) and the sleep are mock
functions; the package folder is a temporary fake. Nothing is started and no station is read.
"""
import json
import os
import tempfile
import unittest

import pwsh

HERE = os.path.dirname(os.path.abspath(__file__))
STARTUP = os.path.join(os.path.dirname(HERE), "startup.ps1")
COMMIT = "1234567890" + "ab" * 15
OTHER = "f" * 40
PASS = "PROBE PASS 123456789 PID 4242"
NOT_YET = "PROBE FAIL port 18081 has 0 listening processes, expected 1"


def prelude(log, common, state="Ready", probes=((0, PASS),)):
    """`probes`: (exit, last line) of each probe call in order, the last one repeated."""
    rcs = ",".join(str(rc) for rc, _ in probes)
    lines = ",".join(pwsh.ps_quote(line) for _, line in probes)
    return f"""
$global:Log = {pwsh.ps_quote(log)}
function Note($t) {{ Add-Content -LiteralPath $global:Log -Value $t }}
function git {{ $global:LASTEXITCODE = 0; {pwsh.ps_quote(common)} }}
function Get-ScheduledTask {{ param($TaskName) Note "read task $TaskName"; [pscustomobject]@{{ State = {pwsh.ps_quote(state)} }} }}
function Start-ScheduledTask {{ param($TaskName) Note "start task $TaskName" }}
function Start-Sleep {{ param($Seconds) }}
$global:ProbeRcs = @({rcs}); $global:ProbeLines = @({lines}); $global:ProbeCall = 0
function powershell.exe {{
  Note "probe $($args -join ' ')"
  $i = [Math]::Min($global:ProbeCall, $global:ProbeRcs.Count - 1); $global:ProbeCall++
  'expect: ...'; $global:ProbeLines[$i]; $global:LASTEXITCODE = $global:ProbeRcs[$i] }}
"""


class StartupTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.common = os.path.join(self.tmp.name, "repo", ".git")
        self.package = os.path.join(self.common, "harness-parallel", "resources", "station-update", "packages", COMMIT[:9])
        self.probe = os.path.join(self.package, "deploy", "tools", "deploy", "station-probe.ps1")
        os.makedirs(os.path.dirname(self.probe))
        with open(self.probe, "w", encoding="utf-8") as f:
            f.write("# the package's probe\n")
        self.manifest(COMMIT)
        self.log = os.path.join(self.tmp.name, "system.log")

    def tearDown(self):
        self.tmp.cleanup()

    def manifest(self, commit):
        with open(os.path.join(self.package, "manifest.json"), "w", encoding="utf-8") as f:
            json.dump({"source_commit": commit}, f)

    def run_startup(self, commit=COMMIT, ready="30", **mode):
        return pwsh.run(STARTUP, ["-Commit", commit, "-Repo", os.path.join(self.tmp.name, "repo"), "-ReadySeconds", ready],
                        prelude(self.log, self.common, **mode))

    def system(self):
        if not os.path.exists(self.log):
            return []
        with open(self.log, encoding="utf-8") as f:
            return f.read().splitlines()

    def test_a_stopped_station_is_started_and_passes_on_the_packages_own_probe(self):
        rc, out = self.run_startup(probes=((1, NOT_YET), (1, NOT_YET), (0, PASS)))
        self.assertEqual(rc, 0, out)
        self.assertIn(f"STARTUP PASS {PASS}", out)
        probe = (f"probe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File {self.probe} "
                 f"-Manifest {os.path.join(self.package, 'manifest.json')}")
        self.assertEqual(self.system(), ["read task WSTX Rust Station HB9BLA", "start task WSTX Rust Station HB9BLA",
                                         probe, probe, probe])

    def test_a_running_station_is_not_started_again(self):
        rc, out = self.run_startup(state="Running")
        self.assertEqual(rc, 0, out)
        self.assertNotIn("start task WSTX Rust Station HB9BLA", self.system())

    def test_a_probe_that_never_passes_fails_with_its_last_line(self):
        rc, out = self.run_startup(ready="0", probes=((1, NOT_YET),))
        self.assertEqual(rc, 1, out)
        self.assertIn(f"STARTUP FAIL {NOT_YET}", out)
        self.assertNotIn("STARTUP PASS", out)

    def test_a_probe_that_cannot_run_ends_the_wait_at_once(self):
        rc, out = self.run_startup(probes=((2, "PROBE ERROR cannot read the package"), (0, PASS)))
        self.assertEqual(rc, 1, out)
        self.assertIn("STARTUP FAIL PROBE ERROR cannot read the package", out)
        self.assertEqual(len([line for line in self.system() if line.startswith("probe ")]), 1)

    def test_without_the_installed_package_of_the_commit_nothing_starts(self):
        for name, change in (("manifest of another commit", lambda: self.manifest(OTHER)),
                             ("no probe in the package", lambda: os.remove(self.probe)),
                             ("no manifest", lambda: os.remove(os.path.join(self.package, "manifest.json")))):
            with self.subTest(name):
                self.tearDown()
                self.setUp()
                change()
                rc, out = self.run_startup()
                self.assertEqual(rc, 2, out)
                self.assertIn(f"STARTUP ERROR no installed package of {COMMIT}", out)
                self.assertEqual(self.system(), [])

    def test_a_commit_that_is_not_40_lowercase_hex_is_refused(self):
        for commit in (COMMIT[:9], COMMIT.upper(), ""):
            with self.subTest(commit=commit):
                rc, out = self.run_startup(commit=commit)
                self.assertEqual(rc, 2, out)
                self.assertIn("STARTUP ERROR need -Commit", out)
                self.assertEqual(self.system(), [])


if __name__ == "__main__":
    unittest.main()
