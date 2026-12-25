#!/usr/bin/env python3
"""Run one command whose tests use the real IC-7300, and say when the radio gave them nothing to judge.

Task: give a suite's tests the port of the real IC-7300, and tell a missing radio from a failure
Used by: gate, tester

    python project-settings/tools/ic7300_radio.py [--config FILE] -- COMMAND...

`radio_runs: ic7300` of the project's settings (FILE, default project-settings/config.yaml) names
the reservation (`device`), the serial port (`port`) and its CI-V rate (`baud`). COMMAND gets the
last two in PORT and BAUD. It runs only where the gate was given the radio
(`gate.py --device IC-7300`, HARNESS_DEVICE) and the PC has the port; the port is not opened here,
since that can key a radio.

Exit: COMMAND's exit code; 77 (INCONCLUSIVE, gate.py) where COMMAND did not run, or where each test
that failed says `inconclusive:` first, as with the radio off or no free spot on the band; 2 for a
setting it cannot read.
"""
import argparse
import os
import subprocess
import sys
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ic7300_simulator import CONFIG, GRACE_SECONDS, INCONCLUSIVE, ROOT, Fault, machine, resolved   # noqa: E402
import reachability   # noqa: E402 (of the harness, whose folder ic7300_simulator has put on the path)

PORT, BAUD = "WSJT_RUST_TEST_RADIO_PORT", "WSJT_RUST_TEST_RADIO_BAUD"


def settings(config):
    """`radio_runs: ic7300` of the settings file, checked."""
    data = yaml.safe_load(Path(config).read_text(encoding="utf-8"))
    runs = data.get("radio_runs") if isinstance(data, dict) else None
    try:
        runs = machine.filled(runs, machine.main_checkout(ROOT))
    except machine.MachineError as e:
        raise Fault(str(e)) from e
    entry = runs.get("ic7300") if isinstance(runs, dict) else None
    if not isinstance(entry, dict):
        raise Fault("radio_runs: ic7300 is not described")
    for key in ("device", "port"):
        if not isinstance(entry.get(key), str) or not entry[key]:
            raise Fault(f"radio_runs: ic7300: {key} is not a text")
    if not isinstance(entry.get("baud"), int):
        raise Fault("radio_runs: ic7300: baud is not a number")
    return entry


def ports():
    """The serial ports of this PC, as Windows lists them."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DEVICEMAP\SERIALCOMM") as key:
            return {winreg.EnumValue(key, i)[1].upper() for i in range(winreg.QueryInfoKey(key)[1])}
    except FileNotFoundError:       # no serial port at all
        return set()


def missing(entry, there):
    """Why the radio is not COMMAND's to use, or None."""
    if os.environ.get("HARNESS_DEVICE") != entry["device"]:
        return f"the run was not given the {entry['device']} (gate.py --device {entry['device']})"
    if entry["port"].upper() not in there:
        return f"no {entry['device']} at {entry['port']}: this PC has {', '.join(sorted(there)) or 'no serial port'}"
    return None


def judged(command, env):
    """COMMAND's exit code, its output passed through; 77 where its tests could judge nothing."""
    child = subprocess.Popen(resolved(command), env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    said = []
    try:
        for line in child.stdout:
            said.append(line)
            sys.stdout.buffer.write(line)
            sys.stdout.flush()
        rc = child.wait()
    finally:
        if child.poll() is None:    # an abort: the tests set the radio back
            try:
                child.wait(GRACE_SECONDS)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
        child.stdout.close()
    output = b"".join(said)
    nothing = reachability.judged_nothing(reachability.outcomes(output), rc, output)
    return INCONCLUSIVE if nothing else rc


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no COMMAND")
    try:
        entry = settings(args.config)
    except (Fault, OSError, yaml.YAMLError) as e:
        print(f"ic7300_radio: {e}", file=sys.stderr)
        return 2
    if why := missing(entry, ports()):
        print(f"ic7300_radio: INCONCLUSIVE: {why}", file=sys.stderr, flush=True)
        return INCONCLUSIVE
    return judged(command, {**os.environ, PORT: entry["port"], BAUD: str(entry["baud"])})


if __name__ == "__main__":
    sys.exit(main())
