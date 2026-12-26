"""One install of the next version beside a program that receives from the simulators.

    python project-settings/tests/install_simulator.py FOLDER PORT

The test target `install` of crates/shack runs it, inside ic7300_simulator.py and band_simulator.py, with
a FOLDER whose dataDirectory holds the settings, and the serial PORT of the IC-7300 simulator, which it has
judged and which the programs open alone. The install tool is the real one: its procedure, its start of
a program and its MCP session. The program is the test target `installed_program`, built twice with another
commit. Stand-ins: the Start menu, "Installed apps", the scheduled task, and a process list that holds only
the programs of FOLDER, since an installed wsjt-rust may run on this PC. Each program joins the band's sound
at the address band_simulator.py gives.

Exit: 0 when the program went on receiving during the build, ended in order, and the next version answers
with its commit, receiving only, and neither lost any of the band's sound.
"""
import json
import os
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "project-settings" / "tools"))

import install                                              # noqa: E402
from installer import builder, program_link                 # noqa: E402
from installer.outcome import Unreachable, Unreadable       # noqa: E402
from installer.places import Places                         # noqa: E402
from installer.windows import Windows                       # noqa: E402

OLD, NEW = "a" * 40, "b" * 40
RECEIVES = 180          # seconds until the first period is decoded after a start
PERIODS = 3             # periods the old version decodes while the next one is built
# A build that ends only when the file argv[1] is there, or argv[2] seconds after cargo: cargo alone may need
# less than one period.
LONG_BUILD = """
import pathlib, subprocess, sys, time
ended = subprocess.call(sys.argv[3:])
until = time.monotonic() + float(sys.argv[2])
while not ended and not pathlib.Path(sys.argv[1]).exists() and time.monotonic() < until:
    time.sleep(0.5)
sys.exit(ended)
"""


class TestWindows(Windows):
    """Windows with the programs of the folder alone, and without its entries and tasks."""

    def __init__(self, folder):
        self.folder, self.forced = folder, []

    def processes(self, name):
        return [p for p in super().processes(name) if p.path and self.folder in p.path.parents]

    def end_by_force(self, process):
        self.forced.append(process.pid)
        super().end_by_force(process)

    def write_entries(self, places, version):
        pass

    def remove_entries(self, places):
        pass

    def task(self, name):
        return None


class TestBuilder(builder.Builder):
    """The build of `installed_program` from this checkout, whose commit is the one named."""

    def __init__(self, work, clock, link):
        super().__init__(ROOT, work, clock)
        self.source, self.link, self.decoded, self.enough = ROOT, link, set(), None
        # What is built for the tests already is not built again.
        self.target = Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")

    def _check_out(self, commit):
        pass

    def command(self):
        cargo = ["cargo", "test", "--no-run", "--locked", "-p", "wsjt-rust-shack", "--test", "installed_program",
                 "--message-format=json"]
        if self.enough is None:
            return cargo
        return [sys.executable, "-c", LONG_BUILD, str(self.enough), str(RECEIVES), *cargo]

    def build(self, commit, until):
        if commit == OLD:
            return super().build(commit, until)
        self.enough = self.work / "enough"
        ends, began = threading.Event(), time.time_ns() // 1000000

        def follow():
            while not ends.wait(2):
                self.decoded.update(start for start in decoded(self.link) if start >= began)
                if len(self.decoded) >= PERIODS:
                    self.enough.touch()
        following = threading.Thread(target=follow)
        following.start()
        try:
            built = super().build(commit, until)
        finally:
            ends.set()
            following.join()
            print(f"periods that began and were decoded during the build: {sorted(self.decoded)}", flush=True)
        assert self.enough.exists(), "the old version decodes on during the build"
        return built

    def _built(self, commit):
        lines = (self.work / "build.log").read_text(encoding="utf-8", errors="replace").splitlines()
        said = [json.loads(line) for line in lines if line.startswith("{")]
        program, = (Path(s["executable"]) for s in said
                    if s.get("reason") == "compiler-artifact" and s["target"]["name"] == "installed_program")
        return builder.Built(program, tuple(sorted(program.parent.glob("*.dll"))), f"0.1.0+{commit[:12]}", 2)


def periods(value):
    """The periods named by the ranked lists that hold a message."""
    if isinstance(value, list):
        return {start for item in value for start in periods(item)}
    if not isinstance(value, dict):
        return set()
    if value.get("ranked_messages"):
        return {value["period_decoded"]["period_start_ms"]}
    return {start for item in value.values() for start in periods(item)}


def decoded(link):
    """The periods of which station A shows decoded messages now."""
    try:
        return periods(link().read("ranked_list", "A"))
    except (Unreachable, Unreadable):
        return set()


def wait_for(holds, what, seconds):
    until = time.monotonic() + seconds
    while not holds():
        if time.monotonic() > until:
            raise AssertionError(f"not within {seconds} s: {what}")
        time.sleep(1)


def main(folder, port):
    local = folder / "Local"
    places = Places(program_folder=local / "Programs" / "wsjt-rust", data=local / "wsjt-rust",
                    start_menu=folder / "menu.lnk", former=local / "WstxRust", work=folder / "work", local=local)
    places.program_folder.parent.mkdir(parents=True)
    (places.program_folder.parent / "test-program.txt").write_text(
        f"{places.data}\n{folder / 'shack.lock'}\n{os.environ['WSJT_RUST_TEST_BAND_SOUND']}\n{port}\n", encoding="utf-8")
    sound_lost = places.program_folder.parent / "sound-lost.txt"

    def link():
        return program_link.ProgramLink(program_link.site_of(places.data))
    windows, clock = TestWindows(folder), install.Clock()
    building = TestBuilder(places.work, clock, link)

    def do(commit):
        code = install.run("install", commit, places, windows, building, clock, lambda line: print(line, flush=True))
        assert code == 0, f"the install of {commit[:7]} ends with {code}"
        assert link().source_commit() == commit
        assert link().stations() == ["A"] and link().reasons_to_wait() == [], "it receives only"
        assert link().read("auto_on", "A") is False
        wait_for(lambda: decoded(link), "a period decoded", RECEIVES)
    try:
        do(OLD)
        old, = windows.processes("wsjt-rust.exe")
        do(NEW)
        new, = windows.processes("wsjt-rust.exe")
        assert old != new and windows.forced == [], "the old version ended in order"
        assert places.version(places.previous)["commit"] == OLD
        assert install.run("startup", NEW, places, windows, building, clock, print) == 0
        print(f"the old version decoded {len(building.decoded)} periods during the build", flush=True)
    finally:
        if windows.processes("wsjt-rust.exe"):
            link().close()
            until = time.monotonic() + 60
            while windows.processes("wsjt-rust.exe") and time.monotonic() < until:
                time.sleep(0.5)
        left = windows.processes("wsjt-rust.exe")
        for process in left:
            windows.end_by_force(process)
        # Said also where the test failed before: the loss may be the reason.
        lost = sound_lost.read_text(encoding="utf-8") if sound_lost.exists() else None
        print(f"the band's sound lost: {lost}", flush=True)
    assert lost is None, f"the sound between the band and a program is lost: {lost}"
    assert not left, "the program of the test ends in order"
    return 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve(), sys.argv[2]))
