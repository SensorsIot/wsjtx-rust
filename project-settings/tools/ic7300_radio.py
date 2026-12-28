#!/usr/bin/env python3
"""Say whether the real IC-7300 is there, or run one command whose tests use it while the installed program is ended.

Task: give a suite's tests the port of the real IC-7300, and tell a missing radio from a failure
Used by: gate, tester, `real_devices:` of project-settings/config.yaml

    python project-settings/tools/ic7300_radio.py [--config FILE] --there
    python project-settings/tools/ic7300_radio.py [--config FILE] -- COMMAND...

`radio_runs: ic7300` of the project's settings (FILE, default project-settings/config.yaml) names
the reservation (`device`), the serial port (`port`), its CI-V rate (`baud`) and the folder the live runs write
below (`live_folder`).

--there prints `there` or `not there` and ends with 0: the radio answers a read of its frequency, or
the installed program holds the port and has its link to the radio there. Where neither can be told it
prints the reason on the error stream and ends with 1. It changes nothing on the radio.

COMMAND gets port and rate in PORT and BAUD, and in LIVE_FOLDER the folder of its ProductChangeRequest below
`live_folder`, which this tool makes; without a ProductChangeRequest (HARNESS_ROLE_ISSUE) it adds none. It runs only where the gate was given the radio
(`gate.py --device IC-7300`, HARNESS_DEVICE) and the PC has the port. An installed program that runs is
ended in order first, unless a station transmits or is about to, has a QSO, or the program cannot tell.
A process outside the harness's job object (Duty) starts it again after COMMAND, also where this tool is
ended by force. This tool then waits until the program answers, and receives if it did before.

Exit: COMMAND's exit code; 77 (INCONCLUSIVE, gate.py) where COMMAND did not run, or where each test
that failed says `inconclusive:` first, as with the radio off or no free spot on the band; 1 in place of
0 and 77 where the installed program is not back; 2 for a setting it cannot read.
"""
import argparse
import contextlib
import ctypes
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import uuid
from ctypes import wintypes
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ic7300_simulator import CONFIG, GATE_TOOLS, GRACE_SECONDS, INCONCLUSIVE, ROOT, Fault, machine, resolved   # noqa: E402
import reachability   # noqa: E402 (of the harness, whose folder ic7300_simulator has put on the path)
from processes import Group, started   # noqa: E402 (of the harness too)
from install import Clock   # noqa: E402
from installer import kept_files, limits   # noqa: E402
from installer.outcome import Failed, Unreachable, Unreadable   # noqa: E402
from installer.places import PROGRAM, Places   # noqa: E402
from installer.procedure import ANOTHER_RUNS   # noqa: E402
from installer.program_link import ProgramLink, site_of   # noqa: E402
from installer.windows import POWERSHELL, SCRIPT_LIMIT, Windows, is_installed   # noqa: E402

PORT, BAUD = "WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_RADIO_BAUD"
LIVE_FOLDER = "WSJT_RUST_TEST_LIVE_FOLDER"

# CI-V: from the controller (E0) to the IC-7300 (94) the read of its frequency (03), and the start of the answer.
READ_FREQUENCY = bytes.fromhex("FE FE 94 E0 03 FD")
FREQUENCY = bytes.fromhex("FE FE E0 94 03")
FREQUENCY_BYTES = 5      # after FREQUENCY, two digits each, and then FD
ANSWER_SECONDS = 5       # how long the radio is asked, once a second

# The files by which this tool and its Duty speak, in a folder of their own; each stands for one event.
BRIEF = "brief.json"
READY = "ready"          # the Duty has loaded all it needs
CLOSING = "closing"      # the program is asked to close from now on
OVER = "over"            # COMMAND has ended, or does not run
LEFT = "left"            # the program is not asked to close
# The Duty as a process: its arguments are the folder of this file, the harness and the folder of the two.
DUTY = ("import os, sys; sys.path.insert(0, sys.argv[1]); os.environ['HARNESS_PATH'] = sys.argv[2]; "
        "import ic7300_radio; ic7300_radio.do_duty(sys.argv[3])")


class Held(Exception):
    """Another program has the port open."""


class Unknown(Exception):
    """Whether the radio is there cannot be told, for the reason in its text."""


def settings(config):
    """`radio_runs: ic7300` of the settings file, checked."""
    data = yaml.safe_load(Path(config).read_text(encoding="utf-8"))
    runs = data.get("radio_runs") if isinstance(data, dict) else None
    try:
        runs = machine.filled(runs, machine.main_checkout(ROOT))
    except machine.MachineError as e:
        raise Fault(str(e)) from e
    entry = runs.get("ic7300") if isinstance(runs, dict) else None
    if not isinstance(entry, dict):
        raise Fault("radio_runs: ic7300 is not described")
    for key in ("device", "port", "live_folder"):
        if not isinstance(entry.get(key), str) or not entry[key]:
            raise Fault(f"radio_runs: ic7300: {key} is not a text")
    if not isinstance(entry.get("baud"), int):
        raise Fault("radio_runs: ic7300: baud is not a number")
    return entry


def ports():
    """The serial ports of this PC, as Windows lists them."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DEVICEMAP\SERIALCOMM") as key:
            return {winreg.EnumValue(key, i)[1].upper() for i in range(winreg.QueryInfoKey(key)[1])}
    except FileNotFoundError:       # no serial port at all
        return set()


def missing(entry, there):
    """Why the radio is not COMMAND's to use, or None."""
    if os.environ.get("HARNESS_DEVICE") != entry["device"]:
        return f"the run was not given the {entry['device']} (gate.py --device {entry['device']})"
    if entry["port"].upper() not in there:
        return f"no {entry['device']} at {entry['port']}: this PC has {', '.join(sorted(there)) or 'no serial port'}"
    return None


def live_folder(entry):
    """{LIVE_FOLDER: the folder of this run's ProductChangeRequest, made here}; {} without one."""
    issue = os.environ.get("HARNESS_ROLE_ISSUE", "")
    if not issue.isdecimal():       # a number only: it becomes the name of a folder
        return {}
    folder = Path(entry["live_folder"]) / issue
    folder.mkdir(parents=True, exist_ok=True)
    return {LIVE_FOLDER: str(folder)}


# The radio itself

class LineState(ctypes.Structure):
    """Windows' DCB. `flags` holds DTR and RTS among others."""
    _fields_ = [("length", wintypes.DWORD), ("baud", wintypes.DWORD), ("flags", wintypes.DWORD),
                ("reserved", wintypes.WORD), ("xon_limit", wintypes.WORD), ("xoff_limit", wintypes.WORD),
                ("byte_size", ctypes.c_ubyte), ("parity", ctypes.c_ubyte), ("stop_bits", ctypes.c_ubyte),
                ("characters", ctypes.c_char * 5), ("reserved_too", wintypes.WORD)]


@contextlib.contextmanager
def opened(port, baud):
    """(read, write) of the serial port at the rate with 8N1, no flow control, DTR and RTS off. A read ends after
    50 ms without a byte. Held where another program has the port; OSError where Windows refuses otherwise."""
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD,
                                   wintypes.DWORD, wintypes.HANDLE]
    kernel.BuildCommDCBW.argtypes = [wintypes.LPCWSTR, ctypes.c_void_p]
    for name in ("GetCommState", "SetCommState", "SetCommTimeouts"):
        getattr(kernel, name).argtypes = [wintypes.HANDLE, ctypes.c_void_p]
    for name in ("ReadFile", "WriteFile"):
        getattr(kernel, name).argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD,
                                          ctypes.POINTER(wintypes.DWORD), ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]

    def done(answer):
        if not answer:
            raise ctypes.WinError(ctypes.get_last_error())
    read_and_write, open_existing = 0xC0000000, 3
    handle = kernel.CreateFileW(rf"\\.\{port}", read_and_write, 0, None, open_existing, 0, None)
    if handle == wintypes.HANDLE(-1).value:
        code = ctypes.get_last_error()
        raise Held() if code in (5, 32) else ctypes.WinError(code)      # access denied, sharing violation
    try:
        state = LineState(length=ctypes.sizeof(LineState))
        done(kernel.GetCommState(handle, ctypes.byref(state)))
        line = f"baud={baud} parity=N data=8 stop=1 xon=off odsr=off octs=off dtr=off rts=off idsr=off"
        done(kernel.BuildCommDCBW(line, ctypes.byref(state)))
        done(kernel.SetCommState(handle, ctypes.byref(state)))
        # COMMTIMEOUTS: between two bytes, for each byte and in all of a read; for each byte and in all of a write.
        done(kernel.SetCommTimeouts(handle, ctypes.byref((wintypes.DWORD * 5)(0, 0, 50, 0, 500))))
        count = wintypes.DWORD()

        def read():
            byte = ctypes.create_string_buffer(1)
            done(kernel.ReadFile(handle, byte, 1, ctypes.byref(count), None))
            return byte.raw[:count.value]

        def write(data):
            done(kernel.WriteFile(handle, data, len(data), ctypes.byref(count), None))
        yield read, write
    finally:
        kernel.CloseHandle(handle)


def tells_frequency(said):
    """Whether the bytes hold the radio's whole answer to READ_FREQUENCY."""
    at = said.find(FREQUENCY)
    answer = said[at + len(FREQUENCY):][:FREQUENCY_BYTES + 1] if at >= 0 else b""
    return len(answer) == FREQUENCY_BYTES + 1 and answer[-1] == 0xFD


def radio_answers(port, baud):
    """Whether the radio at the port answers a read of its frequency; Held where another program has the port."""
    with opened(port, baud) as (read, write):
        for _ in range(ANSWER_SECONDS):
            write(READ_FREQUENCY)
            said, until = b"", time.monotonic() + 1
            while time.monotonic() < until:
                said += read()
                if tells_frequency(said):
                    return True
    return False


def is_there(entry, station):
    """Whether the radio is there; Unknown where that cannot be told."""
    if entry["port"].upper() not in ports():
        return False
    try:
        return radio_answers(entry["port"], entry["baud"])
    except Held:
        pass
    except OSError as e:
        raise Unknown(f"{entry['port']} cannot be used: Windows error {e.winerror}") from e
    if not station.running():
        raise Unknown(f"another program holds {entry['port']}")
    try:
        linked = kept_files.radio_port(station.places.data) if station.link().has_radio() else None
    except (Unreachable, Unreadable) as e:
        raise Unknown(f"{entry['port']} is held, and the installed program cannot be read") from e
    if not isinstance(linked, str) or linked.upper() != entry["port"].upper():
        raise Unknown(f"{entry['port']} is held, and the installed program has no link to the radio there")
    return True


# The installed program

class Station:
    """The installed program. No text it gives holds a value of the program's dataDirectory."""

    def __init__(self, places, windows, clock):
        self.places, self.windows, self.clock = places, windows, clock

    @classmethod
    def of_user(cls):
        return cls(Places.of_user(), Windows(), Clock())

    def running(self):
        """The processes of the installed program."""
        return [p for p in self.windows.processes(PROGRAM) if is_installed(p, self.places)]

    def link(self):
        return ProgramLink(site_of(self.places.data))

    def reasons(self):
        """Why the program that runs is not to be closed now, in words."""
        if any(not is_installed(p, self.places) for p in self.windows.processes(PROGRAM)):
            return [ANOTHER_RUNS]
        try:
            return self.link().reasons_to_wait(auto_counts=False)
        except (Unreachable, Unreadable):
            return ["the state of the installed program cannot be read"]

    def receives(self):
        """Whether a station receives, None where that cannot be read."""
        try:
            return self.link().receives()
        except (Unreachable, Unreadable):
            return None

    def closing(self):
        """Whether the program has taken a request to close, None where that cannot be read."""
        try:
            return self.link().closing()
        except (Unreachable, Unreadable):
            return None

    def has_ended(self, processes):
        """Whether these processes of the program have ended within the limit for a closing."""
        until = self.clock.now() + limits.CLOSE
        while set(processes) & set(self.running()):
            if self.clock.now() >= until:
                return False
            self.clock.sleep(limits.PAUSE)
        return True

    def not_back(self, received):
        """What the program does not do within the limit for a start, None once it does all: it answers, and
        receives where it `received` before."""
        until = self.clock.now() + limits.START
        while True:
            answers = bool(self.running()) and self.closing() is not None
            if answers and (not received or self.receives()):
                return None
            if self.clock.now() >= until:
                return "does not receive again" if answers else "does not answer"
            self.clock.sleep(limits.PAUSE)


class Duty:
    """To start the installed program again, from the request to close it on. A process outside the harness's job
    object does it, so that it outlives an end of the tool by force. That process loads all it needs before the
    request, as the checkout may be gone when a late closing ends."""

    def __init__(self, folder, station=None):
        """`station`: that of the process it runs in, by default one at the places the brief names."""
        self.folder = Path(folder)
        brief = json.loads((self.folder / BRIEF).read_text(encoding="utf-8"))
        places = Places(**{name: Path(path) for name, path in brief["places"].items()})
        self.station = station or Station(places, Windows(), Clock())
        self.tool, self.programs = brief["tool"], {tuple(program) for program in brief["programs"]}
        # Held open: the name of a job object is gone with its last handle.
        self.command = Group.open(brief["command"])
        if self.command is None:
            raise Failed("the tool that gave the duty has ended")
        self.until = None           # when a closing is late, known from the request on
        (self.folder / READY).touch()

    def _is(self, event):
        return (self.folder / event).exists()

    def is_over(self):
        """One look at how things stand, which starts the program when that is due; whether the duty has ended."""
        tool_runs = started(self.tool["pid"]) == self.tool["started"]    # before the events: it writes none after its end
        if self.until is None:
            if not self._is(CLOSING):
                return not tool_runs or self._is(LEFT)
            self.until = self.station.clock.now() + limits.CLOSE
        if self.programs & {(p.pid, p.created) for p in self.station.running()}:
            # A program that has taken the request never withdraws from it, however long its closing lasts.
            return self.station.clock.now() >= self.until and self.station.closing() is False
        if tool_runs and not self._is(OVER) or self.command.running():
            return False
        if not self.station.running():
            self.station.windows.start_program(self.station.places)
        return True


def do_duty(folder):
    """The process of the Duty."""
    try:
        duty = Duty(folder)
        while not duty.is_over():
            duty.station.clock.sleep(limits.PAUSE)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def run_outside(argv, folder):
    """Start argv in the folder outside every job object, without a visible window. It gets the environment of the
    user's session, not the caller's."""
    script = ("$ErrorActionPreference = 'Stop';"
              " $hidden = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ShowWindow = [uint16]0};"
              " $made = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{"
              "CommandLine = $env:OUTSIDE_COMMAND; CurrentDirectory = $env:OUTSIDE_FOLDER;"
              " ProcessStartupInformation = $hidden};"
              " exit [int]($made.ReturnValue -ne 0)")
    try:
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", script],
                              env={**os.environ, "OUTSIDE_COMMAND": subprocess.list2cmdline(argv), "OUTSIDE_FOLDER": str(folder)},
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                              creationflags=subprocess.CREATE_NO_WINDOW, timeout=SCRIPT_LIMIT, check=False)
    except (OSError, subprocess.TimeoutExpired) as e:
        raise Failed("PowerShell does not answer") from e
    if done.returncode:
        raise Failed("Windows does not start a process outside the job object")


class GivenDuty:
    """The tool's side of a Duty that stands ready."""

    def __init__(self, station, programs, command):
        """`command`: the name of the job object COMMAND runs in."""
        self.folder = Path(tempfile.mkdtemp(prefix="wsjt-rust-radio-"))
        brief = {"tool": {"pid": os.getpid(), "started": started(os.getpid())}, "command": command,
                 "programs": [[p.pid, p.created] for p in programs],
                 "places": {name: str(path) for name, path in vars(station.places).items()}}
        (self.folder / BRIEF).write_text(json.dumps(brief), encoding="utf-8")
        try:
            # It stands in no folder that somebody may want to remove, such as the checkout.
            run_outside([sys.executable, "-P", "-c", DUTY, str(Path(__file__).resolve().parent), str(GATE_TOOLS.parents[1]),
                         str(self.folder)], station.places.local)
            until = station.clock.now() + SCRIPT_LIMIT
            while not (self.folder / READY).exists():
                if station.clock.now() >= until:
                    raise Failed("the process that starts the program again does not get ready")
                station.clock.sleep(limits.PAUSE)
        except BaseException:
            shutil.rmtree(self.folder, ignore_errors=True)
            raise

    def tell(self, event):
        (self.folder / event).touch()

    def tell_last(self, event):
        """As `tell`, where the Duty may have ended and removed the folder."""
        with contextlib.suppress(FileNotFoundError):
            self.tell(event)


# COMMAND

def judged(command, env, group):
    """COMMAND's exit code, run in the harness's Group, its output passed through; 77 where its tests could judge
    nothing."""
    child = group.popen(resolved(command), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    said = []
    try:
        for line in child.stdout:
            said.append(line)
            sys.stdout.buffer.write(line)
            sys.stdout.flush()
        rc = child.wait()
    finally:
        if child.poll() is None:    # an abort: the tests set the radio back
            try:
                child.wait(GRACE_SECONDS)
            except subprocess.TimeoutExpired:
                group.end()
                child.wait()
        child.stdout.close()
    output = b"".join(said)
    nothing = reachability.judged_nothing(reachability.outcomes(output), rc, output)
    return INCONCLUSIVE if nothing else rc


def say(line):
    print(f"ic7300_radio: {line}", file=sys.stderr, flush=True)


def inconclusive(why):
    say(f"INCONCLUSIVE: {why}")
    return INCONCLUSIVE


def with_radio_free(command, env, station):
    """The exit code of COMMAND, run while the installed program is ended."""
    name = f"wsjt-rust-radio-{uuid.uuid4().hex}"
    with contextlib.closing(Group(name)) as group:
        programs = station.running()
        if not programs:
            return judged(command, env, group)
        if reasons := station.reasons():
            return inconclusive("; ".join(reasons))
        try:
            duty = GivenDuty(station, programs, name)
        except (Failed, OSError) as e:
            return inconclusive(f"the installed program is left alone, as nothing could start it again: {e}")
        received, reasons = station.receives(), station.reasons()      # once more, directly before the closing
        if received is None and not reasons:
            reasons = ["whether a station receives cannot be read"]
        if reasons:
            duty.tell_last(LEFT)
            return inconclusive("; ".join(reasons))
        try:
            duty.tell(CLOSING)
        except OSError:
            return inconclusive("the installed program is left alone: the process that starts it again has ended")
        try:
            station.link().close()
            if not station.has_ended(programs):
                return inconclusive(
                    "the installed program did not take the request to close and runs on" if station.closing() is False else
                    f"the installed program does not end within {limits.CLOSE} s; it is started again once it has ended")
            rc, lacks = None, None
            try:
                rc = judged(command, env, group)
            finally:                    # after Ctrl+C too
                duty.tell_last(OVER)
                if lacks := station.not_back(received):
                    say(f"the station is not back: the installed program {lacks}")
            return 1 if lacks and rc in (0, INCONCLUSIVE) else rc
        finally:
            duty.tell_last(OVER)


def main(argv=None, station=None):
    """`station`: the installed program, by default that of the user."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("--there", action="store_true", help="say whether the radio is there")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if args.there == bool(command):
        parser.error("either --there or -- COMMAND")
    try:
        entry = settings(args.config)
    except (Fault, OSError, yaml.YAMLError) as e:
        say(e)
        return 2
    station = station or Station.of_user()
    if args.there:
        try:
            print("there" if is_there(entry, station) else "not there")
        except Unknown as e:
            say(f"it cannot be told whether the {entry['device']} is there: {e}")
            return 1
        return 0
    if why := missing(entry, ports()):
        return inconclusive(why)
    try:
        live = live_folder(entry)
    except OSError as e:
        return inconclusive(f"the folder of the live run cannot be made: Windows error {e.winerror}")
    return with_radio_free(command, {**os.environ, PORT: entry["port"], BAUD: str(entry["baud"]), **live}, station)


if __name__ == "__main__":
    sys.exit(main())
