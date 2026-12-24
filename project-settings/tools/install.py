"""Install a commit of the product on this PC, or start the installed one and prove it.

Task: put a shipped version on the principal's PC
Used by: `factory: install` of project-settings/config.yaml

    python project-settings/tools/install.py install COMMIT
    python project-settings/tools/install.py startup COMMIT

Exits: 0 the commit is installed and answers, receiving only; 3 not now, and the installed version is
not replaced; 1 failed. The last line gives the reason and what runs now. In
%LOCALAPPDATA%\\wsjt-rust\\Install stand report.txt, with the lines of the last install, and take-over.txt,
with all that came over from the former station; no later install writes that one.
"""
import argparse
import datetime
import msvcrt
import re
import sys
import time
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from installer import outcome                               # noqa: E402
from installer.builder import Builder                       # noqa: E402
from installer.places import Places                         # noqa: E402
from installer.procedure import Installer                   # noqa: E402
from installer.windows import Windows                       # noqa: E402

REPOSITORY = Path(__file__).resolve().parents[2]


class Clock:
    """The time of an install."""

    now = staticmethod(time.monotonic)
    sleep = staticmethod(time.sleep)

    @staticmethod
    def stamp():
        """The present moment, as a name of a folder."""
        return datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")


@contextmanager
def alone(work, busy):
    """Hold the lock of the install tool; raise `busy` where another run holds it."""
    work.mkdir(parents=True, exist_ok=True)
    with (work / "lock").open("a+b") as file:
        try:
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError as e:
            raise busy("another install runs") from e
        try:
            yield
        finally:
            file.seek(0)
            msvcrt.locking(file.fileno(), msvcrt.LK_UNLCK, 1)


def run(act, commit, places, windows, builder, clock, say):
    """The exit of one command."""
    installer = None
    try:
        with alone(places.work, outcome.NotNow if act == "install" else outcome.Failed):
            try:
                installer = Installer(places, windows, builder, clock, say)
                getattr(installer, act)(commit)
                return outcome.DONE
            finally:
                if installer:
                    installer.write_report()
    except (outcome.NotNow, outcome.Failed, OSError) as e:
        now = installer.runs_now() if installer else "what runs was not looked at"
        say(f"{act}: {e}. Now {now}.")
        return outcome.NOT_NOW if isinstance(e, outcome.NotNow) else outcome.FAILED


def without_user(line, places):
    """The line without the user's name: it may stand in a public record. A path is written with one backslash, with
    two in the text of an error, and by git with a slash."""
    for folder, name in ((str(places.local), "%LOCALAPPDATA%"), (str(Path.home()), "%USERPROFILE%")):
        for spelled in (folder.replace("\\", "\\\\"), folder, folder.replace("\\", "/")):
            line = line.replace(spelled, name)
    return line


def main(arguments=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("act", choices=("install", "startup"))
    parser.add_argument("commit", help="the 40 hex digits of the commit")
    asked = parser.parse_args(arguments)
    if not re.fullmatch("[0-9a-f]{40}", asked.commit):
        parser.error("a commit is given by its 40 hex digits")
    sys.stdout.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
    places, clock = Places.of_user(), Clock()
    return run(asked.act, asked.commit, places, Windows(), Builder(REPOSITORY, places.work, clock), clock,
               lambda line: print(without_user(line, places)))


if __name__ == "__main__":
    sys.exit(main())
