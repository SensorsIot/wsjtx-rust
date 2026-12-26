"""Print the identity of the simulators of the reservation `simulator`, for the reuse of a TestRun
on them (harness 2.4).

    python project-settings/tools/simulator_identity.py [FOLDER...]

Each FOLDER is a simulator's checkout (default FT-8-Simulator and IC-7300 simulator beside the main
checkout, the two a simulator suite starts). The identity of each names its files as they stand (a
digest of all but the Markdown texts), its pinned dependencies (a digest of requirements.lock.txt)
and the Python of its environment; the line holds them in the order of the folders and, for the default
ones, a digest of the simulators' settings on this PC without the serial ports. Exit 1, with
the reason on stderr, when any of them cannot be read: an unknown identity prevents reuse.
"""
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

import yaml

sys.path.append(os.environ["HARNESS_PATH"] + "/core/tools")   # set by the harness, whose settings this reads
import machine   # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
FOLDERS = ("../FT-8-Simulator", "../IC-7300 simulator")
SERIAL_PORTS = ("port", "tests_port", "not_ports")     # of `simulator_runs: ic7300`


def run(folder, *command):
    return subprocess.run(command, cwd=folder, capture_output=True, text=True, encoding="utf-8", check=True).stdout


def content(folder: Path) -> str:
    """A digest of every file of the checkout as it stands, committed or not, but the Markdown texts, which nothing
    runs. A line end counts the same in each form git gives it."""
    digest = hashlib.sha256()
    names = run(folder, "git", "ls-files", "--cached", "--others", "--exclude-standard", "-z").split("\0")
    for name in sorted({n for n in names if n and not n.lower().endswith(".md")}):
        file = folder / name
        there = file.read_bytes().replace(b"\r\n", b"\n") if file.exists() else None
        digest.update(json.dumps([name, None if there is None else hashlib.sha256(there).hexdigest()]).encode())
    return digest.hexdigest()[:16]


def identity(folder: Path) -> str:
    lock = hashlib.sha256((folder / "requirements.lock.txt").read_bytes()).hexdigest()[:16]
    python = run(folder, str(folder / ".venv/Scripts/python.exe"), "--version").strip()
    return f"{folder.name.lower().replace(' ', '-')} content {content(folder)} lock {lock} {python}"


def identities(folders) -> str:
    """The identities of the simulators in these checkouts, on one line."""
    return "; ".join(identity(Path(folder)) for folder in folders)


def of_this_pc():
    """A digest of what the settings of the simulators are on this PC but the serial ports: a pass on one
    pair of ports counts on every other."""
    runs = yaml.safe_load((ROOT / "project-settings/config.yaml").read_text(encoding="utf-8"))["simulator_runs"]
    runs["ic7300"] = {key: value for key, value in runs["ic7300"].items() if key not in SERIAL_PORTS}
    servers = json.loads((ROOT / "project-settings/mcp/station.json").read_text(encoding="utf-8"))
    filled = machine.filled([runs, servers], machine.main_checkout(ROOT))
    return "settings " + hashlib.sha256(json.dumps(filled, sort_keys=True).encode()).hexdigest()[:16]


if __name__ == "__main__":
    try:
        given = sys.argv[1:]
        print(identities(given) if given else f"{identities(machine.filled(list(FOLDERS), machine.main_checkout(ROOT)))}; {of_this_pc()}")
    except (OSError, KeyError, machine.MachineError, subprocess.CalledProcessError) as error:
        print(f"simulator identity unknown: {error}", file=sys.stderr)
        sys.exit(1)
