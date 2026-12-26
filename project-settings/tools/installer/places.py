"""Where the installed program, the operator's files and the tool's own files stand.

Task: name every place an install reads or writes
Used by: module
"""
import json
import os
from dataclasses import dataclass
from pathlib import Path

PROGRAM = "wsjt-rust.exe"
VERSION = "version.json"
START_SCRIPT = "start.ps1"
UNINSTALL_SCRIPT = "uninstall.ps1"
SCRIPTS = (START_SCRIPT, UNINSTALL_SCRIPT)
# The TLS files in the dataDirectory, as start.ps1 names them to the program.
CERTIFICATE = "server.pem"
KEY = "server.key.pem"


def version_file(folder):
    """What version.json in the folder says, None where it stands in none or cannot be read."""
    try:
        said = json.loads((folder / VERSION).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return said if isinstance(said, dict) and {"commit", "version", "files"} <= set(said) else None


@dataclass(frozen=True)
class Places:
    program_folder: Path    # the installed program
    data: Path              # the dataDirectory
    start_menu: Path        # the Start menu entry
    former: Path            # the former station's folder
    work: Path              # the tool's checkout and build
    local: Path             # %LOCALAPPDATA%, which a report writes by that name

    @classmethod
    def of_user(cls, environment=os.environ):
        """The places of the user who runs the tool."""
        local = Path(environment["LOCALAPPDATA"])
        menu = Path(environment["APPDATA"]) / "Microsoft" / "Windows" / "Start Menu" / "Programs"
        return cls(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust",
                   start_menu=menu / "wsjt-rust.lnk", former=local / "WstxRust",
                   work=Path(environment["USERPROFILE"]) / ".cache" / "wsjtx-rust" / "install", local=local)

    @property
    def program(self):
        return self.program_folder / PROGRAM

    @property
    def previous(self):
        """The folder of the previous version."""
        return self.program_folder / "previous"

    @property
    def own(self):
        """The tool's folder in the dataDirectory. The program names no file or folder so."""
        return self.data / "Install"

    @property
    def record(self):
        return self.own / "record.json"

    @property
    def copies(self):
        """The operator's files as they were before the last install."""
        return self.own / "before"

    @property
    def report(self):
        """What the last install said."""
        return self.own / "report.txt"

    @property
    def take_over(self):
        """What came over from the former station. Only the install that takes it over writes this."""
        return self.own / "take-over.txt"

    def set_aside(self, stamp):
        return self.own / "set-aside" / stamp

    def version(self, folder=None):
        """{commit, version, files} of the installed version, None where none is installed."""
        folder = folder or self.program_folder
        said = version_file(folder)
        return said if said and (folder / PROGRAM).is_file() else None

    def shown(self, path):
        """The path for a report, without the user's name."""
        try:
            return "%LOCALAPPDATA%\\" + str(Path(path).relative_to(self.local))
        except ValueError:
            return str(path)
