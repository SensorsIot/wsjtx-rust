#!/usr/bin/env python3
"""Run one command while an IC-7300 simulator of its own serves it over the network, and do what
the command's tests ask of the tester in their lines `TESTER:`.

Task: start the IC-7300 simulator around a simulator suite's tests and follow their TESTER lines
Used by: gate, tester, TestWriter

    python project-settings/tools/ic7300_simulator.py [--config FILE] [--pair] -- COMMAND...

`simulator_runs: ic7300` of the project's settings (FILE, default project-settings/config.yaml)
names the simulator's checkout (`folder`) and its Python (`python`). The simulator serves a free
port of 127.0.0.1, whose address COMMAND gets in TESTS_PORT, so that several runs go side by side.
With --pair it serves one end of a com0com pair (`port`) at `baud`, and COMMAND gets the other end
(`tests_port`): for the tests of the serial line itself. Neither end may be one of `not_ports`, the port of the
real IC-7300, nor both the same. COMMAND never gets a variable of WITHHELD, which would point a
test at the real IC-7300.

The simulator runs in this tool's own process under its Python, with its own classes; nothing of
its checkout changes, and its records go to a temporary folder removed at the end. There it also
answers the CI-V commands Hamlib uses that it lacks: 25 and 26 (the frequency and mode of either
VFO), 07 00, 07 01 and 07 B0 (choose and exchange the VFO), 16 46 (VOX), 1A 03 (filter width) and
14 0C (keying speed). Every line of COMMAND's output and error stream passes through; a line
holding `TESTER:` is done (the dial turned, the transport made silent or answering again, a key
command taken but not followed, the ALC raised, for 60 s
or until it is lowered) and answered by a line `ic7300_simulator:`.

At the end, also after an error or Ctrl-C, COMMAND and all it started are ended and the
simulator is stopped; at Ctrl-C the simulator's process gets 30 s for that before it is killed.
Exit: COMMAND's exit code; 77 (INCONCLUSIVE, gate.py) when the simulator could not be started,
COMMAND then not run; 2 for a setting it cannot read.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

INCONCLUSIVE = 77     # the suite's exit code that gate.py reads as INCONCLUSIVE
CONFIG = Path(__file__).resolve().parents[1] / "config.yaml"
ROOT = Path(__file__).resolve().parents[2]
GATE_TOOLS = Path(os.environ["HARNESS_PATH"]) / "core" / "tools"   # set by the harness, whose settings this reads
sys.path.append(str(GATE_TOOLS))
import machine   # noqa: E402

# They point a test at the real IC-7300.
WITHHELD = ("WSJT_RUST_TEST_RADIO_", "WSJT_RUST_TEST_IC7300_")
TESTS_PORT = "WSJT_RUST_TEST_SIMULATOR_PORT"   # the port the tests open, for COMMAND
GRACE_SECONDS = 30    # how long a child is given to set back what it started after Ctrl-C
OPEN_SECONDS = 10     # how long the first opening of the port is tried
NETWORK = "network"   # in place of a serial port: a free port of 127.0.0.1
ALC_SECONDS = 60      # how long a raised ALC stays that no line lowers


class Fault(Exception):
    """A setting that cannot be read (exit 2)."""


def settings(config):
    """`simulator_runs: ic7300` of the settings file, checked."""
    import yaml
    data = yaml.safe_load(Path(config).read_text(encoding="utf-8"))
    runs = data.get("simulator_runs") if isinstance(data, dict) else None
    try:
        runs = machine.filled(runs, machine.main_checkout(ROOT))
    except machine.MachineError as e:
        raise Fault(str(e)) from e
    entry = runs.get("ic7300") if isinstance(runs, dict) else None
    if not isinstance(entry, dict):
        raise Fault("simulator_runs: ic7300 is not described")
    for key in ("folder", "python", "port", "tests_port"):
        if not isinstance(entry.get(key), str) or not entry[key]:
            raise Fault(f"simulator_runs: ic7300: {key} is not a text")
    others = entry.get("not_ports")
    if not isinstance(others, list) or not others:
        raise Fault("simulator_runs: ic7300: not_ports does not name the real radio's port")
    for key in ("port", "tests_port"):
        if entry[key].upper() in (str(p).upper() for p in others):
            raise Fault(f"simulator_runs: ic7300: {key} {entry[key]} is one of not_ports: the real radio's")
    if entry["port"].upper() == entry["tests_port"].upper():
        raise Fault(f"simulator_runs: ic7300: port and tests_port are both {entry['port']}, not the two ends of a pair")
    if not isinstance(entry.get("baud"), int):
        raise Fault("simulator_runs: ic7300: baud is not a number")
    return entry


def environment(base):
    """The environment of COMMAND: `base` without the variables of the real radio."""
    return {k: v for k, v in base.items() if not k.upper().startswith(WITHHELD)}


def resolved(command):
    """COMMAND with its program found on PATH: Windows would first look beside this Python."""
    return [shutil.which(command[0]) or command[0], *command[1:]]


class Tester:
    """What the tester does for a line `TESTER:`, on the simulator `sim`."""

    def __init__(self, sim):
        self.sim, self.key_taken, self.lowers = sim, threading.Event(), None
        plain = sim.radio.configure

        def configure(**fields):    # a key taken while key_taken is set is not followed
            if self.key_taken.is_set() and fields == {"ptt": True}:
                return sim.radio.state()
            return plain(**fields)

        sim.radio.configure = configure

    def step(self, line):
        """The answer to one line holding `TESTER:`, after it is done."""
        text = line.split("TESTER:", 1)[1].lower()
        dial = re.search(r"dial .*? to (\d+\.\d+) mhz", text)
        if "takes the key command" in text:
            self.key_taken.set()
        elif "transmits again at a key" in text:
            self.key_taken.clear()
        elif dial:
            self.sim.configure({"frequency_hz": round(float(dial.group(1)) * 1_000_000)})
        elif "answers nothing more" in text:
            self.sim.fault("civ_timeout")
        elif "answers again" in text:
            self.sim.clear_fault("civ_timeout")
        elif "raise the alc" in text:
            self.stay()
            self.sim.configure({"alc_raw": 40})
            self.lowers = threading.Timer(ALC_SECONDS, lambda: self.sim.configure({"alc_raw": None}))
            self.lowers.daemon = True
            self.lowers.start()
        elif "lower the alc" in text:
            self.stay()
            self.sim.configure({"alc_raw": None})
        elif "transport_start" in text:
            # A test before may have left it silent; a key it takes stays so until its test says.
            self.sim.clear_fault("civ_timeout")
            return "runs already, answering"
        else:
            return "NOT KNOWN"
        return "done"

    def stay(self):
        """The ALC raised before is not lowered by its time any more."""
        if self.lowers:
            self.lowers.cancel()


def add_civ(radio, bcd, unbcd):
    """The CI-V commands Hamlib uses that the simulator lacks, taken as the real IC-7300 takes them."""
    plain, kept = radio._command, {}

    def command(p):
        s = radio._fields
        if len(p) >= 2 and p[0] == 0x25 and p[1] in (0, 1):      # the frequency of either VFO
            if len(p) == 2:
                return p + bcd(s["frequency_hz"] if p[1] == 0 else kept.get("hz", s["frequency_hz"]), 5, True)
            if len(p) == 7:
                hz = unbcd(p[2:], True)
                if p[1] == 0:
                    radio.configure(frequency_hz=hz)
                else:
                    kept["hz"] = hz
                return b"\xfb"
        if len(p) >= 2 and p[0] == 0x26 and p[1] in (0, 1):      # the mode of either VFO
            own = bytes((s["mode"], int(s["data_mode"]), s["filter"]))
            if len(p) == 2:
                return p + (own if p[1] == 0 else kept.get("mode", own))
            if len(p) == 5:
                if p[1] == 0:
                    radio.configure(mode=p[2], data_mode=bool(p[3]), filter=p[4])
                else:
                    kept["mode"] = bytes(p[2:5])
                return b"\xfb"
        if len(p) == 2 and p[0] == 0x07 and p[1] in (0x00, 0x01, 0xB0):   # choose or exchange the VFO
            if p[1] == 0xB0:
                hz = s["frequency_hz"]
                radio.configure(frequency_hz=kept.get("hz", hz))
                kept["hz"] = hz
            return b"\xfb"
        for head, size, start in ((b"\x16\x46", 1, b"\x00"), (b"\x1a\x03", 1, b"\x34"),
                                  (b"\x14\x0c", 2, b"\x01\x28")):   # VOX, filter width, keying speed
            if p[:2] == head:
                if len(p) == 2:
                    return p + kept.get(head, start)
                if len(p) == 2 + size:
                    kept[head] = bytes(p[2:])
                    return b"\xfb"
        return plain(p)

    radio._command = command


def open_port(sim, port, baud, ended, seconds):
    """Open the simulator's port, tried for `seconds`; afterwards, until `ended`, open it again
    whenever its transport has ended. Gives what the simulator serves; raises the last error when the first opening fails."""
    def begin(port):
        if port != NETWORK and ":" not in port:
            sim.start_serial(port, baud)
            return port
        return sim.start_tcp(int(port.rpartition(":")[2]) if ":" in port else 0, echo=True)["transport"]["endpoint"]

    until = time.monotonic() + seconds
    while True:
        try:
            port = begin(port)
            break
        except Exception:            # the port may be held a moment longer by a run before
            if time.monotonic() >= until:
                raise
            time.sleep(0.5)

    def keep():
        while not ended.wait(0.05):
            if not (sim.thread and sim.thread.is_alive()):
                try:
                    begin(port)
                except Exception as e:        # said, and tried again
                    print(f"ic7300_simulator: {port}: {e}", flush=True)
                    ended.wait(1)

    threading.Thread(target=keep, daemon=True).start()
    return port


def serve(sim, port, baud, command, seconds=OPEN_SECONDS):
    """COMMAND's exit code, run while `sim` serves `port`; 77 when the port cannot be served."""
    ended, tester, lock = threading.Event(), Tester(sim), threading.Lock()
    try:
        served = open_port(sim, port, baud, ended, seconds)
    except Exception as e:
        ended.set()
        print(f"ic7300_simulator: INCONCLUSIVE: the IC-7300 simulator does not serve {port}: {e}",
              file=sys.stderr, flush=True)
        return INCONCLUSIVE
    if port == NETWORK:
        os.environ[TESTS_PORT] = served
    # COMMAND inherits this environment: the line names the port its tests open.
    print(f"ic7300_simulator: serves {served}; the tests open {os.environ.get(TESTS_PORT)}", flush=True)

    def follow(stream, shown):
        out = getattr(shown, "buffer", None)
        for raw in stream:
            with lock:
                out.write(raw) if out else shown.write(raw.decode("utf-8", "replace"))
                shown.flush()
                if b"TESTER:" in raw:
                    answer = tester.step(raw.decode("utf-8", "replace"))
                    print(f"ic7300_simulator: {answer}", flush=True)
        stream.close()

    child = None
    try:
        child = subprocess.Popen(resolved(command), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        readers = [threading.Thread(target=follow, args=(child.stdout, sys.stdout), daemon=True),
                   threading.Thread(target=follow, args=(child.stderr, sys.stderr), daemon=True)]
        for reader in readers:
            reader.start()
        while (rc := child.poll()) is None:     # a sleep, unlike a wait, lets Ctrl-C through
            time.sleep(0.1)
        for reader in readers:
            reader.join(5)
        return rc
    finally:
        ended.set()
        if child is not None and child.poll() is None:
            sys.path.insert(0, str(GATE_TOOLS))
            from processes import end_tree
            end_tree(child)
            child.wait()
        sim.stop()
        state = sim.radio.state()
        print(f"ic7300_simulator: stopped; the radio at the end: ptt {state['ptt']}, "
              f"dial {state['frequency_hz']} Hz", flush=True)


def serve_main(argv):
    """In the simulator's Python: --serve FOLDER PORT BAUD -- COMMAND..."""
    folder, port, baud, command = argv[0], argv[1], int(argv[2]), argv[4:]
    sys.path.insert(0, folder)
    try:
        import ic7300
        from simulator import Simulator
    except ImportError as e:
        print(f"ic7300_simulator: INCONCLUSIVE: the IC-7300 simulator cannot be loaded: {e}",
              file=sys.stderr, flush=True)
        return INCONCLUSIVE
    with tempfile.TemporaryDirectory(prefix="ic7300-simulator-", ignore_cleanup_errors=True) as records:
        try:
            sim = Simulator(records)
            add_civ(sim.radio, ic7300._bcd, ic7300._unbcd)
        except Exception as e:      # a simulator of another make than this tool knows
            print(f"ic7300_simulator: INCONCLUSIVE: the IC-7300 simulator cannot be prepared: {e}",
                  file=sys.stderr, flush=True)
            return INCONCLUSIVE
        return serve(sim, port, baud, command)


def wait_for(child, grace=GRACE_SECONDS):
    """The exit code of `child`. At Ctrl-C it is given `grace` seconds to end on its own, as it
    sets back what it started; past them it is killed and the interrupt goes on."""
    try:
        while (rc := child.poll()) is None:     # a sleep, unlike a wait, lets Ctrl-C through
            time.sleep(0.1)
        return rc
    except KeyboardInterrupt as interrupt:
        try:
            return child.wait(grace)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()
            raise interrupt from None


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv[:1] == ["--serve"]:
        return serve_main(argv[1:])
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("--pair", action="store_true", help="serve one end of the com0com pair, not the network")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no COMMAND")
    try:
        s = settings(args.config)
    except Exception as e:      # an unreadable file, YAML or entry: a fault of the suite
        print(f"ic7300_simulator: {e}", file=sys.stderr)
        return 2
    if not Path(s["python"]).is_file() or not (Path(s["folder"]) / "simulator.py").is_file():
        print(f"ic7300_simulator: INCONCLUSIVE: no IC-7300 simulator at {s['folder']} with {s['python']}",
              file=sys.stderr, flush=True)
        return INCONCLUSIVE
    child = subprocess.Popen([s["python"], str(Path(__file__).resolve()), "--serve", s["folder"], s["port"] if args.pair else NETWORK,
                              str(s["baud"]), "--", *command],
                             env={**environment(os.environ), TESTS_PORT: s["tests_port"] if args.pair else ""})
    return wait_for(child)


if __name__ == "__main__":
    sys.exit(main())
