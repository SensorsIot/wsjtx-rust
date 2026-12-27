"""The running program as an agent reaches it: its commit, its values and its ordered end.

Task: ask the installed program over MCP
Used by: module
"""
import json

from . import kept_files, limits
from .outcome import Unreachable, Unreadable
from .places import CERTIFICATE, KEY
from .web import Site

COMMIT_HEADER = "x-wsjt-rust-source-commit"
VERSION = "2025-11-25"       # of the protocol: the newest one without a handshake for each call
LETTERS = "ABCDEF"
NOT_FOUND, REFUSED = 404, 400


class NotGiven(Unreadable):
    """The value was not given yet, or its station is not there."""


def site_of(data):
    """The program's own address on this PC, by the files in the dataDirectory."""
    host, port = kept_files.web_bind(data).rsplit(":", 1)
    host = {"0.0.0.0": "127.0.0.1", "[::]": "[::1]"}.get(host, host)
    certificate = data / CERTIFICATE
    if certificate.is_file() and (data / KEY).is_file():
        return Site(f"https://{host}:{port}", certificate)
    return Site(f"http://{host}:{port}")


class UnknownView(Unreadable):
    """The program has no such view."""


class ProgramLink:
    def __init__(self, site):
        self.site = site

    def source_commit(self):
        """The commit the running program was built from, as its page names it."""
        answer = self.site.ask("GET", "/", timeout=limits.ANSWER)
        return (answer.headers.get(COMMIT_HEADER) or ["unknown"])[0]

    def _call(self, tool, arguments, timeout):
        """(status, result) of a tool."""
        body = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": arguments}}
        headers = {"Content-Type": "application/json", "Accept": "application/json", "MCP-Protocol-Version": VERSION}
        answer = self.site.ask("POST", "/mcp", json.dumps(body).encode("utf-8"), headers, timeout)
        try:
            said = json.loads(answer.body)["result"]["structuredContent"]
            return int(said["status"]), said["result"]
        except (ValueError, KeyError, TypeError) as e:
            raise Unreadable(f"{tool} is not answered over MCP (status {answer.status})") from e

    def read(self, view, station=None):
        """A value of the program; None where it is absent."""
        arguments = {"view": view} if station is None else {"view": view, "station": station}
        status, result = self._call("wsjt_rust_read", arguments, limits.ANSWER)
        if status == NOT_FOUND:
            raise NotGiven(f"{view} is not given")
        if status == REFUSED and isinstance(result, dict) and result.get("field") == "view":
            raise UnknownView(f"{view} is no view of the program")
        if status != 200:
            raise Unreadable(f"{view} cannot be read (status {status})")
        return result

    def stations(self):
        """The letters of the stations that are there; without a radio there is none."""
        found = []
        for letter in LETTERS:
            try:
                self.read("station_letter", letter)
                found.append(letter)
            except NotGiven:
                pass
        return found

    def closing(self):
        """Whether the program has taken a request to close. It never withdraws from it."""
        return self._flag("shack_closing")

    def receives(self):
        """Whether a station receives."""
        for letter in self.stations():
            try:
                if self._flag("receive_ready", letter):
                    return True
            except NotGiven:
                pass
        return False

    def radio_port(self):
        """The serial port of the program's place of the radio, None while its link to the radio is missing."""
        missing, place = self.read("radio_not_ready"), self.read("cat_place")
        if not isinstance(missing, list) or not isinstance(place, (dict, type(None))):
            raise Unreadable("the link to the radio is not told in the form expected")
        return None if "link_missing" in missing or place is None else place.get("serial_port")

    def reasons_to_wait(self, auto_counts=True):
        """Why the program is not to be closed now, in words; empty where nothing speaks against it. An error where a
        value cannot be read. `auto_counts`: whether Auto on is such a reason."""
        found = []
        if self.closing():
            found.append("the program is closing")
        for letter in self.stations():
            auto = (("auto_on", "has Auto on"),) if auto_counts else ()
            for view, words in (*auto, ("on_air", "is on air"), ("tune_on", "is tuning")):
                if self._flag(view, letter):
                    found.append(f"station {letter} {words}")
            for view, words in (("message_to_send", "has a message to send"), ("other_callsign", "has a QSO")):
                if self.read(view, letter) is not None:
                    found.append(f"station {letter} {words}")
            if self._start_waits(letter):
                found.append(f"station {letter} waits to start a QSO")
        return found

    def _start_waits(self, letter):
        """Whether a start waits; in a program without this view none does."""
        try:
            return self.read("waiting_start", letter) is not None
        except UnknownView:
            return False

    def with_auto(self):
        """(the stations that have Auto on, the contest that is selected): what Auto works by."""
        return [letter for letter in self.stations() if self._flag("auto_on", letter)], self._contest()

    def _contest(self):
        try:
            return self.read("selected_contest")
        except NotGiven:
            return None

    def station_receives(self, station):
        return self._flag("receive_ready", station)

    def switch_auto_on(self, station):
        """Switch Auto on at the station. Whether it is on afterwards."""
        self._call("wsjt_rust_station", {"station": station, "request": "set_auto", "body": {"v": 1, "on": True}}, limits.ANSWER)
        return self._flag("auto_on", station)

    def _flag(self, view, station=None):
        value = self.read(view, station)
        if not isinstance(value, bool):
            raise Unreadable(f"{view} is neither true nor false")
        return value

    def close(self):
        """Ask the program to end in order. It may end before it has answered."""
        try:
            self._call("wsjt_rust_shack", {"request": "shack_close_answer", "body": {"v": 1}}, limits.ANSWER)
        except (Unreachable, Unreadable):
            pass
