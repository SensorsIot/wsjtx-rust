#!/usr/bin/env python3
"""Run one command with the FT-8 Band Simulator: a band in the OperatingMode of each test, its sound
joined to the program under test without a sound device, or its PSK Reporter simulator.

Task: prepare the FT-8 Band Simulator around a simulator suite's tests and stop it after
Used by: gate, tester, TestWriter

    python project-settings/tools/band_simulator.py [--config FILE] band -- COMMAND...
    python project-settings/tools/band_simulator.py [--config FILE] pskr -- COMMAND...

`simulator_runs: band` of the project's settings (FILE, default project-settings/config.yaml)
names the MCP settings file (`mcp`) and its server (`server`), whose Python runs this tool too,
whose program stands in the simulator's folder and whose `env` the band gets; and the arguments of
the band's `prepare` (`prepare`) but the mode.

band: COMMAND's test programs run through this tool as their cargo runner
(CARGO_TARGET_<host>_RUNNER). For each program it lists the tests the program would run; a test
whose name holds `ft4` runs with the band in FT4, every other in FT8. For each mode that has a test,
the band is prepared, with each station below LOWEST_HZ moved up to it where the simulator takes
that, and started, the program runs those tests by their exact names, and the band is stopped. The
program gets the address of the band's sound (band_sound.py) in SOUND. While it runs, each event of
the band is written to stderr as a line `band_simulator: event JSON`. A program with no test to run,
and a listing (`--list`), run without a band.
pskr: the PSK Reporter simulator runs, through the MCP server, while COMMAND does, at the port of
`pskreporter` in `simulator_answers:` of the settings, whose probe (simulator_ready.py) it has to
answer before COMMAND starts. Each line of COMMAND's output passes through as it comes, and each
line `TESTER:` is done and answered by a line `band_simulator:`:
    TESTER: pskr_start    ends a repeated spot, and starts the simulator if it does not run
    TESTER: pskr_spot     publishes SPOT at once and again, until the next line `TESTER:`
    TESTER: pskr_stop     ends a repeated spot and stops the simulator
A step the simulator refuses is said on the error stream, and COMMAND goes on.

COMMAND gets no variable of WITHHELD (ic7300_simulator.py). At the end, also after an error or
Ctrl-C, the band or the PSK Reporter simulator is stopped. Exit: COMMAND's exit code; 1 when the
tests passed and the band's end of the sound saw a loss; 77 (INCONCLUSIVE, gate.py) when a band or
the PSK Reporter simulator could not be prepared, or the band's sound ended by an error of the
simulator, whatever the tests under it gave, and no other test program failed; 2 for a setting it
cannot read.
"""
import argparse
import asyncio
import contextlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
import band_sound   # noqa: E402
from ic7300_simulator import environment, machine, wait_for   # noqa: E402
from processes import end_tree   # noqa: E402    (found where ic7300_simulator finds machine)

INCONCLUSIVE = 77      # the suite's exit code that gate.py reads as INCONCLUSIVE
ROOT = Path(__file__).resolve().parents[2]
CONFIG = ROOT / "project-settings" / "config.yaml"
TOOL = Path(__file__).resolve()
MODES = (("ft4", "FT4"),)     # a word of a test's name, and the band's mode for it
OTHER_MODE = "FT8"
LOWEST_HZ = 300        # noise moves a signal at 200 Hz, where the FT4 search begins, out of the search
EVENT_SECONDS = 2      # how often the band's events are read while the tests run
REPORT = "BAND_SIMULATOR_REPORT"   # the file the runners write a failed program and an unprepared band to
SOUND = "WSJT_RUST_TEST_BAND_SOUND"   # the address of the band's sound, for the test program
PSKR = "pskreporter"       # the PSK Reporter simulator's name in simulator_answers:
# The spot crates/bandpicture/tests/pskr_simulator.rs asks for.
SPOT = {"sender_call": "HB9BLA", "sender_grid": "JN37VL", "receiver_call": "K1ABC", "receiver_grid": "FN42",
        "frequency_hz": 14075500, "snr_db": -12, "mode": "FT8", "band": "20m"}
SPOT_SECONDS = 4       # between two publications of the spot: with the call's own time below 5 s
PROBE_SECONDS = 15     # how long the simulator may take after its start until it answers the probe
READ_GRACE = 5         # seconds the output is still read after COMMAND has exited


class Fault(Exception):
    """A setting that cannot be read (exit 2)."""


class Unprepared(Exception):
    """A band or a PSK Reporter simulator that could not be prepared, or a band that failed while the
    tests ran (exit 77)."""


def settings(config):
    """`simulator_runs: band` of the settings file, checked, with its MCP server's entry as `server`."""
    data = yaml.safe_load(Path(config).read_text(encoding="utf-8"))
    runs = data.get("simulator_runs") if isinstance(data, dict) else None
    try:
        return checked(machine.filled(runs, machine.main_checkout(ROOT)))
    except machine.MachineError as e:
        raise Fault(str(e)) from e


def checked(runs):
    entry = runs.get("band") if isinstance(runs, dict) else None
    if not isinstance(entry, dict):
        raise Fault("simulator_runs: band is not described")
    for key in ("mcp", "server"):
        if not isinstance(entry.get(key), str) or not entry[key]:
            raise Fault(f"simulator_runs: band: {key} is not a text")
    if not isinstance(entry.get("prepare") or {}, dict):
        raise Fault("simulator_runs: band: prepare is not a map")
    mcp = machine.filled(json.loads((ROOT / entry["mcp"]).read_text(encoding="utf-8")), machine.main_checkout(ROOT))
    server = (mcp.get("mcpServers") or {}).get(entry["server"])
    if not isinstance(server, dict) or not isinstance(server.get("command"), str) or not server.get("args"):
        raise Fault(f"{entry['mcp']}: no server {entry['server']} with a command and its program")
    return {**entry, "prepare": entry.get("prepare") or {}, "server": server}


def mode_of(name):
    """The band's mode for the test of this name."""
    return next((mode for word, mode in MODES if word in name.lower()), OTHER_MODE)


def resolved(command):
    """COMMAND with its program found on PATH: Windows would first look beside this Python."""
    return [shutil.which(command[0]) or command[0], *command[1:]]


def runner_variable():
    """The name of cargo's runner variable for the host: CARGO_TARGET_<HOST>_RUNNER."""
    try:
        said = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError) as e:
        raise Unprepared(f"rustc -vV: {e}") from e
    host = next((line.split(":", 1)[1].strip() for line in said.splitlines() if line.startswith("host:")), "")
    if not host:
        raise Unprepared("rustc -vV names no host")
    return "CARGO_TARGET_" + host.upper().replace("-", "_").replace(".", "_") + "_RUNNER"


def simulator(server):
    """The module band_runtime of the simulator, loaded in this process with its environment."""
    os.environ.update(server.get("env") or {})
    sys.path.insert(0, str(Path(server["args"][0]).parent))
    import band_runtime
    return band_runtime


def prepared(band, values):
    """Prepares the band, each station at LOWEST_HZ or above where the simulator takes its own
    stations back with another frequency; else as it makes them."""
    stations = band.prepare(**values)["band"]["stations"]
    if all(s["frequency_hz"] >= LOWEST_HZ for s in stations):
        return
    raised = [{**s, "frequency_hz": max(s["frequency_hz"], LOWEST_HZ)} for s in stations]
    try:
        got = band.prepare(**values, stations=raised)["band"]["stations"]
        if [s["call"] for s in got] == [s["call"] for s in stations] and all(s["frequency_hz"] >= LOWEST_HZ for s in got):
            return
        why = f"it gave {[(s['call'], s['frequency_hz']) for s in got]}"
    except Exception as e:      # the simulator's own refusal, of whatever kind
        why = repr(e)
    print(f"band_simulator: the stations stay below {LOWEST_HZ} Hz: {why}", file=sys.stderr, flush=True)
    band.prepare(**values)


@contextlib.contextmanager
def playing(s, mode):
    """The band in `mode` with its joined sound, stopped at the end."""
    runtime = simulator(s["server"])
    sound = band_sound.Joined()
    with contextlib.ExitStack() as ends:
        ends.callback(sound.close)
        folder = tempfile.TemporaryDirectory(prefix="band-simulator-", ignore_cleanup_errors=True)
        ends.enter_context(folder)
        band = runtime.BandRuntime(Path(folder.name), audio=sound)
        ends.callback(band.close)
        prepared(band, {**s["prepare"], "mode": mode})
        keys = runtime.devices(sound)
        band.start(keys["inputs"][0]["device_key"], keys["outputs"][0]["device_key"])
        ends.callback(lambda: print(f"band_simulator: the band in {mode} stopped", flush=True))
        ends.callback(band.stop)
        print(f"band_simulator: the band plays in {mode}", flush=True)
        yield band, sound


def events(band, cursor):
    """Write the band's events from `cursor` to stderr; the cursor after them."""
    while True:
        got = band.events(cursor, 256)
        for event in got.get("records") or []:
            print(f"band_simulator: event {json.dumps(event)}", file=sys.stderr, flush=True)
        if not got.get("records"):
            return cursor
        cursor = got["next"]


def with_band(s, mode, argv):
    """argv's exit code, run while the band plays in `mode`; 1 where it is 0 and the sound was
    lost. Unprepared when the band could not start or its sound ended by an error of its own."""
    env = dict(os.environ)      # without what the simulator's own environment adds
    with contextlib.ExitStack() as ends:
        try:
            band, sound = ends.enter_context(playing(s, mode))
        except Exception as e:
            raise Unprepared(f"the band in {mode}: {e!r}") from e
        child = subprocess.Popen(argv, env={**env, SOUND: sound.address})
        ends.callback(ended, child)
        cursor, rc = 0, None
        while rc is None:
            with contextlib.suppress(subprocess.TimeoutExpired):
                rc = child.wait(EVENT_SECONDS)
            if cursor is not None:
                try:
                    cursor = events(band, cursor)
                except Exception as e:      # the run goes on without them
                    print(f"band_simulator: the band's events cannot be read: {e}", file=sys.stderr, flush=True)
                    cursor = None
    # Both are read once the sound has ended.
    if sound.fault:
        raise Unprepared(f"the sound of the band in {mode} ended: {sound.fault}")
    if sound.lost:
        print(f"band_simulator: FAIL: the sound of the band in {mode} is lost: {sound.lost}", file=sys.stderr, flush=True)
        return rc or 1
    return rc


def ended(child):
    """Ends the test program where an error or Ctrl-C left it running."""
    if child.poll() is None:
        child.kill()
        child.wait()


def report(line):
    """Write a line to the run's report, where the tool that set the runner reads it."""
    if os.environ.get(REPORT):
        with open(os.environ[REPORT], "a", encoding="utf-8") as out:
            out.write(line + "\n")


def ran(rc, argv):
    """rc of the test program argv[0], reported when it failed."""
    if rc:
        report(f"failed: {argv[0]} exit {rc}")
    return rc


def runner(s, argv):
    """cargo's runner: the exit code of the test program argv[0] with its arguments argv[1:]."""
    if "--list" in argv[1:]:
        return ran(subprocess.call(argv), argv)
    listing = subprocess.run([*argv, "--list"], capture_output=True, text=True, encoding="utf-8", errors="replace")
    names = [line[:-len(": test")] for line in listing.stdout.splitlines() if line.endswith(": test")]
    if listing.returncode or not names:
        return ran(subprocess.call(argv), argv)
    modes = {}
    for name in names:
        modes.setdefault(mode_of(name), []).append(name)
    rc = 0
    for mode, chosen in modes.items():
        # By their exact names: a name filter and --skip are substrings without --exact.
        skipped = [x for name in names if name not in chosen for x in ("--skip", name)]
        exact = [*argv, *([] if "--exact" in argv else ["--exact"]), *chosen, *skipped]
        rc = ran(with_band(s, mode, exact), argv) or rc
    return rc


@contextlib.asynccontextmanager
async def session(server):
    """A call(tool, **values) of the band simulator's MCP server, started for the session."""
    from mcp import ClientSession, StdioServerParameters
    from mcp.client.stdio import stdio_client
    params = StdioServerParameters(command=server["command"], args=server.get("args") or [],
                                   env={**os.environ, "FASTMCP_LOG_LEVEL": "WARNING", **(server.get("env") or {})})
    async with stdio_client(params) as (read, write), ClientSession(read, write) as client:
        await client.initialize()

        async def call(name, **values):
            result = await client.call_tool(name, values)
            if result.isError:
                raise RuntimeError(f"{name}: {result.content}")
            return result.structuredContent

        yield call


class PSKReporter:
    """The PSK Reporter simulator, worked by the lines `TESTER:` over the MCP session's `call`."""

    def __init__(self, call, port):
        self.call, self.port = call, port
        self.runs, self.spots, self.enough = False, None, None

    async def start(self):
        await self.call("pskr_start", port=self.port)
        self.runs = True

    async def stop(self):
        await self.call("pskr_stop")
        self.runs = False

    async def publish(self, enough):
        """The spot at once and every SPOT_SECONDS, until `enough` is set."""
        while not enough.is_set():
            try:
                await self.call("pskr_spot", **SPOT)
            except Exception as e:      # the test finds that the step was not done
                refused("pskr_spot", e)
            with contextlib.suppress(asyncio.TimeoutError):
                await asyncio.wait_for(enough.wait(), SPOT_SECONDS)

    async def end_spots(self):
        """No spot is published after it; one under way is waited for, never cancelled."""
        if self.spots:
            self.enough.set()
            await asyncio.wait({self.spots})
            self.spots = None

    async def step(self, line):
        """Do what one line holding `TESTER:` says."""
        await self.end_spots()
        text = line.split("TESTER:", 1)[1].strip()
        try:
            if text == "pskr_start":
                if not self.runs:
                    await self.start()
            elif text == "pskr_spot":
                self.enough = asyncio.Event()
                self.spots = asyncio.ensure_future(self.publish(self.enough))
            elif text == "pskr_stop":
                await self.stop()
            else:
                print(f"band_simulator: NOT KNOWN: {text}", flush=True)
                return
        except Exception as e:          # the test finds that the step was not done
            refused(text, e)
            return
        print(f"band_simulator: {text}: done", flush=True)

    async def end(self):
        await self.end_spots()
        if self.runs:
            try:
                await self.stop()
            except Exception as e:      # COMMAND's exit code stays
                refused("pskr_stop", e)


def refused(step, why):
    print(f"band_simulator: the PSK Reporter simulator refused {step}: {why}", file=sys.stderr, flush=True)


async def answered(probe, silence):
    """Return once the simulator answers `probe`; it may still be starting for PROBE_SECONDS."""
    until = time.monotonic() + PROBE_SECONDS
    while why := await asyncio.to_thread(silence, *probe):
        if time.monotonic() >= until:
            raise RuntimeError(why)
        await asyncio.sleep(0.5)


def pass_through(stream, shown, tell):
    """Write each line of `stream` to `shown` as it comes, and `tell` each line `TESTER:`. A line goes
    out whole: the gate reads a test's result from its line, in which no other output may stand."""
    out = getattr(shown, "buffer", None)
    with stream:
        for raw in stream:
            out.write(raw) if out else shown.write(raw.decode("utf-8", "replace"))
            shown.flush()
            if b"TESTER:" in raw:
                tell(raw.decode("utf-8", "replace"))


async def followed(simulator, command, env):
    """COMMAND's exit code; its lines `TESTER:` are done in their order while it runs."""
    loop, lines = asyncio.get_running_loop(), asyncio.Queue()

    def tell(line):
        loop.call_soon_threadsafe(lines.put_nowait, line)

    async def work():
        while (line := await lines.get()) is not None:
            await simulator.step(line)

    child = subprocess.Popen(resolved(command), env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    working = asyncio.ensure_future(work())
    try:
        readers = [threading.Thread(target=pass_through, args=(stream, shown, tell), daemon=True)
                   for stream, shown in ((child.stdout, sys.stdout), (child.stderr, sys.stderr))]
        for reader in readers:
            reader.start()
        while (rc := child.poll()) is None:
            await asyncio.sleep(0.1)
        for reader in readers:
            await asyncio.to_thread(reader.join, READ_GRACE)
        tell(None)
        await working
        return rc
    finally:
        if child.poll() is None:
            end_tree(child)
            child.wait()
        working.cancel()
        await asyncio.wait({working})


async def with_pskr(s, probe, silence, command, env, opened=session):
    """COMMAND's exit code, run while the PSK Reporter simulator does its lines `TESTER:`; Unprepared
    when the simulator could not start or did not answer."""
    prepared, why = False, None
    try:
        async with opened(s["server"]) as call:
            simulator = PSKReporter(call, probe[1])
            try:
                try:
                    await simulator.start()
                    await answered(probe, silence)
                except Exception as e:      # kept: the session would wrap it as it ends
                    why = e
                else:
                    prepared = True
                    print("band_simulator: the PSK Reporter simulator answers", flush=True)
                    return await followed(simulator, command, env)
            finally:
                await simulator.end()
    except Exception as e:
        if prepared:
            raise
        why = why or e
    raise Unprepared(f"the PSK Reporter simulator: {why}") from why


def pskr(s, config, command, env, opened=session):
    """COMMAND's exit code, run with the PSK Reporter simulator the settings file `config` names."""
    import simulator_ready    # here alone: no suite of another way reads it
    try:
        probe = simulator_ready.probes(config, [PSKR])[PSKR]
    except simulator_ready.Fault as e:
        raise Fault(str(e)) from e
    return asyncio.run(with_pskr(s, probe, simulator_ready.silence, command, env, opened))


def with_runner(config, command, env):
    """COMMAND's exit code, its test programs run by this tool as cargo's runner; 77 when one of
    them could not prepare its band and none failed."""
    runner_line = [sys.executable, str(TOOL), "--config", str(Path(config).resolve()), "runner"]
    if any(any(c.isspace() for c in part) for part in runner_line):
        raise Fault(f"cargo's runner cannot hold a path with a space: {runner_line}")
    with tempfile.TemporaryDirectory(prefix="band-simulator-") as folder:
        said = Path(folder) / "report.txt"
        rc = subprocess.call(resolved(command), env={**env, runner_variable(): " ".join(runner_line),
                                                     REPORT: str(said)})
        lines = said.read_text(encoding="utf-8").splitlines() if said.exists() else []
        unprepared = [line.split(": ", 1)[1] for line in lines if line.startswith("unprepared: ")]
        if unprepared and not any(line.startswith("failed: ") for line in lines):
            raise Unprepared("; ".join(unprepared))
        return rc


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("way", choices=("band", "pskr", "runner"), help="runner: cargo's, set by band")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no COMMAND")
    try:
        s = settings(args.config)
    except Exception as e:      # an unreadable file, YAML, JSON or entry: a fault of the suite
        print(f"band_simulator: {e}", file=sys.stderr)
        return 2
    python = Path(s["server"]["command"])
    if not python.is_file():
        print(f"band_simulator: INCONCLUSIVE: no band simulator's Python {python}", file=sys.stderr, flush=True)
        return INCONCLUSIVE
    if Path(sys.executable).resolve() != python.resolve():
        return wait_for(subprocess.Popen([str(python), str(TOOL), *argv]))
    try:
        if args.way == "runner":
            return runner(s, command)
        env = environment(os.environ)
        if args.way == "pskr":
            return pskr(s, args.config, command, env)
        return with_runner(args.config, command, env)
    except Fault as e:
        print(f"band_simulator: {e}", file=sys.stderr)
        return 2
    except Unprepared as e:
        if args.way == "runner":
            report(f"unprepared: {e}")
        print(f"band_simulator: INCONCLUSIVE: {e}", file=sys.stderr, flush=True)
        return INCONCLUSIVE


if __name__ == "__main__":
    sys.exit(main())
