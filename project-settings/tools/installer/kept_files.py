"""The operator's files: which they are, their copies before an install, and the way back to them.

Task: keep the operator's files through an install
Used by: module

The names are those of the program's crates (`files.rs` of wsjt-rust-settings, `limits.rs` of
wsjt-rust-shacklog); test_install_windows.py compares them. In the dataDirectory every file counts but those
in `Logs` and in the tool's folder. A settingsDirectory is the operator's own folder and may hold other
things, so there only the files with a name of the program count.
"""
import hashlib
import json
import os
import re
import shutil
import time
from pathlib import Path

from . import limits
from .outcome import Unreachable

DIRECTORY_FILE = "settings_directory.json"
SHACK_SETTINGS = "shack_settings.json"
STRATEGIES = "operating_strategies.json"
SETTINGS = (DIRECTORY_FILE, SHACK_SETTINGS, STRATEGIES, "wanted_list.json", "most_wanted_list.json",
            "contest_file.json", "country_file.txt", "audio_last_names.json")
CALLSIGN_LOG = "wsjt-rust-shacklog-<callsign>.adi"
SHACK_LOG = "wsjt-rust-shacklog.adi"        # the log file without a callsign
JOURNALS = ("settings_step.open.json", "settings_step.left.json")
WEB_BIND = "127.0.0.1:8080"        # web_bind at the first start
LOGS = "Logs"


def _stems(*names):
    """The pattern of the names without their endings. A callsign has at most 32 characters, its "/" written "_"."""
    return "|".join(re.escape(name.rsplit(".", 1)[0]).replace("<callsign>", "[A-Z0-9_]{1,32}") for name in names)


STEMS = _stems(*SETTINGS, CALLSIGN_LOG, SHACK_LOG, "settings_step.json")
OF_PROGRAM = re.compile(rf"(?:{STEMS})\..+", re.I | re.A)
ASIDE_OR_COPY = re.compile(rf"(?:{STEMS})\.(?:aside-\d+|form-\d+-\d+)\.(?:json|txt|adi)", re.I | re.A)
LOG = re.compile(rf"(?:{_stems(CALLSIGN_LOG, SHACK_LOG)})\.adi", re.I | re.A)


def is_log(name):
    """Whether a file of this name is one the program reads as a log: none kept aside and no copy."""
    return bool(LOG.fullmatch(name))


def is_kept(name):
    """Whether a file of this name makes the dataDirectory one that holds the operator's files."""
    return name.lower() in (*SETTINGS, *JOURNALS) or is_log(name) or bool(ASIDE_OR_COPY.fullmatch(name))


def kept_in(folder):
    """The names of the kept files in the folder."""
    return sorted(p.name for p in folder.iterdir() if p.is_file() and is_kept(p.name)) if folder.is_dir() else []


def member(path, name, content=Path.read_bytes):
    """A member of a settings file, None where the file or the member cannot be read."""
    try:
        said = json.loads(content(path))
    except (OSError, ValueError):
        return None
    return said.get(name) if isinstance(said, dict) else None


def settled(data):
    """How to read a settings file of a program that may be saving. It replaces a file in two steps, named in its open
    journal: the file is away for a moment, or Windows still holds it. FileNotFoundError only where there is none;
    Unreachable where the file does not come in its time."""
    def content(path):
        until = time.monotonic() + limits.SAVING
        while True:
            try:
                return path.read_bytes()
            except FileNotFoundError:
                if not (data / JOURNALS[0]).exists() and not path.exists():
                    raise
            except OSError:
                pass
            if time.monotonic() >= until:
                raise Unreachable(f"the program's settings are not known: {path.name} cannot be read")
            time.sleep(0.05)
    return content


def settings_folder(data, content=Path.read_bytes):
    """The folder the settings and the shack's logs stand in: the settingsDirectory named, else the dataDirectory."""
    named = member(data / DIRECTORY_FILE, "settings_directory", content)
    if isinstance(named, str) and Path(named).is_absolute() and Path(named).is_dir():
        return Path(named)
    return data


def web_bind(data):
    """The address the program listens on, by its settings; the one of the first start where none are saved yet."""
    content = settled(data)
    bind = member(settings_folder(data, content) / SHACK_SETTINGS, "web_bind", content)
    return bind if isinstance(bind, str) and re.fullmatch(r"(\[[0-9A-Fa-f:.]+\]|[0-9.]+):\d{1,5}", bind) else WEB_BIND


def radio_port(data):
    """The serial port of the radio by the program's settings; None where they name none."""
    content = settled(data)
    place = member(settings_folder(data, content) / SHACK_SETTINGS, "cat_place", content)
    return place.get("serial_port") if isinstance(place, dict) else None


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def files(folder, data, own):
    """The operator's files in `folder`, as paths below it."""
    if not folder.is_dir():
        return []
    if folder != data:
        return sorted(p.name for p in folder.iterdir() if p.is_file() and OF_PROGRAM.fullmatch(p.name))
    apart = {(data / LOGS), own}
    return sorted(str(Path(at, name).relative_to(data)) for at, inside, names in os.walk(data)
                  if not _leave_out(Path(at), inside, apart) for name in names)


def _leave_out(at, inside, apart):
    """Keep os.walk out of the folders `apart`."""
    inside[:] = [name for name in inside if at / name not in apart]
    return False


def put(source, target):
    """Copy a file over `target` in one step. The copy has the file's times but is never read-only: Windows would
    neither replace nor remove it."""
    target.parent.mkdir(parents=True, exist_ok=True)
    waiting = target.with_name(target.name + ".wsjt-rust-install")
    shutil.copyfile(source, waiting)
    times = source.stat()
    os.utime(waiting, ns=(times.st_atime_ns, times.st_mtime_ns))
    os.replace(waiting, target)


def copy(data, own, copies):
    """Copy the operator's files to `copies`; [{path, files: {name: digest}}] of the folders they stand in."""
    if copies.exists():
        shutil.rmtree(copies)      # the copies of the install before, which has ended
    said = []
    for number, folder in enumerate(dict.fromkeys((data, settings_folder(data)))):
        digests = {}
        for name in files(folder, data, own):
            put(folder / name, copies / str(number) / name)
            digests[name] = digest(copies / str(number) / name)
        said.append({"path": str(folder), "files": digests})
    return said


def put_back(folders, data, own, copies, aside):
    """Make the operator's files as they were at `copy`: what was written or altered since goes to `aside`, and
    the copies go back. It can be repeated after it was cut off. The files set aside in all, as paths."""
    for number, folder in enumerate(folders):
        place, before = Path(folder["path"]), folder["files"]
        for name in files(place, data, own):
            if before.get(name) != digest(place / name):
                target = _free(aside / str(number) / name)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.move(place / name, target)
        for name in before:
            if not (place / name).exists():
                put(copies / str(number) / name, place / name)
    return sorted(p for p in aside.rglob("*") if p.is_file()) if aside.is_dir() else []


def _free(path):
    """The path, with a number where a file of that name stands."""
    number, free = 1, path
    while free.exists():
        number += 1
        free = path.with_name(f"{path.stem} ({number}){path.suffix}")
    return free
