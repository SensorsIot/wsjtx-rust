#!/usr/bin/env python3
"""Run one command with the PSK Reporter simulator, the PSK Reporter mock of the FT-8 Band
Simulator, and do the steps the command's tests ask for in their lines `TESTER:`.

Task: work the PSK Reporter simulator around a simulator suite's tests
Used by: gate, tester, TestWriter

    python project-settings/tools/pskr_simulator.py [--config FILE] -- COMMAND...

`simulator_runs: band` of the project's settings (FILE, default project-settings/config.yaml)
names the MCP server that holds the simulator (band_simulator.py), and
`simulator_answers: pskreporter` its address and what counts as its answer (simulator_ready.py). A run on
another place of the simulator (HARNESS_PLACE, reserve.py) has the port as many higher, so that several
runs go side by side; COMMAND gets the address in TESTS_ADDRESS.
The server is this tool's own process. COMMAND starts once the simulator answers.

Every line of COMMAND's output and error stream passes through. A line that holds one of these
asks for a step:

    TESTER: pskr_start   a test begins: nothing is published, and a stopped simulator starts again
    TESTER: pskr_spot    publish SPOT now and every SPOT_SECONDS, until the next line `TESTER:`
    TESTER: spot seen    the test goes on: publish no more
    TESTER: pskr_stop    stop the simulator, which ends the session of every client

A test that needs the simulator after `pskr_start` connects until it answers. A call the simulator
refuses is written to stderr with its reason; the test that misses the step judges the run, and its
line `INCONCLUSIVE:` is repeated at the end. A `pskr_stop` without an answer ends the server, and
the next `pskr_start` has a new one.

At the end, also after an error or Ctrl-C, a COMMAND that still runs is ended with all it started,
then the server; the port is closed. When this tool is killed, the server ends as its standard input closes.
Exit: COMMAND's exit code; 77 (INCONCLUSIVE, gate.py) when the simulator cannot be started, or
started again (COMMAND is ended then), does not answer, or its port is held by another process,
which is left alone, and when the port is still open after a COMMAND that did not fail; 2 for a
setting it cannot read; 127 when COMMAND cannot be started; 130 after Ctrl-C.
"""
import argparse
import json
import os
import queue
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from band_simulator import CONFIG, INCONCLUSIVE, Unprepared, settings   # noqa: E402
from ic7300_simulator import resolved   # noqa: E402 (it makes the harness's own tools importable)
from processes import NO_WINDOW, end_tree   # noqa: E402
from simulator_ready import probes, silence   # noqa: E402

NAME = "pskreporter"     # of simulator_answers:
TESTS_ADDRESS = "WSJT_RUST_TEST_PSKREPORTER_ADDRESS"   # where the tests reach the simulator, for COMMAND
SPOT = {"sender_call": "HB9BLA", "sender_grid": "JN37VL", "receiver_call": "K1ABC", "receiver_grid": "FN42",
        "frequency_hz": 14075500, "snr_db": -12, "mode": "FT8", "band": "20m"}
SPOT_SECONDS = 2         # between two spots
LOAD_SECONDS = 60        # for the server to load and answer its first request
CALL_SECONDS = 10        # for the answer to a call
PORT_SECONDS = 10        # for the simulator to answer after its start, and for the port to close
END_SECONDS = 10         # for the server to end once its standard input is closed
READ_SECONDS = 5         # for the rest of the output after COMMAND has ended
TICK = 0.1               # how long a wait holds up Ctrl-C


class Refused(Exception):
    """A call the server refused."""


class Unanswered(Refused):
    """A call without an answer: the server hangs or has ended."""


def say(text, error=False):
    print(f"pskr_simulator: {text}", file=sys.stderr if error else sys.stdout, flush=True)


def is_open(host, port):
    """Whether something accepts connections at host:port, an address of this PC."""
    try:
        # Windows answers for a listener at once, and tries a closed port for seconds.
        with socket.create_connection((host, port), timeout=0.2):
            return True
    except OSError:
        return False


def within(seconds, done):
    """Whether `done()` came true within the seconds."""
    until = time.monotonic() + seconds
    while not done():
        if time.monotonic() >= until:
            return False
        time.sleep(TICK)
    return True


class Server:
    """An MCP server on its standard input and output, one JSON-RPC message a line. It holds the
    only write end of the server's input: the server sees its end when this process is gone."""

    def __init__(self, entry):
        # A console of its own: Ctrl-C reaches this tool, which then ends the server.
        self.child = subprocess.Popen(
            [entry["command"], *(entry.get("args") or [])], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            env={**os.environ, "FASTMCP_LOG_LEVEL": "WARNING", **(entry.get("env") or {})}, **NO_WINDOW)
        self.said, self.asked = queue.Queue(), 0
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.child.stdout:
            try:
                message = json.loads(line)
            except ValueError:
                continue         # no message of the protocol
            if isinstance(message, dict):
                self.said.put(message)
        self.said.put(None)

    def _send(self, message):
        try:
            self.child.stdin.write(json.dumps({"jsonrpc": "2.0", **message}).encode() + b"\n")
            self.child.stdin.flush()
        except (OSError, ValueError) as e:
            raise Unanswered(f"the simulator's server has ended: {e}") from e

    def request(self, method, params, seconds):
        self.asked += 1
        self._send({"id": self.asked, "method": method, "params": params})
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            try:
                message = self.said.get(timeout=TICK)
            except queue.Empty:
                continue
            if message is None:
                self.said.put(None)       # for the next request too
                raise Unanswered("the simulator's server has ended")
            if message.get("id") != self.asked or "method" in message:
                continue         # a notification, or the answer to a request given up
            if "error" in message:
                raise Refused(str(message["error"]))
            return message.get("result") or {}
        raise Unanswered(f"no answer to {method} within {seconds} s")

    def initialize(self):
        self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                    "clientInfo": {"name": "pskr_simulator", "version": "1"}}, LOAD_SECONDS)
        self._send({"method": "notifications/initialized"})

    def call(self, tool, **values):
        try:
            result = self.request("tools/call", {"name": tool, "arguments": values}, CALL_SECONDS)
        except Refused as e:
            raise type(e)(f"{tool}: {e}") from e
        if result.get("isError"):
            texts = [str(c.get("text")) for c in result.get("content") or [] if isinstance(c, dict)]
            raise Refused(f"{tool}: {' '.join(texts) or 'refused without a reason'}")

    def end(self):
        try:
            self.child.stdin.close()
        except OSError:
            pass
        try:
            self.child.wait(END_SECONDS)
        except subprocess.TimeoutExpired:
            end_tree(self.child)
            self.child.wait()


class Simulator:
    """The PSK Reporter simulator of the MCP server `entry`, reached as `probe` says."""

    def __init__(self, entry, probe):
        self.entry, self.probe = entry, probe
        self.host, self.port = probe[:2]
        self.server = None
        self.ours = False           # it was started, so an open port is its own
        self.running = False
        self.publish_at = None      # when the next spot is due; None: none is asked for
        self.told = None            # what was said last of the asked spot
        self.missed = None          # why a test was INCONCLUSIVE, in its own words

    def start(self):
        """It runs and answers, or Unprepared."""
        if not self.running:
            if is_open(self.host, self.port):
                raise Unprepared(f"port {self.port} is still open after the stop" if self.ours else
                                 f"another process holds port {self.port}")
            try:
                if self.server is None:
                    self.server = Server(self.entry)
                    self.server.initialize()
                self.server.call("pskr_start", port=self.port)
            except (OSError, Refused) as e:
                raise Unprepared(f"the PSK Reporter simulator cannot be started: {e}") from e
            self.ours = self.running = True
        why = []

        def answers():
            why[:] = [silence(*self.probe)]
            return why[0] is None

        if not within(PORT_SECONDS, answers):
            raise Unprepared(f"the PSK Reporter simulator does not answer: {why[0]}")

    def step(self, asked):
        """Do the step a line `TESTER:` asks for."""
        self.publish_at = None
        if asked == "pskr_start":
            self.start()
            say("the simulator runs")
        elif asked == "pskr_spot":
            self.publish_at, self.told = time.monotonic(), None
        elif asked == "pskr_stop":
            self.stop()
        elif asked != "spot seen":
            say(f"NOT KNOWN: {asked}", error=True)

    def stop(self):
        try:
            if self.server is not None:
                self.server.call("pskr_stop")
        except Unanswered as e:
            # Its broker can wait for ever for a connection to end. The next start has a new server.
            say(f"{e}; its server is ended", error=True)
            self.server.end()
            self.server = None
        except Refused as e:
            say(f"refused: {e}", error=True)
            return
        self.running = False
        if within(PORT_SECONDS, lambda: not is_open(self.host, self.port)):
            say("the simulator stopped")
        else:
            say(f"port {self.port} is still open {PORT_SECONDS} s after pskr_stop", error=True)

    def publish(self):
        """Publish the asked spot when it is due; what comes of it is said when it changes."""
        if self.publish_at is None or time.monotonic() < self.publish_at:
            return
        try:
            if self.server is None:
                raise Refused("pskr_spot: the simulator is stopped")
            self.server.call("pskr_spot", **SPOT)
            told = "the spot is published"
        except Refused as e:
            told = f"refused: {e}"
        if told != self.told:
            say(told, error=told.startswith("refused"))
            self.told = told
        self.publish_at = time.monotonic() + SPOT_SECONDS

    def end(self):
        """End the server; why the port is not closed then, else None."""
        if self.server is not None:
            self.server.end()
        if self.ours and not within(PORT_SECONDS, lambda: not is_open(self.host, self.port)):
            return f"port {self.port} is still open after the simulator's end"
        return None


def follow(simulator, command):
    """COMMAND's exit code, run while the simulator does the steps its lines ask for."""
    steps, lock = queue.Queue(), threading.Lock()

    def read(stream, shown):
        for raw in stream:
            with lock:
                shown.buffer.write(raw)
                shown.flush()
            # Under libtest's `test NAME ... ` a line of the error stream need not begin its own.
            if b"TESTER:" in raw:
                steps.put(raw.split(b"TESTER:", 1)[1].decode("utf-8", "replace").strip())
            elif b"INCONCLUSIVE:" in raw:
                simulator.missed = raw.split(b"INCONCLUSIVE:", 1)[1].decode("utf-8", "replace").strip()

    child = subprocess.Popen(resolved(command), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        readers = [threading.Thread(target=read, args=pair, daemon=True)
                   for pair in ((child.stdout, sys.stdout), (child.stderr, sys.stderr))]
        for reader in readers:
            reader.start()
        while child.poll() is None:
            try:
                simulator.step(steps.get(timeout=TICK))
            except queue.Empty:
                pass
            simulator.publish()
        for reader in readers:
            reader.join(READ_SECONDS)
        return child.returncode
    finally:
        end_tree(child)
        child.wait()


def run(simulator, command):
    """This tool's exit code for COMMAND run with the simulator, which is ended after it."""
    left = None
    try:
        simulator.start()
        say("the simulator runs")
        rc = follow(simulator, command)
    except Unprepared as e:
        say(f"INCONCLUSIVE: {e}", error=True)
        rc = INCONCLUSIVE
    except OSError as e:
        say(f"cannot start {command[0]}: {e}", error=True)
        rc = 127
    except KeyboardInterrupt:
        rc = 130
    finally:
        left = simulator.end()
    if left:
        say(f"INCONCLUSIVE: {left}" if rc == 0 else left, error=True)
        return rc or INCONCLUSIVE
    if simulator.ours:
        say("the simulator ended")
    if rc == INCONCLUSIVE and simulator.missed:      # the server's log buried it, and gate.py shows the last line
        say(f"INCONCLUSIVE: {simulator.missed}", error=True)
    return rc


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- COMMAND...")
    args = parser.parse_args(argv)
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no COMMAND")
    try:
        host, port, *answer = probes(args.config, [NAME])[NAME]
        port += int(os.environ.get("HARNESS_PLACE", "1")) - 1
        simulator = Simulator(settings(args.config)["server"], (host, port, *answer))
        os.environ[TESTS_ADDRESS] = f"{simulator.host}:{simulator.port}"
    except Exception as e:      # an unreadable file, YAML, JSON or entry: a fault of the suite
        say(e, error=True)
        return 2
    return run(simulator, command)


if __name__ == "__main__":
    sys.exit(main())
