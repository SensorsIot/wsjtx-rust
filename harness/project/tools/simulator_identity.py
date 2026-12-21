"""Print the identity of the simulators of the reservation `simulator`, for the reuse of a TestRun
on them (harness 2.4).

    python harness/project/tools/simulator_identity.py [FOLDER...]

Each FOLDER is a simulator's checkout (default D:/Github/FT-8-Simulator and D:/Github/IC-7300
simulator, the two a simulator suite starts). The identity of each names its build (the commit and
a digest of every uncommitted change), its pinned dependencies (a digest of requirements.lock.txt)
and the Python of its environment; the line holds them in the order of the folders. Exit 1, with
the reason on stderr, when any of them cannot be read: an unknown identity prevents reuse.
"""
import hashlib
import subprocess
import sys
from pathlib import Path

FOLDERS = ("D:/Github/FT-8-Simulator", "D:/Github/IC-7300 simulator")


def run(folder, *command):
    return subprocess.run(command, cwd=folder, capture_output=True, text=True, check=True).stdout


def identity(folder: Path) -> str:
    commit = run(folder, "git", "rev-parse", "HEAD").strip()
    changes = hashlib.sha256()
    changes.update(run(folder, "git", "diff", "HEAD", "--binary").encode())
    for name in run(folder, "git", "ls-files", "--others", "--exclude-standard", "-z").split("\0"):
        if name:
            changes.update(name.encode() + b"\0" + (folder / name).read_bytes())
    lock = hashlib.sha256((folder / "requirements.lock.txt").read_bytes()).hexdigest()[:16]
    python = run(folder, str(folder / ".venv/Scripts/python.exe"), "--version").strip()
    name = folder.name.lower().replace(" ", "-")
    return f"{name} {commit} changes {changes.hexdigest()[:16]} lock {lock} {python}"


def identities(folders) -> str:
    """The identities of the simulators in these checkouts, on one line."""
    return "; ".join(identity(Path(folder)) for folder in folders)


if __name__ == "__main__":
    try:
        print(identities(sys.argv[1:] or FOLDERS))
    except (OSError, subprocess.CalledProcessError) as error:
        print(f"simulator identity unknown: {error}", file=sys.stderr)
        sys.exit(1)
