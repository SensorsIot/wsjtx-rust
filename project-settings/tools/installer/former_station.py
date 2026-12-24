"""The station that ran on this PC before the program: its state, its scheduled task and its ordered end.

Task: ask and end the former station
Used by: module

Its reads need a login with its token and with the user's key; no grant is enrolled for it, as that would change
the station. Neither the token nor an answer is ever written anywhere.
"""
import base64
import json

from . import limits
from .outcome import Unreadable
from .web import Site

TASK = "WSTX Rust Station HB9BLA"
KEY = "WSTX-Agent-HB9BLA"
PROGRAM = "wstx-rust.exe"
SWITCH_OFF = f'Disable-ScheduledTask -TaskName "{TASK}"'
IDLE_CONTACTS = ("idle", "completed", "cancelled")


def _text(value):
    """The bytes in base64url without padding."""
    return base64.urlsafe_b64encode(value).rstrip(b"=").decode("ascii")


def _bytes(text):
    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


def text_of(path):
    """The text of a former file. Windows PowerShell puts a byte order mark before what it writes."""
    return path.read_text(encoding="utf-8-sig")


def signed_bytes(url, challenge):
    """What the station has signed as the proof of the key."""
    scope = challenge["scope"]
    fields = [url, scope["profile_id"], scope["radio_id"], str(scope["safety_revision"]), challenge["grant_id"]]
    parts = [field.encode("utf-8") for field in fields] + [_bytes(challenge["nonce"])]
    return b"WSTX-AUTH-PROOF\x01" + b"".join(len(part).to_bytes(4, "big") + part for part in parts)


class FormerStation:
    def __init__(self, folder, windows, clock):
        """`folder`: %LOCALAPPDATA%\\WstxRust."""
        self.folder, self.base, self.windows, self.clock = folder, folder / "station", windows, clock

    def is_there(self):
        return (self.base / "active.json").is_file()

    @property
    def profile(self):
        return self.base / "profiles" / "ic7300"

    @property
    def secrets(self):
        return self.base / "secrets"

    def task(self):
        return self.windows.task(TASK)

    def process(self):
        """Its running program, None where none runs."""
        return next(iter(self.windows.processes(PROGRAM)), None)

    def reasons_to_wait(self):
        """Why the running station is not to be ended now, in words; Unreachable or Unreadable where it cannot be
        read."""
        try:
            read = self._login()
            transmit, contact, run = read("/transmit"), read("/contact")["contact"], read("/automation")["run"]
            found = []
            if not (transmit["transmit"]["arm_state"] == "disarmed" and transmit["transmit"]["tune"] is False
                    and transmit["ptt"] == "released" and transmit["transmitting"] is False):
                found.append("the former station is armed, tunes or transmits")
            if contact is not None and contact["state"] not in IDLE_CONTACTS:
                found.append("the former station has a QSO")
            if run is not None and run["state"] != "stopped":
                found.append("the former station's automation runs")
            return found
        except (OSError, KeyError, TypeError, ValueError, AttributeError) as e:
            raise Unreadable("the state of the former station cannot be read") from e

    def _login(self):
        """A function that reads one path as JSON."""
        running = json.loads(text_of(self.base / "station-running.json"))
        process = self.process()
        if process is None or running["process_id"] != process.pid:
            raise Unreadable("the former station's running program is not the one it recorded")
        url = running["url"].rstrip("/")
        site, cookies = Site(url, self.secrets / "server.pem"), {}

        def ask(method, path, body=None, kind="application/json"):
            headers = {"Origin": url}
            if body is not None:
                headers["Content-Type"] = kind
            if cookies:
                headers["Cookie"] = "; ".join(f"{name}={value}" for name, value in cookies.items())
            answer = site.ask(method, path, body, headers, limits.ANSWER)
            for given in answer.headers.get("set-cookie", ()):
                name, _, value = given.partition(";")[0].strip().partition("=")
                cookies[name] = value
            if answer.status not in (200, 204):
                raise Unreadable(f"the former station refuses {path} (status {answer.status})")
            return answer.body

        ask("POST", "/session", text_of(self.secrets / "access-token.txt").strip().encode("utf-8"), "text/plain")
        grant = json.loads(text_of(self.folder / "agent" / "grant.json"))["grant_id"]
        challenge = json.loads(ask("POST", "/authorization/v1/challenge",
                                   json.dumps({"version": 1, "grant_id": grant}).encode("utf-8")))
        signature = self.windows.sign(KEY, signed_bytes(url, challenge))
        proof = {"version": 1, "grant_id": challenge["grant_id"], "nonce": challenge["nonce"],
                 "signature": _text(signature)}
        ask("POST", "/authorization/v1/proof", json.dumps(proof).encode("utf-8"))
        return lambda path: json.loads(ask("GET", path))

    def end(self, until):
        """Whether the station and its task end in order before `until`."""
        process = self.process()
        if process is not None:
            self.windows.ctrl_c(process)
        while self.process() is not None or self._task_runs():
            if self.clock.now() >= until:
                return False
            self.clock.sleep(1)
        return True

    def _task_runs(self):
        task = self.task()
        return task is not None and task.running

    def start_again(self, until):
        """Switch the task on and start the station, where it does not run. Whether it runs before `until`."""
        if not self.windows.switch_task(TASK, True):
            return False
        if self.process() is None:
            self.windows.start_task(TASK)
        while self.process() is None:
            if self.clock.now() >= until:
                return False
            self.clock.sleep(1)
        return True
