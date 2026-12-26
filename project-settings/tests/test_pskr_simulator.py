"""project-settings/tools/pskr_simulator.py, the PSK Reporter simulator around a suite's tests: COMMAND
runs only once the simulator answers, the lines `TESTER:` on both of its streams are done, a stopped
simulator starts again for the next test, also after a stop without an answer, a simulator or a port at
fault gives 77 with the reason, a test that fails stays a FAIL, the reason of an inconclusive test stands
last, and the simulator is gone and its port closed at every end.

A Python script stands in for the simulator's MCP server on a free port of 127.0.0.1, and Python
scripts are the test programs; all of them stand in a temporary folder. Each of these processes holds
a file `alive-*` open, which Windows deletes only once the process is gone. The limits of the tool are
changed by a script that imports it and calls its main. No simulator, station, radio or network.

A loaded PC changes no result: a limit is short only where the test wants it to run out, and only when
it binds no wait that must succeed. Every other wait ends as soon as what it waits for is there.
"""
import collections
import concurrent.futures
import contextlib
import copy
import json
import os
import random
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

import yaml

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "project-settings" / "tools" / "pskr_simulator.py"
CONNECT = bytes.fromhex("101100044d5154540402003c00057265616479")
CONNACK = bytes.fromhex("20020000")
SPOT = {"sender_call": "HB9BLA", "sender_grid": "JN37VL", "receiver_call": "K1ABC", "receiver_grid": "FN42",
        "frequency_hz": 14_075_500, "snr_db": -12, "mode": "FT8", "band": "20m"}
INCONCLUSIVE = 77
REASON = "the stand-in is out of order"
# Seconds, each used up only by a failure. The tool's own limits allow about 125 s for one step (a stop
# without an answer, then the start of a new server) and about 240 s for the longest run here.
WAIT = 180      # for what a step brings about
HANG = 600      # for a run of the tool; also how long a process stays that only the tool ends, so that
                # one left behind is still there when WAIT or GONE is over
GONE = 60       # for a process that was ended to be gone
ONE_SPOT = {"SPOT_SECONDS": 10 * HANG}      # no second spot, however slow the test program is

# The stand-in of the MCP server. STAND_IN in its environment says what it does otherwise than a
# simulator in order:
#   load: mute | exit                 no answer to `initialize`, or it ends at once
#   start: {N: how}                   the Nth pskr_start: refused | mute | closed (the port stays
#                                     closed) | wrong (another answer on the port) | late (opens 1 s after)
#   CALL: refused | mute | dies       for pskr_spot and pskr_stop; pskr_stop also: late, and
#                                     silent (the port closes, no answer comes)
#   linger, chatty: true              it stays after its input is closed; it writes much beside its answers
SERVER = f"WAIT, HANG = {WAIT}, {HANG}\n" + '''import json, os, socket, sys, threading, time
here = os.path.dirname(os.path.abspath(__file__))
does = json.loads(os.environ["STAND_IN"])
alive = open(os.path.join(here, f"alive-server-{os.getpid()}"), "w")
calls = os.path.join(here, "calls.txt")
port = None

class Port:
    def __init__(self, number, answer):
        self.server, self.answer, self.ended = socket.create_server(("127.0.0.1", number)), answer, threading.Event()
        self.server.settimeout(0.05)
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()
    def serve(self):
        while not self.ended.is_set():
            try:
                conn, _ = self.server.accept()
            except OSError:
                continue
            with conn:
                conn.settimeout(WAIT)
                try:
                    if conn.recv(64):
                        conn.sendall(self.answer)
                except OSError:
                    pass
        self.server.close()
    def close(self):
        self.ended.set()
        self.thread.join()

def call(name, values):
    """The text of the answer, None for no answer; a ValueError is a refusal."""
    global port
    with open(calls, "a") as f:
        f.write(json.dumps([name, values]) + "\\n")
    with open(calls) as f:
        starts = sum(json.loads(line)[0] == "pskr_start" for line in f)
    how = does.get("start", {}).get(str(starts)) if name == "pskr_start" else does.get(name)
    if how == "refused":
        raise ValueError("the stand-in is out of order")
    if how == "mute":
        return None
    if how == "dies":
        os._exit(3)
    if name == "pskr_start":
        if port:
            raise ValueError("it runs already")
        def opened():
            global port
            port = Port(values["port"], b"HTTP/1.1 400" if how == "wrong" else bytes.fromhex("20020000"))
        if how == "late":
            threading.Timer(1, opened).start()
        elif how != "closed":
            try:
                opened()
            except OSError as e:
                raise ValueError(f"the port is held: {e}")
    elif name == "pskr_spot":
        if not port:
            raise ValueError("it does not run")
    elif name == "pskr_stop":
        if port:
            ending, port = port, None
            threading.Timer(1, ending.close).start() if how == "late" else ending.close()
        if how == "silent":
            return None
    else:
        raise ValueError(f"no tool {name}")
    return "done"

def send(message):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", **message}) + "\\n")
    sys.stdout.flush()

open(os.path.join(here, "loading"), "w").close()
if does.get("load") == "exit":
    sys.exit(1)
ready = False
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m:
        ready = ready or m["method"] == "notifications/initialized"
        continue
    if does.get("chatty"):
        sys.stderr.write("a line of its log\\n" * 10000)
        sys.stderr.flush()
        send({"method": "notifications/message", "params": {"level": "info", "data": "at work"}})
    if m["method"] == "initialize":
        if does.get("load") != "mute":
            send({"id": m["id"], "result": {"protocolVersion": m["params"]["protocolVersion"],
                  "capabilities": {"tools": {}}, "serverInfo": {"name": "stand-in", "version": "1"}}})
    elif m["method"] == "tools/call" and ready:
        try:
            text, refused = call(m["params"]["name"], m["params"]["arguments"]), False
        except ValueError as e:
            text, refused = str(e), True
        if text is not None:
            send({"id": m["id"], "result": {"content": [{"type": "text", "text": text}], "isError": refused}})
    else:
        send({"id": m["id"], "error": {"code": -32600, "message": "not initialized"}})
if does.get("linger"):
    time.sleep(HANG)
os._exit(0)
'''

# As a venv's python.exe does: a process of its own that waits for the server's.
LAUNCHER = """import os, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
alive = open(os.path.join(here, f"alive-launcher-{os.getpid()}"), "w")
sys.exit(subprocess.call([sys.executable, os.path.join(here, "server.py")]))
"""

# What each test program begins with. One that waits in vain ends with 9.
STEPS = f"WAIT, HANG = {WAIT}, {HANG}\n" + '''import json, os, socket, subprocess, sys, time
here = os.path.dirname(os.path.abspath(__file__))
alive = open(os.path.join(here, f"alive-program-{os.getpid()}"), "w")
PORT = int(open(os.path.join(here, "port.txt")).read())

def say(line, stream=sys.stderr):
    stream.write(line + "\\n")
    stream.flush()

def until(what, done, seconds=WAIT):
    end = time.monotonic() + seconds
    while not done():
        if time.monotonic() > end:
            say(f"the test program waited in vain: {what}")
            sys.exit(9)
        time.sleep(0.02)

def connected():
    try:
        return socket.create_connection(("127.0.0.1", PORT), timeout=0.3)
    except OSError:
        return None

def is_open():
    s = connected()
    if s:
        s.close()
    return bool(s)

def answers(seconds=5):
    """One try. `until` tries again; a test that tries only once gives it WAIT seconds."""
    s = connected()
    if not s:
        return False
    with s:
        s.settimeout(seconds)
        try:
            s.sendall(bytes.fromhex("101100044d5154540402003c00057265616479"))
            return s.recv(4) == bytes.fromhex("20020000")
        except OSError:
            return False

def calls(name):
    try:
        with open(os.path.join(here, "calls.txt")) as f:
            return sum(line.startswith(f'["{name}"') for line in f)
    except FileNotFoundError:
        return 0

def quiet():
    """No spot comes any more: none for a second, five times the lowered SPOT_SECONDS. A spot that
    comes late only begins the second anew."""
    seen = [calls("pskr_spot"), time.monotonic()]
    def still():
        if calls("pskr_spot") != seen[0]:
            seen[:] = [calls("pskr_spot"), time.monotonic()]
        return time.monotonic() - seen[1] > 1
    until("no more spots", still)

def begin():
    say("TESTER: pskr_start")
    until("the simulator answers", answers)

def spots(more=1):
    before = calls("pskr_spot")
    say("TESTER: pskr_spot")
    until("a spot", lambda: calls("pskr_spot") >= before + more)

def stop():
    say("TESTER: pskr_stop")
    until("the port is closed", lambda: not is_open())

def marker(name):
    open(os.path.join(here, name), "w").close()

def waits_for(name, seconds=WAIT):
    until(name, lambda: os.path.exists(os.path.join(here, name)), seconds)

def program(path):
    return subprocess.call([sys.executable, path])

marker("ran")
'''

# The tool's own main with the limits a test sets, and with Ctrl-C once the file INTERRUPT is there.
DRIVER = """import _thread, json, os, sys, threading, time
folder, limits, interrupt = sys.argv[1], json.loads(sys.argv[2]), sys.argv[3]
sys.path.insert(0, folder)
import pskr_simulator as tool
for name, seconds in limits.items():
    assert hasattr(tool, name), name
    setattr(tool, name, seconds)
def abort():
    while not os.path.exists(interrupt):
        time.sleep(0.02)
    _thread.interrupt_main()
if interrupt:
    threading.Thread(target=abort, daemon=True).start()
sys.exit(tool.main(sys.argv[4:]))
"""

Ran = collections.namedtuple("Ran", "returncode out err")


def is_open(port):
    with contextlib.suppress(OSError), socket.create_connection(("127.0.0.1", port), timeout=0.3):
        return True
    return False


def closed_port():
    """A port on 127.0.0.1 that nothing listens on, below those Windows gives to outgoing connections."""
    while True:
        port = random.randrange(20000, 40000)
        # Windows also gives 127.0.0.1 where another program listens on all addresses.
        if is_open(port):
            continue
        with contextlib.suppress(OSError), socket.create_server(("127.0.0.1", port)):
            return port


class Tool(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="pskr-simulator-", ignore_cleanup_errors=True)
        self.addCleanup(self.dir.cleanup)
        self.new_place()

    def new_place(self, port=None):
        """A folder and a port of its own, for a test or for one row of it; `port`: one the test holds."""
        self.here = Path(tempfile.mkdtemp(dir=self.dir.name))
        self.port = port or closed_port()
        for name, text in (("server.py", SERVER), ("launcher.py", LAUNCHER), ("steps.py", STEPS),
                           ("driver.py", DRIVER), ("port.txt", str(self.port))):
            (self.here / name).write_text(text, encoding="utf-8")

    def config(self, does=None, script="server.py", command=sys.executable, change=None):
        mcp = self.here / "station.json"
        mcp.write_text(json.dumps({"mcpServers": {"band": {
            "command": command, "args": [str(self.here / script)], "env": {"STAND_IN": json.dumps(does or {})}}}}),
            encoding="utf-8")
        settings = {
            "simulator_runs": {"band": {"mcp": str(mcp), "server": "band", "hears": "h", "plays": "p", "tone": "t"}},
            "simulator_answers": {"pskreporter": {"tcp": f"127.0.0.1:{self.port}", "send": CONNECT.hex(),
                                                  "expect": "2002"}}}
        if change:
            change(settings)
        config = self.here / "config.yaml"
        config.write_text(yaml.safe_dump(settings), encoding="utf-8")
        return config

    def program(self, body, name="program.py"):
        """A test program of these lines: its command."""
        path = self.here / name
        path.write_text("from steps import *\n" + body, encoding="utf-8")
        return [sys.executable, str(path)]

    def start(self, config, command, limits=None, interrupt=""):
        argv = [str(TOOL)]
        if limits or interrupt:
            argv = [str(self.here / "driver.py"), str(TOOL.parent), json.dumps(limits or {}),
                    interrupt and str(self.here / interrupt)]
        with open(self.here / "out.txt", "wb") as out, open(self.here / "err.txt", "wb") as err:
            child = subprocess.Popen([sys.executable, *argv, "--config", str(config), "--", *command],
                                     stdin=subprocess.DEVNULL, stdout=out, stderr=err)
        self.addCleanup(lambda: (child.poll() is None and child.kill(), child.wait()))
        return child

    def run_tool(self, config, command, **how):
        child = self.start(config, command, **how)
        try:
            rc = child.wait(HANG)
        except subprocess.TimeoutExpired:
            # `loading` and alive-* there say how far it came.
            files = sorted(path.name for path in self.here.iterdir())
            child.kill()
            self.fail(f"the tool hangs: {self.said()}, files: {files}, calls: {self.calls()}")
        return Ran(rc, *self.said())

    def said(self):
        return [(self.here / name).read_text(encoding="utf-8", errors="replace") for name in ("out.txt", "err.txt")]

    def calls(self):
        path = self.here / "calls.txt"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def steps(self):
        """The calls without the pskr_stop with which the tool may end the simulator."""
        names = [name for name, _ in self.calls()]
        return names[:-1] if names[-1:] == ["pskr_stop"] else names

    def own_lines(self, err):
        """What the tool itself says on its error stream, without the lines it passes on."""
        return "\n".join(line for line in err.splitlines() if line.startswith("pskr_simulator: "))

    def ran(self):
        return (self.here / "ran").exists()

    def left(self, who="*", seconds=GONE):
        """The processes that still run. Windows may keep the file of an ended one for a moment."""
        end = time.monotonic() + seconds
        while True:
            for path in self.here.glob(f"alive-{who}"):
                with contextlib.suppress(PermissionError):
                    path.unlink()
            names = [path.name for path in self.here.glob(f"alive-{who}")]
            if not names or time.monotonic() > end:
                return names
            time.sleep(0.05)

    def assert_ended(self):
        self.assertFalse(is_open(self.port), "the port is open after the tool")
        self.assertEqual(self.left(), [], "processes left behind")

    def rows(self, rows, check):
        """Each row as a subtest: `check` gets a copy of this test with a place of its own, and the
        row's values. The rows run side by side, for a run of the tool mostly waits."""
        def one(row):
            test = copy.copy(self)
            test.new_place()
            check(test, *row)

        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            for row, done in [(row, pool.submit(one, row)) for row in rows]:
                with self.subTest(row=row):
                    done.result()


class StandIns(Tool):
    """The stand-ins themselves, without the tool."""

    def test_the_server_answers_refuses_and_ends_as_the_tests_need(self):
        env = {**os.environ, "STAND_IN": json.dumps({"start": {"2": "refused"}})}
        with subprocess.Popen([sys.executable, str(self.here / "server.py")], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, text=True, env=env) as server:
            def ask(method, **params):
                server.stdin.write(json.dumps({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}) + "\n")
                server.stdin.flush()
                return json.loads(server.stdout.readline())

            def refused(name, **arguments):
                return ask("tools/call", name=name, arguments=arguments)["result"]["isError"]

            self.assertIn("error", ask("tools/call", name="pskr_stop", arguments={}))
            self.assertIn("result", ask("initialize", protocolVersion="2025-06-18"))
            server.stdin.write('{"jsonrpc": "2.0", "method": "notifications/initialized"}\n')
            self.assertTrue(refused("pskr_spot", **SPOT), "a spot of a stopped simulator")
            self.assertFalse(refused("pskr_start", port=self.port))
            self.assertTrue(is_open(self.port))
            self.assertFalse(refused("pskr_spot", **SPOT))
            self.assertFalse(refused("pskr_stop"))
            self.assertFalse(is_open(self.port))
            self.assertTrue(refused("pskr_start", port=self.port), "the second start")
            self.assertEqual(len(self.left(seconds=0)), 1)
            server.stdin.close()
            self.assertEqual(server.wait(GONE), 0)
        self.assert_ended()


class Steps(Tool):
    def test_the_command_runs_only_once_the_simulator_answers(self):
        r = self.run_tool(self.config({"start": {"1": "late"}}), self.program("sys.exit(0 if answers(WAIT) else 5)"))
        self.assertEqual(r.returncode, 0, r.err)
        self.assertEqual(self.calls()[0], ["pskr_start", {"port": self.port}])
        self.assert_ended()

    def test_each_place_has_a_port_of_its_own_and_the_command_gets_its_address(self):
        named = "import os\nsys.exit(0 if answers(WAIT) and os.environ['WSJT_RUST_TEST_PSKREPORTER_ADDRESS'] == f'127.0.0.1:{PORT}' else 5)"
        for place, port in (("1", self.port), ("3", self.port - 2)):
            with self.subTest(place=place), mock.patch.dict(os.environ, {"HARNESS_PLACE": place}):
                self.new_place(self.port)
                config = self.config(change=lambda settings: settings["simulator_answers"]["pskreporter"].update(tcp=f"127.0.0.1:{port}"))
                r = self.run_tool(config, self.program(named))
                self.assertEqual(r.returncode, 0, r.err)
                self.assertEqual(self.calls()[0], ["pskr_start", {"port": self.port}])

    def test_the_spot_is_published_at_once_and_not_again_before_its_time(self):
        body = "begin()\nspots()\ntime.sleep(1)\nsys.exit(calls('pskr_spot') - 1)"
        r = self.run_tool(self.config(), self.program(body), limits=ONE_SPOT)
        self.assertEqual(r.returncode, 0, r.err)
        self.assertEqual([values for name, values in self.calls() if name == "pskr_spot"], [SPOT])
        self.assert_ended()

    def test_the_spot_is_repeated_until_the_next_line_of_the_test(self):
        body = ("begin()\n"
                "for line in ('spot seen', 'pskr_start', 'a step nobody knows'):\n"
                "    spots(3)\n    say('TESTER: ' + line)\n    quiet()\n"
                "spots(3)\nstop()\nquiet()\n")
        r = self.run_tool(self.config(), self.program(body), limits={"SPOT_SECONDS": 0.2})
        self.assertEqual(r.returncode, 0, r.err)
        names = [name for name, _ in self.calls()]
        self.assertEqual(names.count("pskr_start"), 1, "pskr_start does nothing to a running simulator")
        self.assertNotIn("pskr_spot", names[names.index("pskr_stop"):])
        self.assertIn("NOT KNOWN", r.err)
        self.assert_ended()

    def test_a_line_is_found_on_both_streams_and_behind_other_text(self):
        body = ("begin()\n"
                "for stream in (sys.stdout, sys.stderr):\n"
                "    for before in ('', 'test the_spot_is_heard ... '):\n"
                "        n = calls('pskr_spot')\n"
                "        say(before + 'TESTER: pskr_spot', stream)\n"
                "        until('a spot', lambda: calls('pskr_spot') > n)\n"
                "        say(before + 'TESTER: spot seen', stream)\n"
                "        quiet()\n")
        r = self.run_tool(self.config(), self.program(body), limits={"SPOT_SECONDS": 0.2})
        self.assertEqual(r.returncode, 0, r.err)
        self.assertNotIn("NOT KNOWN", r.err)
        self.assert_ended()

    def test_a_test_that_begins_at_once_after_the_stop_finds_the_simulator_started_again(self):
        def check(self, late):
            first = self.program("begin()\nstop()\n", "first.py")
            second = self.program("begin()\nspots()\nsay('TESTER: spot seen')\n", "second.py")
            both = self.program(f"sys.exit(program({first[1]!r}) or program({second[1]!r}))\n")
            r = self.run_tool(self.config({"pskr_stop": late, "start": {"2": late}}), both, limits=ONE_SPOT)
            self.assertEqual(r.returncode, 0, r.err)
            self.assertEqual(self.steps(), ["pskr_start", "pskr_stop", "pskr_start", "pskr_spot"])
            self.assertEqual([v for n, v in self.calls() if n == "pskr_start"], [{"port": self.port}] * 2)
            self.assert_ended()

        self.rows(((None,), ("late",)), check)      # late: the port closes and opens after the call's answer

    def test_a_server_that_writes_much_beside_its_answers_is_understood(self):
        r = self.run_tool(self.config({"chatty": True}), self.program("begin()\nspots()\nstop()\nbegin()\n"))
        self.assertEqual(r.returncode, 0, r.err)
        self.assert_ended()

    def test_a_step_the_simulator_does_not_do_is_named_and_leaves_the_exit_code_of_the_tests(self):
        def check(self, step, how):
            # As the witness of the real tests: it ends with 77 when its step has no effect.
            body = f"begin()\nsay('TESTER: {step}')\nuntil('the call', lambda: calls({step!r}))\nsys.exit(77)"
            r = self.run_tool(self.config({step: how}), self.program(body))
            self.assertEqual(r.returncode, INCONCLUSIVE, r.err)
            self.assertIn(step, self.own_lines(r.err))
            if how == "refused":
                self.assertIn(REASON, r.err)
            self.assert_ended()

        self.rows((("pskr_spot", "refused"), ("pskr_spot", "mute"), ("pskr_spot", "dies"),
                   ("pskr_stop", "refused"), ("pskr_stop", "mute"), ("pskr_stop", "dies")), check)

    def test_a_stop_without_an_answer_ends_the_server_and_the_next_test_finds_a_new_one(self):
        # The server stays after its input is closed and is the child of a launcher, so it is gone only
        # when the tool has ended both.
        servers = '''
def servers():
    names = [n for n in os.listdir(here) if n.startswith(("alive-server", "alive-launcher"))]
    for name in names:
        try:
            os.remove(os.path.join(here, name))
        except OSError:
            pass
    return sum(os.path.exists(os.path.join(here, name)) for name in names)

begin()
until("only the new server and its launcher", lambda: servers() == 2)
spots()
say("TESTER: spot seen")
'''

        def check(self, how, rc):
            first = self.program("begin()\nstop()\n", "first.py")
            second = self.program(servers + f"sys.exit({rc})\n", "second.py")
            both = self.program(f"sys.exit(program({first[1]!r}) or program({second[1]!r}))\n")
            # END_SECONDS binds only the wait for a server that lingers.
            r = self.run_tool(self.config({"pskr_stop": how, "linger": True}, script="launcher.py"), both,
                              limits={**ONE_SPOT, "END_SECONDS": 0.5})
            self.assertEqual(r.returncode, rc, r.err)
            self.assertEqual(self.steps(), ["pskr_start", "pskr_stop", "pskr_start", "pskr_spot"])
            self.assertEqual([v for n, v in self.calls() if n == "pskr_start"], [{"port": self.port}] * 2)
            self.assertRegex(self.own_lines(r.err),
                             "pskr_stop" if how == "dies" else "pskr_stop.*no answer|no answer.*pskr_stop")
            self.assert_ended()

        self.rows((("mute", 0), ("mute", 101), ("silent", 0), ("dies", 0)), check)

    def test_a_spot_after_a_stop_without_an_answer_is_refused_and_leaves_the_exit_code_of_the_tests(self):
        # No server is there to note the call, so the program waits for the tool's own line in err.txt.
        body = '''
def refused():
    with open(os.path.join(here, "err.txt"), encoding="utf-8", errors="replace") as f:
        return any(line.startswith("pskr_simulator: ") and "pskr_spot" in line for line in f)

begin()
stop()
say("TESTER: pskr_spot")
until("the refused spot", refused)
'''

        def check(self, rc):
            r = self.run_tool(self.config({"pskr_stop": "mute"}), self.program(body + f"sys.exit({rc})\n"))
            self.assertEqual(r.returncode, rc, r.err)
            self.assertRegex(self.own_lines(r.err), r"refused: pskr_spot: \S")
            self.assertEqual([name for name, _ in self.calls()], ["pskr_start", "pskr_stop"])
            self.assert_ended()

        self.rows(((0,), (101,)), check)

    def test_a_simulator_that_refuses_the_stop_goes_on_running(self):
        body = ("begin()\nsay('TESTER: pskr_stop')\nuntil('the stop', lambda: calls('pskr_stop'))\n"
                "say('TESTER: pskr_start')\nspots()\nsay('TESTER: spot seen')\nsys.exit(0 if answers(WAIT) else 5)\n")
        r = self.run_tool(self.config({"pskr_stop": "refused"}), self.program(body), limits=ONE_SPOT)
        self.assertEqual(r.returncode, 0, r.err)
        self.assertEqual(self.steps(), ["pskr_start", "pskr_stop", "pskr_spot"])
        self.assertIn(REASON, self.own_lines(r.err))
        self.assert_ended()


class ExitCode(Tool):
    def test_the_exit_code_of_the_tests_is_the_tools(self):
        def check(self, rc):
            r = self.run_tool(self.config(), self.program(f"begin()\nsys.exit({rc})"))
            self.assertEqual(r.returncode, rc, r.err)
            self.assertNotIn("INCONCLUSIVE", r.err)
            self.assert_ended()

        self.rows(((0,), (101,), (INCONCLUSIVE,)), check)

    def test_the_reason_of_an_inconclusive_test_stands_last_on_the_error_stream(self):
        def check(self, stream, rc):
            body = (f"begin()\nsay('test it ... INCONCLUSIVE: no spot came', sys.{stream})\n"
                    f"say('more')\nsys.exit({rc})\n")
            # chatty: the server still writes its log when the tool ends the simulator.
            r = self.run_tool(self.config({"chatty": True}), self.program(body))
            self.assertEqual(r.returncode, rc, r.err[-2000:])
            reason = "pskr_simulator: INCONCLUSIVE: no spot came"
            if rc == INCONCLUSIVE:
                self.assertEqual(r.err.splitlines()[-1], reason)
            else:
                self.assertNotIn("INCONCLUSIVE", self.own_lines(r.err))
            self.assert_ended()

        self.rows((("stdout", INCONCLUSIVE), ("stderr", INCONCLUSIVE), ("stderr", 0), ("stderr", 101)), check)

    def test_the_output_of_the_tests_is_passed_on_also_what_is_no_text(self):
        body = ("sys.stdout.buffer.write(b'\\xff\\xfe no text\\n')\nsay('test result: ok', sys.stdout)\n"
                "say('a warning')\n")
        r = self.run_tool(self.config(), self.program(body))
        self.assertEqual(r.returncode, 0, r.err)
        self.assertIn("test result: ok", r.out + r.err)
        self.assertIn("a warning", r.out + r.err)

    def test_a_simulator_that_cannot_be_started_is_inconclusive_and_the_command_does_not_run(self):
        def check(self, does, limits):
            r = self.run_tool(self.config(does), self.program(""), limits=limits)
            self.assertEqual(r.returncode, INCONCLUSIVE, r.err)
            self.assertRegex(r.err, r"INCONCLUSIVE: \S")
            if does.get("start") == {"1": "refused"}:
                self.assertIn(REASON, r.err)
            self.assertFalse(self.ran())
            self.assert_ended()

        self.rows((({"load": "exit"}, {}), ({"load": "mute"}, {"LOAD_SECONDS": 1}),
                   ({"start": {"1": "refused"}}, {}), ({"start": {"1": "mute"}}, {"CALL_SECONDS": 1}),
                   ({"start": {"1": "closed"}}, {"PORT_SECONDS": 1}),
                   ({"start": {"1": "wrong"}}, {"PORT_SECONDS": 1})), check)

    def test_a_server_whose_program_is_not_there_is_inconclusive(self):
        r = self.run_tool(self.config(command=str(self.here / "python.exe")), self.program(""))
        self.assertEqual(r.returncode, INCONCLUSIVE, r.err)
        self.assertRegex(r.err, r"INCONCLUSIVE: \S")
        self.assertFalse(self.ran())

    def test_a_simulator_that_cannot_be_started_again_is_inconclusive_and_ends_the_command_with_its_tests(self):
        def check(self, how, stop):
            test = self.program("begin()\nstop()\nsay('TESTER: pskr_start')\nwaits_for('never', HANG)\n",
                                "test.py")
            r = self.run_tool(self.config({"start": {"2": how}, "pskr_stop": stop}),
                              self.program(f"sys.exit(program({test[1]!r}))"))
            self.assertEqual(r.returncode, INCONCLUSIVE, r.err)
            self.assertRegex(r.err, r"INCONCLUSIVE: \S")
            self.assertEqual(self.steps().count("pskr_start"), 2)
            self.assert_ended()

        # mute: the second start is the first of a new server
        self.rows((("refused", None), ("closed", None), ("refused", "mute")), check)

    def test_a_port_another_process_holds_is_inconclusive_and_that_process_is_left_alone(self):
        def check(self, speaks):
            with socket.create_server(("127.0.0.1", 0)) as other:   # held from its choice on: nothing takes it in between
                self.new_place(other.getsockname()[1])

                def serve():
                    with contextlib.suppress(OSError):
                        while True:
                            conn, _ = other.accept()
                            with conn, contextlib.suppress(OSError):
                                conn.settimeout(WAIT)
                                if conn.recv(64) and speaks:
                                    conn.sendall(CONNACK)

                threading.Thread(target=serve, daemon=True).start()
                r = self.run_tool(self.config(), self.program(""))
                self.assertEqual(r.returncode, INCONCLUSIVE, r.err)
                self.assertRegex(r.err, rf"INCONCLUSIVE: .*{self.port}")
                self.assertFalse(self.ran())
                self.assertTrue(is_open(self.port), "the other process lost its port")
                self.assertEqual(self.left(), [])

        self.rows(((True,), (False,)), check)

    def test_a_port_still_open_at_the_end_is_inconclusive_but_a_test_that_failed_stays_a_fail(self):
        def check(self, rc, expected):
            here, port, held = self.here, self.port, []

            def hold():
                end = time.monotonic() + HANG
                while not (here / "closed").exists() and time.monotonic() < end:
                    time.sleep(0.02)
                held.append(socket.create_server(("127.0.0.1", port)))
                (here / "held").touch()

            holder = threading.Thread(target=hold, daemon=True)
            holder.start()
            body = f"begin()\nstop()\nmarker('closed')\nwaits_for('held')\nsys.exit({rc})"
            try:
                r = self.run_tool(self.config(), self.program(body))
            finally:
                for s in held:
                    s.close()
            self.assertEqual(r.returncode, expected, r.err)
            self.assertIn(str(port), r.err)
            if expected == INCONCLUSIVE:
                self.assertRegex(r.err, r"INCONCLUSIVE: \S")
            self.assertEqual(self.left(), [])

        self.rows(((0, INCONCLUSIVE), (101, 101)), check)

    def test_a_setting_that_cannot_be_read_is_a_fault_of_the_suite(self):
        def no_file(config):
            config.unlink()

        def no_yaml(config):
            config.write_text("simulator_runs: [", encoding="utf-8")

        def no_mcp(config):
            (config.parent / "station.json").unlink()

        def without(*path):
            def change(settings):
                for key in path[:-1]:
                    settings = settings[key]
                del settings[path[-1]]
            return change

        def other_server(settings):
            settings["simulator_runs"]["band"]["server"] = "other"

        def check(self, _, spoilt, change):
            config = self.config(change=change)
            if spoilt:
                spoilt(config)
            r = self.run_tool(config, self.program(""))
            self.assertEqual(r.returncode, 2, r.err)
            self.assertNotIn("Traceback", r.err)
            self.assertTrue(r.err.strip(), "it names no reason")
            self.assertFalse(self.ran())
            self.assert_ended()

        self.rows((("no settings", no_file, None), ("no YAML", no_yaml, None), ("no MCP file", no_mcp, None),
                   ("no simulator_runs", None, without("simulator_runs")),
                   ("no band", None, without("simulator_runs", "band")),
                   ("no mcp", None, without("simulator_runs", "band", "mcp")),
                   ("a server the MCP file has not", None, other_server),
                   ("no simulator_answers", None, without("simulator_answers")),
                   ("no pskreporter", None, without("simulator_answers", "pskreporter"))), check)

    def test_a_command_that_cannot_be_started_gives_127(self):
        r = self.run_tool(self.config(), [str(self.here / "missing.exe")])
        self.assertEqual(r.returncode, 127, r.err)
        self.assert_ended()


class End(Tool):
    def test_a_server_that_stays_after_its_input_is_closed_is_ended_with_its_children(self):
        r = self.run_tool(self.config({"linger": True}, script="launcher.py"), self.program("begin()\n"),
                          limits={"END_SECONDS": 0.5})
        self.assertEqual(r.returncode, 0, r.err)
        self.assert_ended()

    def test_a_process_that_keeps_the_output_open_does_not_hold_the_tool(self):
        child = self.program("waits_for('end')\n", "child.py")
        body = f"subprocess.Popen({child!r})\nuntil('the child', lambda: os.path.exists(os.path.join(here, 'ran')))\n"
        try:
            r = self.run_tool(self.config(), self.program(body), limits={"READ_SECONDS": 0.5})
        finally:
            (self.here / "end").touch()
        self.assertEqual(r.returncode, 0, r.err)
        self.assertNotIn("waited in vain", r.out + r.err)
        self.assertFalse(is_open(self.port))
        self.assertEqual(self.left("server*"), [])

    def test_ctrl_c_ends_the_simulator_and_the_command_with_its_tests(self):
        test = "begin()\nspots()\nmarker('at work')\nwaits_for('never', HANG)\n"
        def check(self, does, moment):
            inner = self.program(test, "test.py")
            r = self.run_tool(self.config(does), self.program(f"sys.exit(program({inner[1]!r}))"), interrupt=moment)
            self.assertEqual(r.returncode, 130, r.err)
            self.assert_ended()

        self.rows((({}, "at work"), ({"load": "mute"}, "loading")), check)

    def test_a_killed_tool_ends_its_simulator_while_the_command_still_runs(self):
        command = self.program("begin()\nspots()\nmarker('at work')\nwaits_for('end')\n")
        child = self.start(self.config(), command)
        try:
            end = time.monotonic() + HANG
            while not (self.here / "at work").exists():
                self.assertIsNone(child.poll(), self.said())
                self.assertLess(time.monotonic(), end, self.said())
                time.sleep(0.02)
            child.kill()
            child.wait()
            self.assertEqual(self.left("server*"), [], "the simulator still runs")
            self.assertFalse(is_open(self.port))
        finally:
            (self.here / "end").touch()
        self.assertEqual(self.left(), [])


if __name__ == "__main__":
    unittest.main()
