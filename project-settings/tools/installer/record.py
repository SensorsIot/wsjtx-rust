"""What the tool keeps of an install, so that the next run can settle one that was cut off.

Task: record an install before its first change and after its last step
Used by: module

`install` is the unfinished install, None where none is: its `reached` is the last step that ended,
its `way_back` the last step of the way back that ended. `taken_over` tells of the finished
take-over from the former station, and `unusable_before` which saved parts the program could not use
before the last install.
"""
import json
import os
from pathlib import Path

from .outcome import Failed

FORM = 1
# The steps of an install, in their order.
BEGUN = "begun"             # a program may have been closed
COPIED = "copied"           # the operator's files and the version before are copied
REPLACING = "replacing"     # the program's files change
STARTED = "started"         # the new version was started, or is about to be
# The steps of the way back, in their order. BEGUN is its first one too.
RESTORED = "restored"       # the operator's files and the program's are as they were


def write_whole(path, data):
    """Write the bytes to `path` in one step: a reader finds the old content or the new."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    waiting = path.with_name(path.name + ".wsjt-rust-install")
    with waiting.open("wb") as out:
        out.write(data)
        out.flush()
        os.fsync(out.fileno())
    os.replace(waiting, path)


class Record:
    def __init__(self, path):
        self.path = Path(path)
        self.install, self.taken_over, self.unusable_before = None, None, []
        try:
            said = json.loads(self.path.read_text(encoding="utf-8"))
        except FileNotFoundError:
            return
        except (OSError, ValueError) as e:
            raise Failed(f"the record of the installs cannot be read: {e}") from e
        if not isinstance(said, dict) or said.get("form") != FORM:
            raise Failed("the record of the installs is of a form this tool does not know")
        self.install, self.taken_over = said.get("install"), said.get("taken_over")
        self.unusable_before = said.get("unusable_before") or []

    def save(self):
        said = {"form": FORM, "install": self.install, "taken_over": self.taken_over,
                "unusable_before": self.unusable_before}
        write_whole(self.path, json.dumps(said, indent=1).encode("utf-8"))

    def begin(self, commit, stamp, previous, unusable_before, takes_over, station):
        """Record an install as unfinished, before its first change. `previous`: the version it replaces, None at a
        first install. `station`: whether it ends the former station, whose task is on."""
        self.install = {"commit": commit, "stamp": stamp, "previous": previous, "unusable_before": unusable_before,
                        "takes_over": takes_over, "station": station, "reached": BEGUN, "way_back": None,
                        "folders": [], "own": [], "answered": False, "lost_qsos": 0}
        self.save()

    def note(self, **values):
        """Keep something more of the unfinished install."""
        self.install.update(values)
        self.save()

    def close(self):
        """No install, take-over or way back is unfinished; the version before it stays."""
        self.install = None
        self.save()

    def finish(self, at, former_log_left=False):
        """The new version stays, and with it what it took over from the former station."""
        if self.install["takes_over"]:
            self.taken_over = {"commit": self.install["commit"], "at": at, "former_log_left": former_log_left}
        self.unusable_before = self.install["unusable_before"]
        self.close()
