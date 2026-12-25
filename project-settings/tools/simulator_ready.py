#!/usr/bin/env python3
"""Check, before the tests of a simulator suite, that each simulator it needs answers: exit 77
(INCONCLUSIVE, gate.py) naming each one that does not, else 0.

    python project-settings/tools/simulator_ready.py [--config FILE] NAME...

A tool that starts such a simulator makes the check itself, with `probes` and `silence`
(pskr_simulator.py). A suite whose simulator somebody else starts calls it as the first step of its
`run:` and of its `filter:` form: `python project-settings/tools/simulator_ready.py NAME && COMMAND`.
`simulator_answers:` in the project's settings (FILE, default project-settings/config.yaml)
tells for each NAME how the simulator is reached and what counts as its answer:

    simulator_answers:
      NAME: {tcp: HOST:PORT, send: HEX, expect: HEX}

It answers when a TCP connection to HOST:PORT opens within TIMEOUT seconds, the bytes of `send`
are written to it, and the first bytes it sends back within TIMEOUT seconds begin with those of
`expect`. Without `send` nothing is written; without `expect` the open connection is the answer.
A missing simulator makes the run inconclusive, which is no pass. A simulator that fails during
the run, after this check, fails the suite. A NAME the setting does not describe, or a setting it
cannot read, exits 2: a fault of the suite, not of the simulator.
"""
import argparse
import socket
import sys
from pathlib import Path

import yaml

INCONCLUSIVE = 77   # the suite's exit code that gate.py reads as INCONCLUSIVE
TIMEOUT = 3         # seconds for the connection and for the answer
CONFIG = Path(__file__).resolve().parents[1] / "config.yaml"


class Fault(Exception):
    """A setting that cannot be read (exit 2)."""


def probes(config, names):
    """{name: (host, port, send bytes, expect bytes)} of `simulator_answers:` for each name."""
    settings = yaml.safe_load(Path(config).read_text(encoding="utf-8"))
    given = (settings.get("simulator_answers") if isinstance(settings, dict) else None) or {}
    out = {}
    for name in names:
        entry = given.get(name) if isinstance(given, dict) else None
        if not isinstance(entry, dict) or not isinstance(entry.get("tcp"), str) or ":" not in entry["tcp"]:
            raise Fault(f"simulator_answers: {name} is not described as {{tcp: HOST:PORT, send: HEX, expect: HEX}}")
        host, port = entry["tcp"].rsplit(":", 1)
        try:
            out[name] = (host, int(port), bytes.fromhex(str(entry.get("send") or "")),
                         bytes.fromhex(str(entry.get("expect") or "")))
            if not 0 < out[name][1] < 65536:
                raise ValueError(f"port {port} out of range")
        except ValueError as e:
            raise Fault(f"simulator_answers: {name}: {e}") from e
    return out


def silence(host, port, send, expect):
    """Why the simulator at host:port gives no answer, or None when it answers."""
    try:
        with socket.create_connection((host, port), timeout=TIMEOUT) as s:
            s.sendall(send)
            got = b""
            while len(got) < len(expect):
                part = s.recv(len(expect) - len(got))
                if not part:
                    break
                got += part
    except OSError as e:
        return f"no answer at {host}:{port}: {e}"
    if got != expect:
        return f"at {host}:{port} answered {got.hex() or 'nothing'}, not {expect.hex()}"
    return None


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--config", default=CONFIG, help="the project's settings (default: %(default)s)")
    parser.add_argument("names", nargs="+", metavar="NAME", help="a simulator of simulator_answers:")
    args = parser.parse_args(argv)
    try:
        found = {name: silence(*probe) for name, probe in probes(args.config, args.names).items()}
    except (Fault, OSError, yaml.YAMLError) as e:
        print(f"simulator_ready: {e}", file=sys.stderr)
        return 2
    missing = {name: why for name, why in found.items() if why}
    for name, why in missing.items():
        print(f"simulator_ready: INCONCLUSIVE: the simulator {name} does not answer: {why}", file=sys.stderr)
    return INCONCLUSIVE if missing else 0


if __name__ == "__main__":
    sys.exit(main())
