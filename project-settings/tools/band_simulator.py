#!/usr/bin/env python3
"""Run one command with the FT-8 Band Simulator: a band in the OperatingMode of each test, or a
steady tone on a cable.

Task: prepare the FT-8 Band Simulator around a simulator suite's tests and stop it after
Used by: gate, tester, TestWriter

    python project-settings/tools/band_simulator.py [--config FILE] band -- COMMAND...
    python project-settings/tools/band_simulator.py [--config FILE] tone -- COMMAND...

`simulator_runs: band` of the project's settings (FILE, default project-settings/config.yaml)
names the MCP settings file (`mcp`) and its server (`server`) that start the band simulator,
whose Python runs this tool too; the WASAPI devices by name: the one the band hears (`hears`),
the one it plays to (`plays`) and the one the tone plays to (`tone`); the arguments of
`band_prepare` (`prepare`) but the mode; and the `environment` COMMAND gets: the AudioEndpoint ids
of the band's cables.

band: COMMAND's test programs run through this tool as their cargo runner
(CARGO_TARGET_<host>_RUNNER). For each program it lists the tests the program would run; a test
whose name holds `ft4` runs with the band in FT4, every other in FT8. For each mode that has a test,
the band is prepared, with each station below LOWEST_HZ moved up to it, and started, the program
runs those tests by their exact names, and the band is stopped. While they run, each event of the band (band_events) is written to stderr as a line
`band_simulator: event JSON`. A program with no test to run, and a listing (`--list`), run without
a band. COMMAND
gets no variable of WITHHELD (ic7300_simulator.py), and the setting may not give one.
tone: a tone of 1000 Hz at -24 dBFS plays on the `tone` device while COMMAND runs.

At the end, also after an error or Ctrl-C, the band is stopped and its server ended, or the
tone stops. Exit: COMMAND's exit code; 77 (INCONCLUSIVE, gate.py) when a band or the tone could
not be prepared and no test program failed; 2 for a setting it cannot read.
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
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ic7300_simulator import WITHHELD, environment, machine, wait_for   # noqa: E402

INCONCLUSIVE = 77      # the suite's exit code that gate.py reads as INCONCLUSIVE
ROOT = Path(__file__).resolve().parents[2]
CONFIG = ROOT / "project-settings" / "config.yaml"
TOOL = Path(__file__).resolve()
HOST_API = "Windows WASAPI"
MODES = (("ft4", "FT4"),)     # a word of a test's name, and the band's mode for it
OTHER_MODE = "FT8"
TONE_HZ, TONE_DBFS, RATE = 1000, -24, 48000
LOWEST_HZ = 300        # noise moves a signal at 200 Hz, where the FT4 search begins, out of the search
EVENT_SECONDS = 2      # how often the band's events are read while the tests run
REPORT = "BAND_SIMULATOR_REPORT"   # the file the runners write a failed program and an unprepared band to


class Fault(Exception):
    """A setting that cannot be read (exit 2)."""


class Unprepared(Exception):
    """A band or a tone that could not be prepared (exit 77)."""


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
    for key in ("mcp", "server", "hears", "plays", "tone"):
        if not isinstance(entry.get(key), str) or not entry[key]:
            raise Fault(f"simulator_runs: band: {key} is not a text")
    if not isinstance(entry.get("prepare") or {}, dict):
        raise Fault("simulator_runs: band: prepare is not a map")
    given = entry.get("environment") or {}
    if not isinstance(given, dict) or not all(isinstance(v, str) for v in given.values()):
        raise Fault("simulator_runs: band: environment is not a map of texts")
    refused = [k for k in given if str(k).upper().startswith(WITHHELD)]
    if refused:
        raise Fault(f"simulator_runs: band: environment may not give {', '.join(refused)}")
    mcp = machine.filled(json.loads((ROOT / entry["mcp"]).read_text(encoding="utf-8")), machine.main_checkout(ROOT))
    server = (mcp.get("mcpServers") or {}).get(entry["server"])
    if not isinstance(server, dict) or not isinstance(server.get("command"), str):
        raise Fault(f"{entry['mcp']}: no server {entry['server']} with a command")
    return {**entry, "prepare": entry.get("prepare") or {}, "environment": given, "server": server}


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


@contextlib.asynccontextmanager
async def band(call, s, mode):
    """The band in `mode`, playing and hearing on the devices of the setting, stopped at the end."""
    devices = await call("band_devices")
    keys = {}
    for direction, name in (("inputs", s["hears"]), ("outputs", s["plays"])):
        found = [d["device_key"] for d in devices.get(direction, [])
                 if d.get("host_api") == HOST_API and d.get("name") == name]
        if len(found) != 1:
            raise RuntimeError(f"{len(found)} {HOST_API} {direction} named {name}")
        keys[direction] = found[0]
    prepared = await call("band_prepare", **{**s["prepare"], "mode": mode})
    for station in prepared["band"]["stations"]:
        if station["frequency_hz"] < LOWEST_HZ:
            await call("station_configure", call=station["call"], fields={"frequency_hz": LOWEST_HZ})
    await call("band_start", input_device_key=keys["inputs"], output_device_key=keys["outputs"])
    print(f"band_simulator: the band plays in {mode}", flush=True)
    try:
        yield
    finally:
        await call("band_stop")
        print(f"band_simulator: the band in {mode} stopped", flush=True)


async def events(call, cursor):
    """Write the band's events from `cursor` to stderr; the cursor after them."""
    while True:
        got = await call("band_events", cursor=cursor, limit=256)
        for event in got.get("records") or []:
            print(f"band_simulator: event {json.dumps(event)}", file=sys.stderr, flush=True)
        if not got.get("records"):
            return cursor
        cursor = got["next"]


async def with_band(s, mode, argv, opened=session):
    """argv's exit code, run while the band plays in `mode`; Unprepared when it could not start."""
    ran = False
    try:
        async with opened(s["server"]) as call, band(call, s, mode):
            ran = True
            run = asyncio.ensure_future(asyncio.to_thread(subprocess.call, argv))
            cursor, reading = 0, True
            while reading:
                reading = not run.done()
                await asyncio.wait({run}, timeout=EVENT_SECONDS)
                try:
                    cursor = await events(call, cursor)
                except Exception as e:      # the run goes on without them
                    print(f"band_simulator: the band's events cannot be read: {e}", file=sys.stderr, flush=True)
                    reading = False
            return await run
    except Exception as e:
        if ran:
            raise
        raise Unprepared(f"the band in {mode}: {e}") from e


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


def runner(s, argv, opened=session):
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
        rc = ran(asyncio.run(with_band(s, mode, exact, opened)), argv) or rc
    return rc


def tone(device, command, env):
    """COMMAND's exit code, run while the tone plays on the WASAPI output `device`."""
    try:
        import numpy as np
        import sounddevice as sd
    except (ImportError, OSError) as e:
        raise Unprepared(f"the tone cannot be played: {e}") from e
    wasapi = {i for i, h in enumerate(sd.query_hostapis()) if h["name"] == HOST_API}
    found = [i for i, d in enumerate(sd.query_devices())
             if d["hostapi"] in wasapi and d["max_output_channels"] >= 2 and d["name"] == device]
    if len(found) != 1:
        raise Unprepared(f"{len(found)} {HOST_API} outputs named {device}")
    at = [0]

    def fill(out, frames, _time, _status):
        n = np.arange(at[0], at[0] + frames)
        at[0] += frames
        out[:] = (10 ** (TONE_DBFS / 20) * np.sin(2 * np.pi * TONE_HZ * n / RATE)).astype("float32")[:, None]

    try:
        stream = sd.OutputStream(samplerate=RATE, device=found[0], channels=2, dtype="float32", callback=fill)
        stream.start()
    except sd.PortAudioError as e:
        raise Unprepared(f"the tone on {device}: {e}") from e
    print(f"band_simulator: the tone plays on {device}", flush=True)
    try:
        return subprocess.call(resolved(command), env=env)
    finally:
        stream.close()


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
    parser.add_argument("way", choices=("band", "tone", "runner"), help="runner: cargo's, set by band")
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
    env = environment(os.environ, s["environment"])
    try:
        if args.way == "runner":
            return runner(s, command)
        if args.way == "tone":
            return tone(s["tone"], command, env)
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
