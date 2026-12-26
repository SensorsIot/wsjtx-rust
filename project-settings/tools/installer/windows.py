"""What the install tool does with Windows: processes, the Start menu, "Installed apps", the scheduled task and the
key of the former station.

Task: reach Windows for an install
Used by: module

Tests put a stand-in in the place of `Windows`.
"""
import base64
import ctypes
import os
import subprocess
import sys
import winreg
from ctypes import wintypes
from dataclasses import dataclass
from pathlib import Path

from .outcome import Failed, Unreadable
from .places import START_SCRIPT, UNINSTALL_SCRIPT

APP_ENTRY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\wsjt-rust"
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32/WindowsPowerShell/v1.0/powershell.exe"
SCRIPT_LIMIT = 60           # seconds one PowerShell script gets
QUERY_AND_WAIT = 0x1000 | 0x100000      # PROCESS_QUERY_LIMITED_INFORMATION, SYNCHRONIZE
TERMINATE = 0x1
STILL_RUNS = 258            # WAIT_TIMEOUT

kernel = ctypes.WinDLL("kernel32", use_last_error=True)
kernel.OpenProcess.restype = kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
for name, arguments in {
        "OpenProcess": [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD],
        "CloseHandle": [wintypes.HANDLE],
        "WaitForSingleObject": [wintypes.HANDLE, wintypes.DWORD],
        "TerminateProcess": [wintypes.HANDLE, wintypes.UINT],
        "GetProcessTimes": [wintypes.HANDLE, *[ctypes.c_void_p] * 4],
        "QueryFullProcessImageNameW": [wintypes.HANDLE, wintypes.DWORD, ctypes.c_void_p, ctypes.c_void_p],
        "Process32FirstW": [wintypes.HANDLE, ctypes.c_void_p],
        "Process32NextW": [wintypes.HANDLE, ctypes.c_void_p]}.items():
    getattr(kernel, name).argtypes = arguments


class ProcessEntry(ctypes.Structure):
    _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("pid", wintypes.DWORD),
                ("heap", ctypes.c_size_t), ("module", wintypes.DWORD), ("threads", wintypes.DWORD),
                ("parent", wintypes.DWORD), ("priority", wintypes.LONG), ("flags", wintypes.DWORD),
                ("name", wintypes.WCHAR * 260)]


@dataclass(frozen=True)
class Process:
    pid: int
    created: int            # with the pid it names one process, also after the pid is used again
    path: Path              # None where Windows does not tell it


@dataclass(frozen=True)
class Task:
    enabled: bool
    running: bool


def _process(pid):
    """The Process, None where it runs no longer."""
    handle = kernel.OpenProcess(QUERY_AND_WAIT, False, pid)
    if not handle:
        # 5: it runs, but Windows does not let this user look at it.
        return Process(pid, 0, None) if ctypes.get_last_error() == 5 else None
    try:
        if kernel.WaitForSingleObject(handle, 0) != STILL_RUNS:
            return None
        times = [wintypes.FILETIME() for _ in range(4)]
        kernel.GetProcessTimes(handle, *map(ctypes.byref, times))
        size, name = wintypes.DWORD(32768), ctypes.create_unicode_buffer(32768)
        told = kernel.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(size))
        created = times[0].dwHighDateTime << 32 | times[0].dwLowDateTime
        return Process(pid, created, Path(name.value) if told else None)
    finally:
        kernel.CloseHandle(handle)


class Windows:
    app_entry = APP_ENTRY

    # Processes

    def processes(self, name):
        """The running processes of the program file `name`, wherever it stands."""
        snapshot = kernel.CreateToolhelp32Snapshot(0x2, 0)
        entry, found = ProcessEntry(), []
        entry.dwSize = ctypes.sizeof(entry)
        try:
            more = kernel.Process32FirstW(snapshot, ctypes.byref(entry))
            while more:
                if entry.name.lower() == name.lower():
                    found.append(entry.pid)
                more = kernel.Process32NextW(snapshot, ctypes.byref(entry))
        finally:
            kernel.CloseHandle(snapshot)
        return [process for process in map(_process, found) if process]

    def end_by_force(self, process):
        """End the one process, and no other that has its pid by now."""
        handle = kernel.OpenProcess(QUERY_AND_WAIT | TERMINATE, False, process.pid)
        if handle:
            try:
                if _process(process.pid) == process:
                    kernel.TerminateProcess(handle, 1)
                    kernel.WaitForSingleObject(handle, 10000)
            finally:
                kernel.CloseHandle(handle)

    def start_program(self, places):
        """Start the installed program: at normal priority, without a console window, and living on after this tool."""
        command = [str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                   str(places.program_folder / START_SCRIPT), "-DataDirectory", str(places.data)]
        flags = subprocess.NORMAL_PRIORITY_CLASS | subprocess.CREATE_NO_WINDOW
        # Its streams lead nowhere: the program inherits them, and a pipe would then never end.
        streams = dict.fromkeys(("stdin", "stdout", "stderr"), subprocess.DEVNULL)
        try:
            try:
                done = subprocess.run(command, creationflags=flags | subprocess.CREATE_BREAKAWAY_FROM_JOB,
                                      timeout=SCRIPT_LIMIT, **streams)
            except PermissionError:         # a job that lets no process leave it
                done = subprocess.run(command, creationflags=flags, timeout=SCRIPT_LIMIT, **streams)
        except subprocess.TimeoutExpired as e:
            raise Failed("Windows does not start the program") from e
        if done.returncode:
            raise Failed(f"Windows does not start the program ({START_SCRIPT} ended with {done.returncode})")

    def ctrl_c(self, process):
        """Give Ctrl+C to the console of the process."""
        subprocess.run([sys.executable, str(Path(__file__).with_name("ctrl_c.py")), str(process.pid)],
                       creationflags=subprocess.DETACHED_PROCESS, timeout=SCRIPT_LIMIT, check=False)

    # The entries

    def write_entries(self, places, version):
        """Make the Start menu entry and the one under "Installed apps" name this version."""
        places.start_menu.parent.mkdir(parents=True, exist_ok=True)
        script = places.program_folder / START_SCRIPT
        self._powershell(
            "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:ENTRY); $s.TargetPath = $env:TARGET;"
            " $s.Arguments = $env:ARGUMENTS; $s.WorkingDirectory = $env:FOLDER; $s.IconLocation = $env:PROGRAM + ',0';"
            " $s.WindowStyle = 7; $s.Description = 'FT8 and FT4 station'; $s.Save()",
            ENTRY=places.start_menu, TARGET=POWERSHELL, FOLDER=places.program_folder, PROGRAM=places.program,
            ARGUMENTS=f'-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "{script}"')
        uninstall = f'"{POWERSHELL}" -NoProfile -ExecutionPolicy Bypass -File "{places.program_folder / UNINSTALL_SCRIPT}"'
        values = {"DisplayName": "wsjt-rust", "DisplayVersion": version, "DisplayIcon": str(places.program),
                  "InstallLocation": str(places.program_folder), "UninstallString": uninstall,
                  "QuietUninstallString": uninstall + " -Quiet"}
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, self.app_entry) as key:
            for name, value in values.items():
                winreg.SetValueEx(key, name, 0, winreg.REG_SZ, value)
            for name in ("NoModify", "NoRepair"):
                winreg.SetValueEx(key, name, 0, winreg.REG_DWORD, 1)

    def remove_entries(self, places):
        places.start_menu.unlink(missing_ok=True)
        try:
            winreg.DeleteKey(winreg.HKEY_CURRENT_USER, self.app_entry)
        except FileNotFoundError:
            pass

    # The scheduled task

    def task(self, name):
        """The Task, None where there is none of this name."""
        said = self._powershell(
            "$t = Get-ScheduledTask | Where-Object TaskName -eq $env:TASK | Select-Object -First 1;"
            " if ($t) { $s = New-Object -ComObject Schedule.Service; $s.Connect();"
            " $n = @($s.GetRunningTasks(1) | Where-Object Name -eq $env:TASK).Count;"
            " '{0} {1}' -f $t.Settings.Enabled, $n }", TASK=name).split()
        return Task(said[0] == "True", int(said[1]) > 0) if said else None

    def switch_task(self, name, on):
        """Whether the task is on, or off, after Windows was asked for it. Windows may refuse a user without
        administrator rights."""
        act = "Enable" if on else "Disable"
        try:
            self._powershell(f"Get-ScheduledTask | Where-Object TaskName -eq $env:TASK | {act}-ScheduledTask | Out-Null",
                             TASK=name)
        except Failed:
            pass
        task = self.task(name)
        return task is not None and task.enabled == on

    def start_task(self, name):
        self._powershell("Get-ScheduledTask | Where-Object TaskName -eq $env:TASK | Start-ScheduledTask", TASK=name)

    # The key

    def sign(self, key, data):
        """The signature (ECDSA P-256, SHA-256) of the bytes with the user's key of this name."""
        try:
            said = self._powershell(
                "Add-Type -AssemblyName System.Core;"
                " $k = [Security.Cryptography.CngKey]::Open($env:KEY_NAME);"
                " $e = New-Object Security.Cryptography.ECDsaCng $k;"
                " $e.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256;"
                " [Convert]::ToBase64String($e.SignData([Convert]::FromBase64String($env:SIGNED)))",
                KEY_NAME=key, SIGNED=base64.b64encode(data).decode("ascii"))
            return base64.b64decode(said, validate=True)
        except (Failed, ValueError) as e:
            raise Unreadable("Windows does not sign with the station's key") from e

    @staticmethod
    def _powershell(script, **values):
        """What the script prints. It reads `values` from its environment, so none is taken for a command."""
        try:
            done = subprocess.run(
                [str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command",
                 "$ErrorActionPreference = 'Stop'; " + script],
                env={**os.environ, **{name: str(value) for name, value in values.items()}},
                stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
                creationflags=subprocess.CREATE_NO_WINDOW, timeout=SCRIPT_LIMIT, check=False)
        except (OSError, subprocess.TimeoutExpired) as e:
            raise Failed(f"PowerShell does not answer: {type(e).__name__}") from e
        if done.returncode:
            raise Failed("Windows refuses it: " + " ".join(done.stderr.split())[:300])
        return done.stdout.strip()


def is_installed(process, places):
    """Whether the process is the installed program."""
    return process.path is not None and os.path.normcase(process.path) == os.path.normcase(places.program)
