"""harness/project/tools/simulator_ready.py, the check before a simulator suite's tests: exit 0 when
each simulator answers, 77 (INCONCLUSIVE) naming each one that does not, 2 for a simulator the
setting does not describe.

Each check starts its own stand-ins on 127.0.0.1, on ports the system gives, and runs the tool
on a settings file in a temporary folder. No simulator, station, radio or network.
"""
import os
import socket
import subprocess
import sys
import tempfile
import threading
import unittest

import yaml

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
TOOL = os.path.join(ROOT, "harness", "project", "tools", "simulator_ready.py")
CONFIG = os.path.join(ROOT, "harness", "project", "config.yaml")
CONNECT = bytes.fromhex("101100044d5154540402003c00057265616479")
CONNACK = bytes.fromhex("20020000")


class StandIn:
    """A TCP server on 127.0.0.1 that reads what it is sent and replies with `reply`; None: it says nothing."""

    def __init__(self, reply):
        self.reply, self.server = reply, socket.create_server(("127.0.0.1", 0))
        self.port = self.server.getsockname()[1]
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        self.server.settimeout(0.2)
        while not self.stop.is_set():
            try:
                conn, _ = self.server.accept()
            except OSError:
                continue
            with conn:
                conn.settimeout(5)
                try:
                    conn.recv(len(CONNECT))
                    if self.reply is not None:
                        conn.sendall(self.reply)
                    else:
                        self.stop.wait(5)
                except OSError:
                    pass

    def close(self):
        self.stop.set()
        self.thread.join(10)
        self.server.close()


def closed_port():
    """A port on 127.0.0.1 that nothing listens on."""
    with socket.create_server(("127.0.0.1", 0)) as s:
        return s.getsockname()[1]


class Ready(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory(prefix="simulator-ready-")
        self.addCleanup(self.dir.cleanup)
        self.answers = {}

    def stand_in(self, name, reply):
        s = StandIn(reply)
        self.addCleanup(s.close)
        self.describe(name, s.port)

    def describe(self, name, port):
        self.answers[name] = {"tcp": f"127.0.0.1:{port}", "send": CONNECT.hex(), "expect": "2002"}

    def run_tool(self, *names):
        config = os.path.join(self.dir.name, "config.yaml")
        with open(config, "w", encoding="utf-8") as f:
            yaml.safe_dump({"project": "fixture", "simulator_answers": self.answers}, f)
        r = subprocess.run([sys.executable, TOOL, "--config", config, *names], capture_output=True, text=True,
                           timeout=60)
        return r.returncode, r.stderr

    def test_a_simulator_that_answers_passes_the_check(self):
        self.stand_in("broker", CONNACK)
        rc, err = self.run_tool("broker")
        self.assertEqual(rc, 0, err)

    def test_a_simulator_that_is_not_running_is_inconclusive_and_named(self):
        self.describe("broker", closed_port())
        rc, err = self.run_tool("broker")
        self.assertEqual(rc, 77, err)
        self.assertIn("INCONCLUSIVE: the simulator broker does not answer", err)

    def test_a_program_that_answers_something_else_is_inconclusive(self):
        self.stand_in("broker", b"HTTP/1.1 400 Bad Request\r\n\r\n")
        rc, err = self.run_tool("broker")
        self.assertEqual(rc, 77, err)
        self.assertIn("the simulator broker does not answer", err)

    def test_a_program_that_accepts_and_stays_silent_is_inconclusive(self):
        self.stand_in("broker", None)
        rc, err = self.run_tool("broker")
        self.assertEqual(rc, 77, err)
        self.assertIn("the simulator broker does not answer", err)

    def test_of_two_simulators_only_the_missing_one_is_named(self):
        self.stand_in("broker", CONNACK)
        self.describe("radio", closed_port())
        rc, err = self.run_tool("broker", "radio")
        self.assertEqual(rc, 77, err)
        self.assertIn("the simulator radio does not answer", err)
        self.assertNotIn("simulator broker", err)

    def test_a_simulator_the_setting_does_not_describe_is_a_fault_not_inconclusive(self):
        self.stand_in("broker", CONNACK)
        rc, err = self.run_tool("brokre")
        self.assertEqual(rc, 2, err)
        self.assertIn("simulator_answers: brokre is not described", err)

    def test_each_simulator_of_the_projects_settings_is_described(self):
        with open(CONFIG, encoding="utf-8") as f:
            answers = yaml.safe_load(f)["simulator_answers"]
        sys.path.insert(0, os.path.dirname(TOOL))
        try:
            import simulator_ready
        finally:
            sys.path.pop(0)
        probes = simulator_ready.probes(CONFIG, list(answers))
        self.assertEqual(probes["pskreporter"], ("127.0.0.1", 1883, CONNECT, bytes.fromhex("2002")))


if __name__ == "__main__":
    unittest.main()
