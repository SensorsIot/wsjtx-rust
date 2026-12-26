"""The PC of the install tests: temporary folders, and stand-ins for Windows, the clock, the build, the program with
its MCP endpoint and the former station. Every file in it is invented.

The stand-in of the program does with its files what the program does: it reads its settings at the
start, writes audio_last_names.json then, and writes the shack log at a log import. With `callsign_logs` it
keeps one log for each callsign: it divides the log without a callsign at its start and keeps that file aside.
"""
import base64
import hashlib
import json
import os
import re
import shutil
import stat
import struct
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))

import install                                                  # noqa: E402
from installer import former_station, program_link              # noqa: E402
from installer.builder import Built                             # noqa: E402
from installer.outcome import Failed, NotNow, Unreachable       # noqa: E402
from installer.places import Places                             # noqa: E402
from installer.web import Answer                                # noqa: E402
from installer.windows import Process, Task                     # noqa: E402

OLD, NEW, NEXT = "a" * 40, "b" * 40, "c" * 40
TOKEN, PRIVATE_KEY, CERTIFICATE = "token-invented-5317", "key-invented-9921", "certificate-invented"
TASK = "WSTX Rust Station HB9BLA"
FORMER_URL = "https://192.0.2.7:8443"
HIGHLIGHTS = [{"highlight_class": "to_own_callsign", "on": True, "background": "#123456"}]
CONTESTS = ("ww_digi", "arrl_digi", "arrl_field_day", "arrl_vhf_jan", "arrl_vhf_jun", "arrl_vhf_sep", "iaru_50_mgm",
            "iaru_70_mgm", "ft8_activity")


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
    changes: dict = field(default_factory=dict)         # values it has other than they were written
    refuses_import: dict = None                         # (status 4xx) its answer to a log import
    miscounts: int = 0
    unusable: tuple = ()
    log_read: str = "records_read"
    callsign_logs: bool = False                         # it keeps one log for each callsign


class Program:
    """A running program with the values it read at its start."""

    def __init__(self, pc, commit, process):
        self.pc, self.commit, self.process, self.behaviour = pc, commit, process, pc.behaviours[commit]
        settings = self.file("shack_settings.json") or {}
        self.own = settings.get("callsign")         # the callsign of this run
        kept = {c["contest_id"]: c["keys"] for c in settings.pop("contest_keys", [])}
        shipped = {"ranking_keys": {"order": []}, "auto_keys": {"leave_mode": "contest"}, "highlights": HIGHLIGHTS}
        self.values = {
            "shack_closing": False, "log_file_read": self.behaviour.log_read,
            "unusable_saved": list(self.behaviour.unusable), "cat_place": None,
            "radio_not_ready": [], **settings,
            "operating_strategies": [{"name": name, "highlights": HIGHLIGHTS} for name in ("Default", "Casual")],
            "contests": [{"id": contest, **shipped, **kept.get(contest, {})} for contest in CONTESTS]}
        for strategy in (self.file("operating_strategies.json") or {}).get("operating_strategies", []):
            same = [s for s in self.values["operating_strategies"] if s["name"] == strategy["name"]]
            if same:
                same[0].update(strategy)
            else:
                self.values["operating_strategies"].append({"highlights": HIGHLIGHTS, **strategy})
        self.values.update(self.behaviour.changes)
        self.upload = b""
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
        act = {"wsjt_rust_read": self.read, "wsjt_rust_shack": self.act}[asked["name"]]
        status, result = act(**asked["arguments"])
        said = {"jsonrpc": "2.0", "id": 1, "result": {"structuredContent": {"v": 1, "status": status, "result": result}}}
        return Answer(200, {}, json.dumps(said).encode())

    def read(self, view, station=None):
        values = self.values if station is None else self.pc.stations.get(station, {})
        self.pc.asked(view)
        if view in self.pc.unreadable:
            return 500, {"code": "internal"}
        return (200, values[view]) if view in values else (404, {"code": "notFound"})

    def act(self, request, body):
        if request == "shack_close_answer":
            self.pc.closings.append(self.commit)
            if not self.behaviour.hears_closing:
                raise Unreachable("the request does not arrive")
            if self.behaviour.ends:
                self.pc.programs.remove(self)
            else:
                self.values["shack_closing"] = True
            return 200, {}
        assert request == "log_import", request
        if self.behaviour.refuses_import:
            return 409, self.behaviour.refuses_import
        if "bytes" not in body:
            self.upload = b""
            return 201, {}
        assert body["start"] == len(self.upload)
        self.upload += base64.b64decode(body["bytes"], validate=True)
        if len(self.upload) < body["total_bytes"]:
            return 202, {}
        given, added = self.take_in(self.upload)
        self.pc.happened("import")
        return 201, {"added": added - self.behaviour.miscounts, "present": given - added, "faults": []}


class Former:
    """The former station's program."""

    def __init__(self, pc, process):
        self.pc, self.process, self.logged_in, self.nonce = pc, process, 0, b"nonce-invented"

    def answer(self, method, path, body, headers):
        assert headers["Origin"] == FORMER_URL
        if (method, path) == ("POST", "/session"):
            assert (body.decode(), headers["Content-Type"]) == (TOKEN, "text/plain")
            self.logged_in = 1
            return Answer(204, {"set-cookie": ["session=invented; HttpOnly; Path=/"]}, b"")
        assert headers["Cookie"] == "session=invented"
        if path == "/authorization/v1/challenge":
            assert json.loads(body) == {"version": 1, "grant_id": "grant-invented"}
            return Answer(200, {}, json.dumps({
                "grant_id": "grant-invented", "public_key": "invented",
                "nonce": base64.urlsafe_b64encode(self.nonce).decode().rstrip("="),
                "scope": {"profile_id": "ic7300", "radio_id": "radio", "safety_revision": 7}}).encode())
        if path == "/authorization/v1/proof":
            signed = b"WSTX-AUTH-PROOF\x01" + b"".join(
                struct.pack(">I", len(part)) + part
                for part in (FORMER_URL.encode(), b"ic7300", b"radio", b"7", b"grant-invented", self.nonce))
            signature = json.loads(body)["signature"]
            assert base64.urlsafe_b64decode(signature + "=" * (-len(signature) % 4)) == Windows.signature(signed)
            self.logged_in = 2
            return Answer(204, {}, b"")
        assert self.logged_in == 2 and method == "GET"
        self.pc.asked(path)
        return Answer(200, {}, json.dumps(self.pc.former_state[path]).encode())


class Site:
    """The network of the PC."""

    def __init__(self, pc, url, certificate=None):
        self.pc, self.url, self.certificate = pc, url, certificate

    def ask(self, method, path, body=None, headers=None, timeout=10):
        self.pc.clock.time += 0.01
        if self.url == FORMER_URL and self.pc.former:
            assert self.certificate.read_text() == CERTIFICATE
            return self.pc.former.answer(method, path, body, headers or {})
        for program in self.pc.programs:
            bind = program.values.get("web_bind", "127.0.0.1:8080")
            if program.process.path == self.pc.places.program and self.url.endswith(":" + bind.rsplit(":", 1)[1]):
                return program.answer(method, path, body, headers or {})
        self.pc.clock.time += timeout
        raise Unreachable(f"{self.url} does not answer")


class Windows:
    """Windows, with the processes of this PC alone."""

    def __init__(self, pc):
        self.pc, self.entry, self.task_on, self.refuses_task = pc, None, True, False

    def processes(self, name):
        if name == "wstx-rust.exe":
            return [self.pc.former.process] if self.pc.former else []
        assert name == "wsjt-rust.exe"
        return [program.process for program in self.pc.programs]

    def end_by_force(self, process):
        self.pc.forced.append(process)
        self.pc.programs = [p for p in self.pc.programs if p.process != process]

    def start_program(self, places):
        commit = places.program.read_text(encoding="utf-8")
        assert not self.pc.programs and not self.pc.former, "two programs would use the radio"
        self.pc.starts.append(commit)
        if self.pc.behaviours[commit].starts:
            self.pc.run(commit)
        self.pc.happened("start")

    def ctrl_c(self, process):
        assert self.pc.former.process == process
        if self.pc.former_ends:
            self.pc.former = None
        self.pc.happened("ctrl-c")

    def write_entries(self, places, version):
        self.entry = version
        places.start_menu.parent.mkdir(parents=True, exist_ok=True)
        places.start_menu.write_text("entry", encoding="utf-8")
        self.pc.happened("entries")

    def remove_entries(self, places):
        self.entry = None
        places.start_menu.unlink(missing_ok=True)

    def task(self, name):
        assert name == TASK
        return Task(self.task_on, self.pc.former is not None) if self.pc.places.former.is_dir() else None

    def switch_task(self, name, on):
        assert name == TASK
        if not self.refuses_task:
            self.task_on = on
        self.pc.happened("task")
        return self.task_on == on

    def start_task(self, name):
        assert self.task_on and not self.pc.programs, "two programs would use the radio"
        self.pc.former = Former(self.pc, Process(900, self.pc.new_time(), Path("wstx-rust.exe")))
        self.pc.happened("start of the task")

    def sign(self, key, data):
        assert key == "WSTX-Agent-HB9BLA"
        return self.signature(data)

    @staticmethod
    def signature(data):
        return hashlib.sha256(b"signed" + data).digest() * 2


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
                             start_menu=folder / "menu" / "wsjt-rust.lnk", former=local / "WstxRust",
                             work=folder / "work", local=local)
        self.clock, self.windows, self.builder = Clock(), Windows(self), Builder(self)
        self.behaviours = {commit: Behaviour() for commit in (OLD, NEW, NEXT)}
        self.stations = {"A": {"station_letter": "A", "auto_on": False, "on_air": False, "tune_on": False,
                               "message_to_send": None, "other_callsign": None, "waiting_start": None,
                               "receive_ready": True}}
        self.programs, self.former, self.former_ends, self.unreadable = [], None, True, set()
        self.starts, self.closings, self.forced, self.builds, self.output = [], [], [], [], []
        self.build_seconds, self.times = 60, 0
        self.at_question = {}               # {view or path: [what is done after each time it is asked]}
        self.cut_after = None               # the number of the change after which the PC stops
        self.changes = 0
        self.former_state = {
            "/transmit": {"transmit": {"arm_state": "disarmed", "tune": False}, "ptt": "released",
                          "transmitting": False},
            "/contact": {"contact": None}, "/automation": {"run": {"state": "stopped"}}}
        for target in (program_link, former_station):
            patch = mock.patch.object(target, "Site", lambda *arguments: Site(self, *arguments))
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

    def install_former(self, files=None):
        """The former station, running. `files`: contents of its profile, beside or instead of those given here."""
        station = self.places.former / "station"
        profile = station / "profiles" / "ic7300"
        profile.mkdir(parents=True)
        (station / "secrets").mkdir()
        (self.places.former / "agent").mkdir()
        for path, text in {
                station / "active.json": json.dumps({"version": "0123abcde", "source_commit": "d" * 40}),
                station / "station-running.json": json.dumps({"process_id": 900, "url": FORMER_URL}),
                station / "secrets" / "server.pem": CERTIFICATE,
                station / "secrets" / "server.key.pem": PRIVATE_KEY,
                station / "secrets" / "access-token.txt": TOKEN + "\n",
                self.places.former / "agent" / "grant.json": json.dumps({"grant_id": "grant-invented"})}.items():
            path.write_text(text, encoding="utf-8")
        for name, said in {**former_profile(), **(files or {})}.items():
            if said is not None:
                (profile / name).write_bytes(said if isinstance(said, bytes) else json.dumps(said).encode())
        self.former = Former(self, Process(900, self.new_time(), Path("wstx-rust.exe")))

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
                            (program_files, "_remove"), (program_files, "_copy"), (procedure.former_files, "write"),
                            (procedure.former_files, "copy_tls"), (procedure, "write_whole")):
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
    def take_over(self):
        """The report of the take-over."""
        return self.places.take_over.read_text(encoding="utf-8")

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
        """The commits of the running programs, "former" for the former station."""
        return [program.commit for program in self.programs] + ["former"] * bool(self.former)

    def files(self, *folders, own=False):
        """{path: bytes} of every file of the folders, those of the PC's programs and the operator by default, without
        `Logs` and, but with `own`, without the tool's own folder."""
        found = {}
        for folder in folders or (self.places.program_folder, self.places.data, self.places.former):
            for path in folder.rglob("*") if folder.is_dir() else ():
                if path.is_file() and self.places.data / "Logs" not in path.parents \
                        and (own or self.places.own not in path.parents):
                    found[str(path.relative_to(folder.parent))] = path.read_bytes()
        return found

    def set_aside(self):
        folder = self.places.own / "set-aside"
        return {path.name: path.read_bytes() for path in folder.rglob("*") if path.is_file()} if folder.is_dir() else {}


def former_strategy(name="Hunting", **changes):
    """A strategy as the former station keeps it."""
    lists = {name: {"include": [], "exclude": []} for name in ("countries", "states", "cq_targets")}
    said = {"name": name, "class": "strategy", "bands": None, "order": ["new_dxcc_band_mode", "distance"],
            "filters": {"new": ["dxcc", "call"], "new_per": "band", "new_means": "not_worked",
                        "region": {"kind": "all"}, "min_snr_db": -20, "worked_since": {"kind": "all"},
                        "treat_73_as_cq": True, **lists},
            "contest": None, "callers_first": True, "leave": {"mode": "calls", "calls": 3, "calls_heard": 5},
            "tx_move_every": {"heard": 0, "not_heard": 2, "no_reports": 3}, "busy_pause": 1, "cq_when_idle": False,
            "cq_wait_periods": 3, "retry_minutes": 15}
    said["filters"].update(changes.pop("filters", {}))
    return {**said, **changes}


def contest_strategy(name="My contest", contest="ww_digi", **changes):
    lists = {name: {"include": [], "exclude": []} for name in ("countries", "states", "cq_targets")}
    return {**former_strategy(name), "class": "contest", "contest": contest, "order": [], "filters": lists,
            "leave": {"mode": "contest", "tx_changes": 4}, "bands": ["20m", "40m"], **changes}


def strategy_file(*strategies, continent="EU"):
    return {"schema_version": 4, "profile_id": "ic7300", "revision": 3,
            "configuration": {"continent": continent, "strategies": list(strategies)}}


def former_profile():
    """The former station's files."""
    return {
        "profile.json": {
            "callsign": "N0CALL", "locator": "JN36ab", "display_name": "invented", "agc": True, "power_limit_pct": 50,
            "endpoint": {"bind": "0.0.0.0:8443", "origin": "https://station.example:8443"},
            "audio": {"input_device": "{0.0.1.00000000}.{in}", "output_device": "{0.0.0.00000000}.{out}"},
            "control": {"mode": "cat", "endpoint": "icom7300://COM3?baud=115200&radio=94&controller=E0"},
            "native": {"radio_address": "192.0.2.9", "discovery_address": None, "register_port": 4992}},
        "udp.json": {
            "schema_version": 1, "profile_id": "ic7300", "revision": 2,
            "targets": [{"address": "127.0.0.1:2237", "enabled": True, "multicast_ttl": 1, "multicast_interface": None,
                         "messages": ["heartbeat", "status", "logged_adif"]},
                        {"address": "[ff02::1]:2240", "enabled": False, "multicast_ttl": 3,
                         "multicast_interface": "7", "messages": ["decode"]}]},
        "pskr.json": {"schema_version": 2, "profile_id": "ic7300", "enabled": True, "use": False},
        "qso-settings.json": {"schema_version": 1, "profile_id": "ic7300", "auto_seq": True, "call_first": False},
        "strategy.json": strategy_file(former_strategy(), contest_strategy()),
        "contacts.adi": log_of("DL1AAA", "F1BBB", "I1CCC")}
