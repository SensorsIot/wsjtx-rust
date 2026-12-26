"""Tests of what the install tool does with Windows, git and the network, in temporary folders.

The program is a small one that rustc builds here under the name wsjt-rust.exe: it notes its TLS files and
sleeps. The registry, the scheduled task and the certificate are stand-ins; the tests read and write none of
this PC's.
"""
import ctypes
import http.server
import json
import os
import re
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from ctypes import wintypes
from pathlib import Path
from unittest import mock

from install_stand_ins import remove_folder         # it makes the tool's modules known too

import install
from installer import (adif, builder, former_strategies, kept_files, program_files, rules, web, windows)
from installer.outcome import Failed, NotNow, Unreachable, Unreadable
from installer.places import Places

REPOSITORY = Path(__file__).resolve().parents[2]
PROGRAM = """
#![windows_subsystem = "windows"]
fn main() {
    let folder = std::env::current_exe().unwrap().parent().unwrap().to_owned();
    let of = |name| std::env::var(name).unwrap_or_default();
    let said = format!("{}\\n{}", of("WSJT_RUST_TLS_CERT"), of("WSJT_RUST_TLS_KEY"));
    std::fs::write(folder.join("started.new"), said).unwrap();
    std::fs::rename(folder.join("started.new"), folder.join("started.txt")).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(120));
}
"""


def wait_for(holds, seconds=30):
    until = time.monotonic() + seconds
    while not (found := holds()):
        if time.monotonic() > until:
            raise AssertionError("it does not happen in its time")
        time.sleep(0.05)
    return found


def read_when_whole(path):
    """The text of a file that another program renames into place, once Windows lets it be read: the
    renaming program still holds the file for a moment when its new name is already there."""
    def text():
        try:
            return path.read_text(encoding="utf-8")
        except (FileNotFoundError, PermissionError):
            return None
    return wait_for(text)


class Folder(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="wsjt-rust-install-"))
        self.addCleanup(remove_folder, self.folder)
        local = self.folder / "Local"
        self.places = Places(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust",
                             start_menu=self.folder / "menu" / "wsjt-rust.lnk", former=local / "WstxRust",
                             work=self.folder / "work", local=local)
        self.places.data.mkdir(parents=True)


class ReadWhenWhole(Folder):
    def test_a_file_still_held_by_its_renaming_is_read_once_it_is_let_go(self):
        path = self.folder / "started.txt"
        path.write_text("said", encoding="utf-8")
        kernel = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel.CreateFileW.restype = wintypes.HANDLE
        kernel.CreateFileW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                                       wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE)
        kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
        delete, share_all, open_existing = 0x10000, 7, 3        # as a rename opens the file
        held = kernel.CreateFileW(str(path), delete, share_all, None, open_existing, 0, None)
        self.assertNotEqual(held, wintypes.HANDLE(-1).value)
        let_go = threading.Timer(0.3, kernel.CloseHandle, (held,))
        self.addCleanup(let_go.join)
        try:
            with self.assertRaises(PermissionError):
                path.read_text(encoding="utf-8")
        finally:
            let_go.start()
        self.assertEqual(read_when_whole(path), "said")


class InstalledProgram(Folder):
    @classmethod
    def setUpClass(cls):
        cls.built = Path(tempfile.mkdtemp(prefix="wsjt-rust-install-"))
        cls.addClassCleanup(remove_folder, cls.built)
        (cls.built / "main.rs").write_text(PROGRAM, encoding="utf-8")
        subprocess.run(["rustc", "--edition", "2021", "-o", "wsjt-rust.exe", "main.rs"], cwd=cls.built, check=True)
        (cls.built / "beside.dll").write_text("library", encoding="utf-8")

    def setUp(self):
        super().setUp()
        self.windows = windows.Windows()
        version = builder.Built(self.built / "wsjt-rust.exe", (self.built / "beside.dll",), "0.1.0+test", 2)
        program_files.place(self.places, version, "a" * 40, lambda: None)
        self.addCleanup(self.end_all)

    def running(self):
        """The test's own programs; those of the PC stand elsewhere."""
        return [p for p in self.windows.processes("wsjt-rust.exe") if windows.is_installed(p, self.places)]

    def end_all(self):
        for process in self.running():
            self.windows.end_by_force(process)

    def start(self):
        self.windows.start_program(self.places)
        return read_when_whole(self.places.program_folder / "started.txt").split("\n")

    def uninstall(self):
        entry = self.folder / "app entry"
        entry.mkdir(exist_ok=True)
        self.places.start_menu.parent.mkdir(exist_ok=True)
        self.places.start_menu.write_text("entry", encoding="utf-8")
        return subprocess.run(
            [str(windows.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
             str(self.places.program_folder / "uninstall.ps1"), "-StartMenuEntry", str(self.places.start_menu),
             "-AppEntry", str(entry), "-Record", str(self.places.record), "-Quiet"],
            capture_output=True, text=True, check=False), entry

    def test_the_program_is_started_found_and_ended(self):
        self.assertEqual(self.running(), [])
        self.assertEqual(self.start(), ["", ""])
        process, = self.running()
        self.assertGreater(process.created, 0)
        other = windows.Process(process.pid, process.created - 1, process.path)
        self.windows.end_by_force(other)            # another process that had this pid before
        self.assertEqual(self.running(), [process])
        self.windows.end_by_force(process)
        self.assertEqual(self.running(), [])

    def test_the_program_gets_the_tls_files_of_its_data_directory(self):
        for name in ("server.pem", "server.key.pem"):
            (self.places.data / name).write_text("invented", encoding="utf-8")
        self.assertEqual(self.start(), [str(self.places.data / "server.pem"), str(self.places.data / "server.key.pem")])

    def test_a_program_that_cannot_be_started_is_a_failure(self):
        self.places.program.unlink()
        with self.assertRaises(Failed):
            self.windows.start_program(self.places)

    def test_the_uninstall_leaves_the_operators_files(self):
        program_files.keep_previous(self.places)
        kept = ("shack_settings.json", "wsjt-rust-shacklog.adi", "server.pem", "server.key.pem", "Logs/today.log")
        for name in kept:
            path = self.places.data / name
            path.parent.mkdir(exist_ok=True)
            path.write_text("mine", encoding="utf-8")
        done, entry = self.uninstall()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertFalse(self.places.program_folder.exists())
        self.assertFalse(self.places.start_menu.exists() or entry.exists())
        self.assertTrue(all((self.places.data / name).is_file() for name in kept))

    def test_the_uninstall_refuses_while_the_program_runs_or_an_install_is_unfinished(self):
        self.start()
        done, entry = self.uninstall()
        self.assertEqual(done.returncode, 1)
        self.assertIn("Close it", done.stdout)
        self.end_all()
        self.places.own.mkdir()
        self.places.record.write_text(json.dumps({"form": 1, "install": {"reached": "begun"}}), encoding="utf-8")
        done, entry = self.uninstall()
        self.assertEqual(done.returncode, 1)
        self.assertIn("not finished", done.stdout)
        self.assertTrue(self.places.program.is_file() and self.places.start_menu.exists() and entry.exists())
        self.places.record.write_text(json.dumps({"form": 1, "install": None}), encoding="utf-8")
        self.assertEqual(self.uninstall()[0].returncode, 0)

    def test_the_entries_start_and_uninstall_the_program(self):
        registry = mock.MagicMock()
        with mock.patch.object(windows, "winreg", registry):
            self.windows.write_entries(self.places, "0.1.0+test")
        values = {call.args[1]: call.args[4] for call in registry.SetValueEx.call_args_list}
        self.assertEqual((values["DisplayName"], values["DisplayVersion"]), ("wsjt-rust", "0.1.0+test"))
        self.assertIn(str(self.places.program_folder / "uninstall.ps1"), values["UninstallString"])
        said = self.windows._powershell(
            "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:ENTRY); $s.TargetPath; $s.Arguments",
            ENTRY=self.places.start_menu)
        self.assertIn("powershell.exe", said)
        self.assertIn(str(self.places.program_folder / "start.ps1"), said)


class ConsoleProgram(Folder):
    def test_ctrl_c_ends_a_console_program_in_order(self):
        ready, ended = self.folder / "ready", self.folder / "ended"
        script = self.folder / "console.py"
        # A program inherits from the one that started it whether Ctrl+C counts, so this one says so itself.
        script.write_text("import ctypes, pathlib, sys, time\nctypes.windll.kernel32.SetConsoleCtrlHandler(None, 0)\n"
                          "try:\n    pathlib.Path(sys.argv[1]).touch()\n    time.sleep(60)\n"
                          "except KeyboardInterrupt:\n    pathlib.Path(sys.argv[2]).touch()\n", encoding="utf-8")
        program = subprocess.Popen([sys.executable, str(script), str(ready), str(ended)],
                                   creationflags=subprocess.CREATE_NO_WINDOW)
        self.addCleanup(program.kill)
        wait_for(ready.is_file)
        windows.Windows().ctrl_c(windows.Process(program.pid, 0, None))
        program.wait(timeout=30)
        self.assertTrue(ended.is_file())


class ScheduledTask(Folder):
    """The scripts for the task, with functions in the place of the commands they call."""
    COMMANDS = """
        function State { Get-Content -LiteralPath $env:STATE }
        function Get-ScheduledTask {
            foreach ($name in 'another', 'the station') {
                [pscustomobject]@{ TaskName = $name; Settings = @{ Enabled = (State) -eq 'on' } } }
        }
        function Disable-ScheduledTask { process { if ($env:REFUSES) { throw 'access' }; Act $_ 'off' } }
        function Enable-ScheduledTask { process { Act $_ 'on' } }
        function Start-ScheduledTask { process { Act $_ 'started' } }
        function Act($task, $state) {
            if ($task.TaskName -ne 'the station') { throw 'another task' }
            Set-Content -LiteralPath $env:STATE $state }
        function New-Object {
            $service = [pscustomobject]@{}
            $service | Add-Member ScriptMethod Connect { }
            $service | Add-Member ScriptMethod GetRunningTasks { [pscustomobject]@{ Name = 'the station' } } -PassThru }
    """

    def setUp(self):
        super().setUp()
        self.state, self.refuses = self.folder / "state", ""
        self.state.write_text("on", encoding="utf-8")
        real = windows.Windows._powershell
        self.windows = windows.Windows()
        self.windows._powershell = lambda script, **values: real(
            self.COMMANDS + script, STATE=self.state, REFUSES=self.refuses, **values)

    def test_the_task_is_read_switched_and_started(self):
        self.assertIsNone(self.windows.task("no such task"))
        self.assertEqual(self.windows.task("the station"), windows.Task(enabled=True, running=True))
        self.assertTrue(self.windows.switch_task("the station", False))
        self.assertFalse(self.windows.task("the station").enabled)
        self.assertTrue(self.windows.switch_task("the station", True))
        self.windows.start_task("the station")
        self.assertEqual(self.state.read_text(encoding="utf-8").strip(), "started")

    def test_a_refusal_is_told(self):
        self.refuses = "yes"
        self.assertFalse(self.windows.switch_task("the station", False))


class Key(unittest.TestCase):
    def test_a_signature_is_made_with_the_named_key(self):
        real = windows.Windows._powershell
        made = windows.Windows()
        # A key that is kept nowhere, in the place of the user's.
        made._powershell = lambda script, **values: real(script.replace(
            "[Security.Cryptography.CngKey]::Open($env:KEY_NAME)",
            "[Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256)"), **values)
        self.assertEqual(len(made.sign("invented", b"signed")), 64)

    def test_a_key_that_is_not_there_makes_the_state_unreadable(self):
        with self.assertRaises(Unreadable):
            windows.Windows().sign("wsjt-rust test: no such key", b"signed")


class Build(Folder):
    def setUp(self):
        super().setUp()
        self.repository = self.folder / "repository"
        for name, text in {"crates/settings/src/kept_form.rs": "const FORM_NUMBER: i64 = 7;\n",
                           "crates/shack/Cargo.toml": '[package]\nversion = "0.3.0"\n', "text": "first"}.items():
            path = self.repository / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        self.git("init", "--quiet")
        self.first = self.commit()
        (self.repository / "text").write_text("second", encoding="utf-8")
        self.second = self.commit()
        # In the place of cargo: it writes the program from the checkout, as slowly as it is told.
        script = self.folder / "cargo.py"
        script.write_text(
            "import os, pathlib, sys, time\n"
            "release = pathlib.Path(os.environ['CARGO_TARGET_DIR'], 'release')\n"
            "release.mkdir(parents=True, exist_ok=True)\n"
            "(release / 'part.txt').touch()\n"
            "time.sleep(float(sys.argv[1]))\n"
            "print('error: invented') if sys.argv[2] else None\n"
            "(release / 'one.dll').touch()\n"
            "(release / 'wsjt-rust.exe').write_text("
            "pathlib.Path('text').read_text() + os.environ['WSJT_RUST_SOURCE_COMMIT'])\n"
            "sys.exit(bool(sys.argv[2]))\n", encoding="utf-8")
        self.builder = builder.Builder(self.repository, self.places.work, install.Clock())
        self.cargo("0")

    def cargo(self, seconds, error=""):
        self.builder.command = lambda: [sys.executable, str(self.folder / "cargo.py"), seconds, error]

    def git(self, *arguments):
        environment = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        return subprocess.run(["git", "-c", "user.name=test", "-c", "user.email=test@example.invalid",
                               "-c", "core.hooksPath=/dev/null", "-c", "core.autocrlf=false", *arguments],
                              cwd=self.repository, env=environment, capture_output=True, text=True, check=True).stdout

    def commit(self):
        self.git("add", ".")
        self.git("commit", "--quiet", "-m", "test")
        return self.git("rev-parse", "HEAD").strip()

    def build(self, commit, seconds=60):
        return self.builder.build(commit, time.monotonic() + seconds)

    def test_exactly_the_commit_is_built(self):
        for commit, text in ((self.first, "first"), (self.second, "second"), (self.first, "first")):
            built = self.build(commit)
            self.assertEqual(built.program.read_text(encoding="utf-8"), text + commit)
            self.assertEqual((built.version, built.form_number), (f"0.3.0+{commit[:12]}", 7))
            self.assertEqual([path.name for path in built.libraries], ["one.dll"])
            (self.builder.source / "text").write_text("altered", encoding="utf-8")
            (self.builder.source / ".git" / "index.lock").touch()       # a checkout that was cut off

    def test_a_build_past_its_limit_is_stopped_and_goes_on_later(self):
        part, clock = self.builder.target / "release" / "part.txt", self.builder.clock

        def limit_when_under_way():
            wait_for(part.is_file)
            return 1000
        self.builder.clock = mock.Mock(now=limit_when_under_way)
        self.cargo("600")
        with self.assertRaises(NotNow):
            self.builder.build(self.first, 1000)
        self.assertTrue(part.is_file())
        self.builder.clock = clock
        self.cargo("0")
        self.build(self.first)

    def test_a_failing_build_gives_its_first_error(self):
        self.cargo("0", "error")
        with self.assertRaisesRegex(Failed, "error: invented"):
            self.build(self.first)

    def test_a_commit_that_is_not_there_fails(self):
        with self.assertRaisesRegex(Failed, "cannot be checked out"):
            self.build("f" * 40)


class Web(unittest.TestCase):
    def test_an_answer_over_http(self):
        class Handler(http.server.BaseHTTPRequestHandler):
            def do_POST(self):
                body = self.rfile.read(int(self.headers["Content-Length"]))
                self.send_response(201)
                self.send_header("Set-Cookie", "one=1")
                self.send_header("Set-Cookie", "two=2")
                self.end_headers()
                self.wfile.write(self.headers["Origin"].encode() + body)

            def log_message(self, *arguments):
                pass
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        site = web.Site(f"http://127.0.0.1:{server.server_port}")
        answer = site.ask("POST", "/session", b" body", {"Origin": "here"})
        self.assertEqual((answer.status, answer.body, answer.headers["set-cookie"]),
                         (201, b"here body", ["one=1", "two=2"]))

    def test_nothing_is_sent_to_a_program_with_another_certificate(self):
        folder = Path(tempfile.mkdtemp(prefix="wsjt-rust-install-"))
        self.addCleanup(remove_folder, folder)
        (folder / "server.pem").write_text(ssl.DER_cert_to_PEM_cert(b"the known one"), encoding="ascii")
        site = web.Site("https://192.0.2.1:8443", folder / "server.pem")
        for shown, sent in ((b"another one", 0), (b"the known one", 1)):
            with mock.patch.object(web.http.client, "HTTPSConnection") as connection:
                connection.return_value.sock.getpeercert.return_value = shown
                connection.return_value.getresponse.return_value.getheaders.return_value = []
                if sent:
                    site.ask("GET", "/")
                else:
                    with self.assertRaisesRegex(Unreachable, "another certificate"):
                        site.ask("POST", "/session", b"token")
                self.assertEqual(connection.return_value.request.call_count, sent)

    def test_nothing_is_sent_without_tls_beyond_this_pc(self):
        with mock.patch.object(web.http.client, "HTTPConnection") as connection:
            with self.assertRaises(Unreachable):
                web.Site("http://192.0.2.1:8080").ask("POST", "/session", b"token")
            connection.assert_not_called()


class SameAsTheProgram(unittest.TestCase):
    """The names and limits the tool repeats are those of the crates."""

    def source(self, path):
        return (REPOSITORY / "crates" / path).read_text(encoding="utf-8")

    def test_the_names_of_the_kept_files(self):
        named = set(re.findall(r'"([a-z_.]+\.(?:json|txt))"', self.source("settings/src/files.rs")))
        self.assertEqual({name for name in kept_files.SETTINGS if name not in named}, set())
        # A journal on its way to its name, and one of a step that has ended, hold nothing of the operator.
        passing = {"settings_step.json", "settings_step.ended.json"}
        self.assertEqual({name for name in named if not kept_files.is_kept(name)}, passing)

    def test_the_names_of_the_logs(self):
        named = dict(re.findall(r'const (FILE_NAME\w*): &str = "([^"]+)"', self.source("shacklog/src/limits.rs")))
        self.assertEqual(named, {"FILE_NAME": kept_files.CALLSIGN_LOG,
                                 "FILE_NAME_WITHOUT_CALLSIGN": kept_files.SHACK_LOG})
        without = named["FILE_NAME_WITHOUT_CALLSIGN"]
        logs = [without, *(named["FILE_NAME"].replace("<callsign>", own)
                           for own in ("N0CALL", "ea8_n0call", "A", "A" * 32))]
        beside = [without.replace(".adi", ".aside-12.adi"), *(log.replace(".adi", ".form-2-1.adi") for log in logs)]
        others = [*(named["FILE_NAME"].replace("<callsign>", own) for own in ("", "A" * 33, "N0CALL copy", "N0-CALL")),
                  *(log + ".new" for log in logs), *(log.replace("shacklog", "shacklogs") for log in logs)]
        for names, is_log, is_kept in ((logs, True, True), (beside, False, True), (others, False, False)):
            for name in (*names, *map(str.upper, names)):
                with self.subTest(name):
                    self.assertEqual((kept_files.is_log(name), kept_files.is_kept(name)), (is_log, is_kept))

    def test_the_form_number_is_found(self):
        self.assertTrue(builder.FORM.search(self.source("settings/src/kept_form.rs")))

    def test_the_shipped_strategies_and_contests(self):
        source = self.source("settings/src/strategy.rs")
        names = [re.search('DEFAULT_NAME: &str = "(.*)"', source)[1],
                 *re.findall(r'(?:dxcc|casual)\("([^"]+)"', source)]
        self.assertEqual(sorted(names), sorted(former_strategies.SHIPPED))
        contests = re.findall(r'contest\(\s*"([a-z0-9_]+)"', self.source("settings/src/contest.rs"))
        self.assertEqual(tuple(contests), former_strategies.CONTESTS)

    def test_the_bands_and_states(self):
        source = self.source("settings/src/rules.rs")
        bands = source[source.index("const ADIF_BANDS"):source.index("];")]
        self.assertEqual(re.findall(r'\("([^"]+)"', bands), rules.ADIF_BANDS)
        states = source[source.index("const US_STATES"):]
        self.assertEqual(re.findall('"([A-Z]{2})"', states[:states.index("];")]), rules.US_STATES)


class Words(unittest.TestCase):
    def test_a_line_names_no_user(self):
        local = Path.home() / "AppData" / "Local"
        places = Places(local / "p", local / "d", local / "s", local / "f", local / "w", local)
        path = str(local / "wsjt-rust" / "x")
        for spelled in (path, path.replace("\\", "\\\\"), path.replace("\\", "/"), str(Path.home() / "other")):
            self.assertNotIn(Path.home().name, install.without_user(f"it fails at '{spelled}'", places))

    def test_qsos_are_counted_by_what_tells_them_apart(self):
        one = b"text\n<EOH><CALL:6>DL1AAA<QSO_DATE:8>20250102<TIME_ON:6>120030<BAND:3>20M<MODE:3>FT8<EOR>"
        same = b"<eoh><call:6>dl1aaa<band:3>20m<qso_date:8:D>20250102<time_on:4>1200<mode:3>FT8<comment:5><eor><eor>"
        self.assertEqual((len(adif.records(one)), len(adif.records(same))), (1, 1))
        own = one.replace(b"<EOR>", b"<STATION_CALLSIGN:6>N0CALL<EOR>")
        other = one.replace(b"DL1AAA", b"F1BBBB")
        for logs, others, lacking in (([one], [same], 0), ([one], [], 1), ([one, same, own], [], 1), ([own], [one], 0),
                                      ([one, other], [], 2), ([one, other], [other, same], 0), ([], [one], 0)):
            self.assertEqual(adif.lacking(logs, others), lacking, (logs, others))


if __name__ == "__main__":
    unittest.main()
