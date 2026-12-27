"""The PC of the install tests: temporary folders, and stand-ins for Windows, the clock, the build and the program with
its MCP endpoint. Every file in it is invented.

The stand-in of the program does with its files what the program does: it reads its settings at the
start, and writes audio_last_names.json then. With `callsign_logs` it
keeps one log for each callsign: it divides the log without a callsign at its start and keeps that file aside.
"""
import json
import os
import re
import shutil
import stat
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import install                                                  # noqa: E402
from installer import program_link                              # noqa: E402
from installer.builder import Built                             # noqa: E402
from installer.outcome import Failed, NotNow, Unreachable       # noqa: E402
from installer.places import Places                             # noqa: E402
from installer.web import Answer                                # noqa: E402
from installer.windows import Process                           # noqa: E402

OLD, NEW, NEXT = "a" * 40, "b" * 40, "c" * 40


def remove_folder(folder):
    """Remove a test's folder, also the read-only files that git makes."""
    for path in folder.rglob("*"):
        if path.is_file():
            path.chmod(stat.S_IWRITE)
    shutil.rmtree(folder, ignore_errors=True)


class Cut(BaseException):
    """The PC stops: nothing after this point happens."""


def qso(call, minute, own=None):
    """A QSO's record; it names no own callsign without `own`."""
    named = f"<STATION_CALLSIGN:{len(own)}>{own}" if own else ""
    return (f"<CALL:{len(call)}>{call}<QSO_DATE:8>20250102<TIME_ON:6>12{minute:02}00<BAND:3>20m<MODE:3>FT8{named}"
            "<EOR>\n")


def log_of(*calls):
    return ("invented log\n<EOH>\n" + "".join(qso(call, minute) for minute, call in enumerate(calls))).encode()


def calls_in(log):
    """The callsigns of a log's QSOs, in order, read without the tool."""
    return re.findall(r"<CALL:\d+>([A-Z0-9/]+)", log.decode()) if log else []


class Clock:
    def __init__(self):
        self.time = 1000.0

    def now(self):
        return self.time

    def sleep(self, seconds):
        self.time += seconds

    def stamp(self):
        return f"20250102T{int(self.time):06}Z"


@dataclass
class Behaviour:
    """How the version of one commit behaves."""
    starts: bool = True
    answers: bool = True
    ends: bool = True
    hears_closing: bool = True                          # a request to close reaches it
    names: str = None                                   # the commit it names, its own by default
    unusable: tuple = ()
    log_read: str = "records_read"
    callsign_logs: bool = False                         # it keeps one log for each callsign


class Program:
    """A running program with the values it read at its start."""

    def __init__(self, pc, commit, process):
        self.pc, self.commit, self.process, self.behaviour = pc, commit, process, pc.behaviours[commit]
        settings = self.file("shack_settings.json") or {}
        self.own = settings.get("callsign")         # the callsign of this run
        self.values = {
            "shack_closing": False, "log_file_read": self.behaviour.log_read,
            "unusable_saved": list(self.behaviour.unusable), "cat_place": None,
            "radio_not_ready": [], **settings}
        (pc.settings_folder / "audio_last_names.json").write_text(f'{{"by": "{commit[:4]}"}}', encoding="utf-8")
        (pc.places.data / "Logs").mkdir(exist_ok=True)
        (pc.places.data / "Logs" / "today.log").write_text(commit, encoding="utf-8")
        if self.behaviour.callsign_logs and self.own:
            self.divide()

    def file(self, name):
        path = self.pc.settings_folder / name
        return json.loads(path.read_text(encoding="utf-8")) if path.is_file() else None

    def log(self, own):
        """The file that holds the QSOs of the own callsign."""
        of_callsign = f"-{own.replace('/', '_')}" if self.behaviour.callsign_logs else ""
        return self.pc.settings_folder / f"wsjt-rust-shacklog{of_callsign}.adi"

    def divide(self):
        """Take the records of the log without a callsign into the callsign logs, and keep it aside."""
        old = self.pc.settings_folder / "wsjt-rust-shacklog.adi"
        if old.is_file():
            self.take_in(old.read_bytes())
            number = 1
            while old.with_name(f"wsjt-rust-shacklog.aside-{number}.adi").exists():
                number += 1
            old.rename(old.with_name(f"wsjt-rust-shacklog.aside-{number}.adi"))
        if not self.log(self.own).exists():
            self.log(self.own).write_bytes(b"program log\n<EOH>\n")

    def take_in(self, data):
        """Add each record to the log of the callsign it names, that of this run where it names none; how many are
        given and how many are new. A log is replaced by a new file, as the program does it."""
        given = re.findall(rb"<CALL:.*?<EOR>\n", data, re.S)
        added = 0
        for record in given:
            own = self.own
            if self.behaviour.callsign_logs:
                if named := re.search(rb"<STATION_CALLSIGN:\d+>([A-Z0-9/]+)", record):
                    own = named[1].decode()
                else:
                    record = record.replace(b"<EOR>", f"<STATION_CALLSIGN:{len(own)}>{own}<EOR>".encode())
            log = self.log(own)
            there = log.read_bytes() if log.is_file() else b"program log\n<EOH>\n"
            if record not in there:
                added += 1
                new = log.with_name(log.name + ".new")
                new.write_bytes(there + record)
                os.replace(new, log)
        return len(given), added

    def log_qso(self, call, minute=59, own=None):
        """What the operator logs, under the callsign of this run or another one."""
        self.take_in(qso(call, minute, own).encode())

    def answer(self, method, path, body, headers):
        if not self.behaviour.answers:
            raise Unreachable("it does not answer")
        if (method, path) == ("GET", "/"):
            return Answer(200, {"x-wsjt-rust-source-commit": [self.behaviour.names or self.commit]}, b"")
        assert (method, path) == ("POST", "/mcp") and headers["MCP-Protocol-Version"] == "2025-11-25"
        asked = json.loads(body)["params"]
        act = {"wsjt_rust_read": self.read, "wsjt_rust_shack": self.act, "wsjt_rust_station": self.station_act}[asked["name"]]
        status, result = act(**asked["arguments"])
        said = {"jsonrpc": "2.0", "id": 1, "result": {"structuredContent": {"v": 1, "status": status, "result": result}}}
        return Answer(200, {}, json.dumps(said).encode())

    def read(self, view, station=None):
        values = self.values if station is None else self.pc.stations.get(station, {})
        self.pc.asked(view)
        if view in self.pc.unreadable:
            return 500, {"code": "internal"}
        if view in self.pc.unknown:         # as the program refuses a view it does not have
            return 400, {"code": "invalidRequest", "field": "view"}
        return (200, values[view]) if view in values else (404, {"code": "notFound"})

    def act(self, request, body):
        assert request == "shack_close_answer", request
        self.pc.closings.append(self.commit)
        if not self.behaviour.hears_closing:
            raise Unreachable("the request does not arrive")
        if self.behaviour.ends:
            self.pc.programs.remove(self)
            for station in self.pc.stations.values():
                station["auto_on"] = False         # the program always starts with Auto off
        else:
            self.values["shack_closing"] = True
        return 200, {}


    def station_act(self, station, request, body):
        assert (request, body) == ("set_auto", {"v": 1, "on": True}), (request, body)
        self.pc.auto_given.append((self.commit, station))
        self.pc.stations[station]["auto_on"] = not self.pc.refuses_auto
        return 200, {}


class Site:
    """The network of the PC."""

    def __init__(self, pc, url, certificate=None):
        self.pc, self.url, self.certificate = pc, url, certificate

    def ask(self, method, path, body=None, headers=None, timeout=10):
        self.pc.clock.time += 0.01
        for program in self.pc.programs:
            bind = program.values.get("web_bind", "127.0.0.1:8080")
            if program.process.path == self.pc.places.program and self.url.endswith(":" + bind.rsplit(":", 1)[1]):
                return program.answer(method, path, body, headers or {})
        self.pc.clock.time += timeout
        raise Unreachable(f"{self.url} does not answer")


class Windows:
    """Windows, with the processes of this PC alone."""

    def __init__(self, pc):
        self.pc, self.entry = pc, None

    def processes(self, name):
        assert name == "wsjt-rust.exe"
        return [program.process for program in self.pc.programs]

    def end_by_force(self, process):
        self.pc.forced.append(process)
        self.pc.programs = [p for p in self.pc.programs if p.process != process]

    def start_program(self, places):
        commit = places.program.read_text(encoding="utf-8")
        assert not self.pc.programs, "two programs would use the radio"
        self.pc.starts.append(commit)
        if self.pc.behaviours[commit].starts:
            self.pc.run(commit)
        self.pc.happened("start")

    def write_entries(self, places, version):
        self.entry = version
        places.start_menu.parent.mkdir(parents=True, exist_ok=True)
        places.start_menu.write_text("entry", encoding="utf-8")
        self.pc.happened("entries")

    def remove_entries(self, places):
        self.entry = None
        places.start_menu.unlink(missing_ok=True)


class Builder:
    def __init__(self, pc):
        self.pc, self.fails, self.late = pc, False, False

    def build(self, commit, until):
        self.pc.builds.append(commit)
        if self.fails:
            raise Failed("the build fails: error: invented")
        if self.late:
            self.pc.clock.time = until
            raise NotNow("the build does not end in its time")
        self.pc.clock.time += self.pc.build_seconds
        folder = self.pc.places.work / commit
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "wsjt-rust.exe").write_text(commit, encoding="utf-8")
        (folder / "libhamlib-4.dll").write_text("library of " + commit, encoding="utf-8")
        return Built(folder / "wsjt-rust.exe", (folder / "libhamlib-4.dll",), f"0.1.0+{commit[:12]}", 2)


class PC:
    """One PC, in a temporary folder that is removed at the end of the test."""

    def __init__(self, test):
        folder = Path(tempfile.mkdtemp(prefix="wsjt-rust-install-"))
        test.addCleanup(remove_folder, folder)
        local = folder / "Local"
        self.places = Places(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust",
                             start_menu=folder / "menu" / "wsjt-rust.lnk",
                             work=folder / "work", local=local)
        self.clock, self.windows, self.builder = Clock(), Windows(self), Builder(self)
        self.behaviours = {commit: Behaviour() for commit in (OLD, NEW, NEXT)}
        self.stations = {"A": {"station_letter": "A", "auto_on": False, "on_air": False, "tune_on": False,
                               "message_to_send": None, "other_callsign": None, "waiting_start": None,
                               "receive_ready": True}}
        self.programs, self.unreadable, self.unknown = [], set(), set()
        self.auto_given, self.refuses_auto = [], False
        self.starts, self.closings, self.forced, self.builds, self.output = [], [], [], [], []
        self.build_seconds, self.times = 60, 0
        self.at_question = {}               # {view: [what is done after each time it is asked]}
        self.cut_after = None               # the number of the change after which the PC stops
        self.changes = 0
        patch = mock.patch.object(program_link, "Site", lambda *arguments: Site(self, *arguments))
        patch.start()
        test.addCleanup(patch.stop)
        self._count_changes(test)

    # What the tests set up

    def install_version(self, commit=OLD, run=True, settings_directory=None):
        """A version that was installed before, with files of the operator."""
        folder, data = self.places.program_folder, self.places.data
        folder.mkdir(parents=True)
        data.mkdir(parents=True, exist_ok=True)
        (folder / "wsjt-rust.exe").write_text(commit, encoding="utf-8")
        (folder / "old.dll").write_text("only of the old version", encoding="utf-8")
        said = {"commit": commit, "version": f"0.1.0+{commit[:12]}", "files": ["old.dll"]}
        (folder / "version.json").write_text(json.dumps(said), encoding="utf-8")
        self.windows.entry = said["version"]
        if settings_directory:
            settings_directory.mkdir(parents=True)
            (settings_directory / "holiday.txt").write_text("not of the program", encoding="utf-8")
            (data / "settings_directory.json").write_text(
                json.dumps({"form_number": 2, "settings_directory": str(settings_directory)}), encoding="utf-8")
        kept = self.settings_folder
        (kept / "shack_settings.json").write_text(
            json.dumps({"form_number": 2, "shack_id": "0a1b2c3", "revision": 4, "callsign": "N0CALL"}),
            encoding="utf-8")
        (kept / "wsjt-rust-shacklog.adi").write_bytes(log_of("DL1AAA"))
        if run:
            self.run(commit)

    def run(self, commit, path=None):
        """Start a program without the tool."""
        self.times += 1
        process = Process(100 + self.times, self.new_time(), path or self.places.program)
        program = Program(self, commit, process)
        self.programs.append(program)
        return program

    def new_time(self):
        self.times += 1
        return self.times

    # What happens

    def asked(self, view):
        for act in self.at_question.get(view, [])[:1]:
            self.at_question[view].pop(0)
            act()

    def happened(self, what):
        """One change is made. The PC stops here where the test says so."""
        self.changes += 1
        if self.changes == self.cut_after:
            raise Cut(what)

    def _count_changes(self, test):
        """Count what the tool changes on the disk too."""
        from installer import kept_files, procedure, program_files, record

        def counted(owner, name):
            real = getattr(owner, name)

            def act(*arguments, **named):
                result = real(*arguments, **named)
                self.happened(name)
                return result
            patch = mock.patch.object(owner, name, act)
            patch.start()
            test.addCleanup(patch.stop)
        counted(record.Record, "save")
        for owner, name in ((kept_files, "copy"), (kept_files, "put_back"), (program_files, "keep_previous"),
                            (program_files, "_remove"), (program_files, "_copy"), (procedure, "write_whole")):
            counted(owner, name)

    # What the tests ask

    def do(self, act, commit):
        """The exit of a command of the tool."""
        return install.run(act, commit, self.places, self.windows, self.builder, self.clock, self.output.append)

    def install(self, commit=NEW):
        return self.do("install", commit)

    @property
    def said(self):
        return "\n".join(self.output)

    @property
    def report(self):
        return self.places.report.read_text(encoding="utf-8")

    @property
    def settings_folder(self):
        named = self.places.data / "settings_directory.json"
        if named.is_file():
            return Path(json.loads(named.read_text(encoding="utf-8"))["settings_directory"])
        return self.places.data

    @property
    def record(self):
        return json.loads(self.places.record.read_text(encoding="utf-8"))

    def runs(self):
        """The commits of the running programs."""
        return [program.commit for program in self.programs]

    def files(self, *folders, own=False):
        """{path: bytes} of every file of the folders, those of the PC's programs and the operator by default, without
        `Logs` and, but with `own`, without the tool's own folder."""
        found = {}
        for folder in folders or (self.places.program_folder, self.places.data):
            for path in folder.rglob("*") if folder.is_dir() else ():
                if path.is_file() and self.places.data / "Logs" not in path.parents \
                        and (own or self.places.own not in path.parents):
                    found[str(path.relative_to(folder.parent))] = path.read_bytes()
        return found

    def set_aside(self):
        folder = self.places.own / "set-aside"
        return {path.name: path.read_bytes() for path in folder.rglob("*") if path.is_file()} if folder.is_dir() else {}
