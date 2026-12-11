"""TR-21: `equivalence` and `identities`.

The synthetic cases build commits of a small model in a temporary git repository and
compare them with the real pinned Pilot; each mutation's oracle is the edit itself. E1 and
E10 (b) read this repository's own history as fixed input.
"""
import contextlib
import io
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock
import importlib.util

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("equivalence_tool", ROOT / "tools/sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)
CACHE = Path.home() / ".cache/wsjtx-rust/sysml-tools"

META = """/* Shared metadata header. */
package Meta {
    private import ScalarValues::*;
    enum def State { enum planned; enum partial; }
    metadata def Status { attribute build : State; }
    metadata def ImplementedIn { attribute module : String; }
}
"""
CORE = """// Keep the core small.
package Core {
    private import ScalarValues::*;
    private import Meta::*;

    /* First package note. */
    /* Second package note. */
    attribute def Size {
        doc /* A size in bytes; see Core::Run. */
    }
    attribute def Spare;
    attribute def Limits {
        doc /* Bounds of the core. */
        attribute bufferBytes : Integer = 8192;
        attribute peers : Integer [0..4];
    }
    item def Command;
    item def Reply;
    item def Ticket;
    port def CommandPort {
        in item command : Command;
        out item reply : Reply;
    }
    part def Base;
    part def Other;
    part def <E1> Engine {
        @Status { build = State::planned; }
        @ImplementedIn { module = "server/a.rs"; }
        attribute size : Size;
        attribute rpm : Integer = 8192;
    }
    part def Station :> Base {
        doc /* The station. */
        attribute limits : Limits;
        port control : CommandPort;
        part engine : Engine;
        part spare : Engine;
        ref part target : Engine :> engine;
        ref item ticket : Ticket;
    }
    part def Variant :> Station {
        part bigEngine :>> engine;
    }
    requirement def Goal;
    requirement goal1 : Goal {
        subject s : Station;
    }
    requirement goal2 : Goal;
    requirement goal3 : Goal;
    dependency d1 from goal1 to goal2;
    part station : Station;
    satisfy goal1 by station;
    satisfy goal2 by station;
    verification def CheckGoal;
    verification check1 : CheckGoal {
        objective { verify goal1; }
    }
    part system {
        part a : Station;
        part b : Station;
        part c : Station;
        connect a to b;
        satisfy goal1 by a;
    }
    view overview {
        expose system::*;
    }
    action def Run {
        doc /* Runs, see [spec](Spec.md). */
    }
}
"""
EXTRA = """package Extra {
    private import ScalarValues::*;
    attribute def Limits {
        attribute bufferBytes : Integer = 100;
    }
    part def Gauge {
        attribute limit : Limits;
    }
}
"""
RUN = """    action def Run {
        doc /* Runs, see [spec](Spec.md). */
    }
"""
GAUGE = """    part def Gauge {
        attribute limit : Limits;
    }
"""
BASE = {
    "docs/sysml/Meta.sysml": META,
    "docs/sysml/Core.sysml": CORE,
    "docs/sysml/Extra.sysml": EXTRA,
    "docs/sysml/Spec.md": "The spec.\n",
    "docs/sysml/Other.md": "Another file.\n",
}
# A suite file of the registry folder, citing a model file by its path.
SUITE_FILE = "harness/project/suites/models.yaml"
CITING = {
    "server/main.rs": "// See Core::Run.\n// See Core::Nothing.\nfn main() {}\n",
    SUITE_FILE: "paths: [docs/sysml/Extra.sysml]\n",
}
# A branch whose registry stands at .harness/: that root stays checked.
OLD_ROOT = SUITE_FILE, ".harness/suites.yaml"


def edit(files: dict, path: str, old: str, new: str) -> dict:
    """`files` with the one occurrence of `old` in `path` replaced by `new`."""
    assert files[path].count(old) == 1, (path, old)
    return {**files, path: files[path].replace(old, new)}


def moved(files: dict, ticket=True, run=True) -> dict:
    """Ticket and Run moved from Core to docs/sysml/sub/Ops.sysml, package Ops, with the
    import Core needs, the qualified name in Size's doc and Run's link updated."""
    members = []
    if ticket:
        files = edit(files, "docs/sysml/Core.sysml", "    item def Ticket;\n", "")
        files = edit(files, "docs/sysml/Core.sysml", "    private import Meta::*;\n",
                     "    private import Meta::*;\n    private import Ops::*;\n")
        members.append("    item def Ticket;\n")
    if run:
        files = edit(files, "docs/sysml/Core.sysml", "see Core::Run", "see Ops::Run")
        files = edit(files, "docs/sysml/Core.sysml", RUN, "")
        members.append(RUN.replace("(Spec.md)", "(../Spec.md)"))
    return {**files, "docs/sysml/sub/Ops.sysml": "package Ops {\n" + "".join(members) + "}\n"}


def limits_moved(files: dict, value="100") -> dict:
    """Both Limits moved to Moved.sysml, packages MovedA and MovedB."""
    core_limits = CORE[CORE.index("    attribute def Limits {"):CORE.index("    item def Command;")]
    extra_limits = EXTRA[EXTRA.index("    attribute def Limits {"):EXTRA.index("    part def Gauge {")]
    files = edit(files, "docs/sysml/Core.sysml", core_limits, "")
    files = edit(files, "docs/sysml/Core.sysml", "    private import Meta::*;\n",
                 "    private import Meta::*;\n    private import MovedA::*;\n")
    files = edit(files, "docs/sysml/Extra.sysml", extra_limits, "    private import MovedB::*;\n")
    text = ("package MovedA {\n    private import ScalarValues::*;\n" + core_limits + "}\n"
            "package MovedB {\n    private import ScalarValues::*;\n" + extra_limits.replace("100", value) + "}\n")
    return {**files, "docs/sysml/Moved.sysml": text}


def modes(package: str, user: str, literals: str = "enum ft4; enum ft8;") -> str:
    """A package holding an enum def Mode and a part def whose attribute `user` it types."""
    return (f"package {package} {{\n    enum def Mode {{ {literals} }}\n"
            f"    part def Use{package} {{\n        attribute {user} : Mode;\n    }}\n}}\n")


# E13, E14: equal same-named Modes in A and B; A's file renamed so that it is read after B's.
MODES = {"docs/sysml/A.sysml": modes("A", "a"), "docs/sysml/B.sysml": modes("B", "b")}
MODES_MOVED = {"docs/sysml/B.sysml": modes("B", "b"), "docs/sysml/Z/A.sysml": modes("A", "a")}
CORE_PATH = "docs/sysml/Core.sysml"
CITED = {**BASE, **CITING}
RUN_ONLY = moved(CITED, ticket=False)
NODOC = edit(BASE, CORE_PATH, "        doc /* Bounds of the core. */\n", "")
# Each synthetic case: (base files, head files). The base of E8 carries the citations.
CASES = {
    "E2": (BASE, edit(BASE, CORE_PATH, "The station.", "The station!")),
    "E3 attribute": (BASE, edit(BASE, CORE_PATH, "        attribute peers : Integer [0..4];\n", "")),
    "E3 action": (BASE, edit(BASE, CORE_PATH, RUN, "")),
    "E4 dependency": (BASE, edit(BASE, CORE_PATH, "from goal1 to goal2", "from goal1 to goal3")),
    "E4 verify": (BASE, edit(BASE, CORE_PATH, "verify goal1;", "verify goal2;")),
    "E4 type": (BASE, edit(BASE, CORE_PATH, "attribute size : Size;", "attribute size : Spare;")),
    "E5 value": (BASE, edit(BASE, CORE_PATH, "rpm : Integer = 8192;", "rpm : Integer = 8193;")),
    "E5 multiplicity": (BASE, edit(BASE, CORE_PATH, "[0..4]", "[0..5]")),
    "E5 rename": (BASE, edit(BASE, CORE_PATH, "action def Run {", "action def Execute {")),
    "E6": (BASE, edit(edit(BASE, "docs/sysml/Extra.sysml", GAUGE, ""), CORE_PATH, RUN, RUN + GAUGE)),
    "E6 qualified": (BASE, edit(edit(BASE, "docs/sysml/Extra.sysml", GAUGE, ""), CORE_PATH, RUN,
                                RUN + GAUGE.replace(": Limits", ": Extra::Limits"))),
    "E7": (BASE, moved(BASE)),
    "E7 citation": (BASE, edit(moved(BASE), CORE_PATH, "see Ops::Run", "see Ops::Ticket")),
    "E7 note": (BASE, edit(moved(BASE), CORE_PATH, "// Keep the core small.\n", "")),
    "E8 a": (CITED, RUN_ONLY),
    "E8 a updated": (CITED, edit(RUN_ONLY, "server/main.rs", "Core::Run", "Ops::Run")),
    "E8 b": (CITED, {**{k: v for k, v in CITED.items() if k != "docs/sysml/Extra.sysml"},
                     "docs/sysml/sub/Extra.sysml": EXTRA}),
    "E8 b updated": (CITED, {**{k: v for k, v in CITED.items() if k != "docs/sysml/Extra.sysml"},
                             "docs/sysml/sub/Extra.sysml": EXTRA,
                             SUITE_FILE: "paths: [docs/sysml/sub/Extra.sysml]\n"}),
    "E8 b old root": ({OLD_ROOT[1] if k == OLD_ROOT[0] else k: v for k, v in CITED.items()},
                      {**{(OLD_ROOT[1] if k == OLD_ROOT[0] else k): v for k, v in CITED.items() if k != "docs/sysml/Extra.sysml"},
                       "docs/sysml/sub/Extra.sysml": EXTRA}),
    "E8 d": (CITED, edit(RUN_ONLY, CORE_PATH, "    private import Meta::*;\n",
                         "    private import Meta::*;\n    public import Ops::Run;\n")),
    "E12 a": (BASE, edit(BASE, CORE_PATH, "attribute def Spare;", "item def Spare;")),
    "E12 b": (BASE, edit(BASE, CORE_PATH, "<E1>", "<E2>")),
    "E12 c": (BASE, edit(BASE, CORE_PATH, "in item command", "out item command")),
    "E12 d": (BASE, edit(BASE, CORE_PATH, "Station :> Base", "Station :> Other")),
    "E12 e": (BASE, edit(BASE, CORE_PATH, ":> engine;", ":> spare;")),
    "E12 f": (BASE, edit(BASE, CORE_PATH, ":>> engine;", ":>> spare;")),
    "E12 g": (BASE, edit(BASE, CORE_PATH, "satisfy goal1 by a;", "satisfy goal2 by a;")),
    "E12 h": (BASE, edit(BASE, CORE_PATH, "subject s : Station;", "subject s : Engine;")),
    "E12 i": (BASE, edit(BASE, CORE_PATH, "connect a to b;", "connect a to c;")),
    "E12 j status": (BASE, edit(BASE, CORE_PATH, "State::planned", "State::partial")),
    "E12 j module": (BASE, edit(BASE, CORE_PATH, "server/a.rs", "server/b.rs")),
    "E12 k dropped": (BASE, edit(BASE, CORE_PATH, "    /* First package note. */\n", "")),
    "E12 k altered": (BASE, edit(BASE, CORE_PATH, "Second package note.", "Second package note!")),
    "E12 l": (BASE, edit(BASE, CORE_PATH, "    satisfy goal2 by station;\n", "")),
    "E12 m": (BASE, edit(BASE, CORE_PATH, "[spec](Spec.md)", "[spec](Other.md)")),
    "E12 n": (BASE, limits_moved(BASE, "101")),
    "E12 n unchanged": (BASE, limits_moved(BASE)),
    # Owners of same-named elements, expose, members of no package.
    "E12 o": (BASE, edit(edit(BASE, CORE_PATH, "bufferBytes : Integer = 8192;", "bufferBytes : Integer = 100;"),
                         "docs/sysml/Extra.sysml", "bufferBytes : Integer = 100;", "bufferBytes : Integer = 8192;")),
    "E12 p": (BASE, edit(edit(BASE, CORE_PATH, "        attribute peers : Integer [0..4];\n", ""),
                         "docs/sysml/Extra.sysml", "        attribute bufferBytes : Integer = 100;\n",
                         "        attribute bufferBytes : Integer = 100;\n        attribute peers : Integer [0..4];\n")),
    "E12 q": (BASE, edit(BASE, CORE_PATH, "expose system::*;", "expose system;")),
    "E12 q dropped": (BASE, edit(BASE, CORE_PATH, "        expose system::*;\n", "")),
    "E12 r": (BASE, edit(BASE, "docs/sysml/Meta.sysml", "Shared metadata header.", "Shared metadata header!")),
    "E12 r dropped": (BASE, edit(BASE, "docs/sysml/Meta.sysml", "/* Shared metadata header. */\n", "")),
    # Two Limits with equal own facts (no doc, as in the real model), the file of one moved
    # so that it is read first: equivalent, paired by their named members.
    "E12 s": (NODOC, {**{k: v for k, v in NODOC.items() if k != "docs/sysml/Extra.sysml"},
                      "docs/sysml/A/Extra.sysml": EXTRA}),
    "E13": (MODES, MODES_MOVED),
    "E14": (MODES, {**MODES_MOVED, "docs/sysml/Z/A.sysml": modes("A", "a", "enum ft4; enum ft8; enum ft2;")}),
}
FIXTURE_PROBE = "tools/sysml/tests/test_fixture_probe.py"
PLAIN_PROBE = "tools/sysml/tests/test_plain.py"


def reader_cases() -> dict:
    """E15 d and e: (base files, head files)."""
    run_moved = moved(BASE, ticket=False)
    return {
        "E15 d": (BASE, {**limits_moved(BASE), FIXTURE_PROBE: 'STATION = "package Core {"\n# Reads Core::Limits.\n'
                                                              "# Reads Extra::Limits.\n"}),
        "E15 e": (BASE, {**run_moved, "tests/probe.cjs": "// package Core {\n// Reads Core::Run.\n",
                         PLAIN_PROBE: "# Reads Core::Run.\n"}),
    }


# Lookup readers: a prefix in one string, the rest of the name in another literal.
JS_READER = "const find=n=>model.resolve(`{prefix}::${{n}}`);\nfind('{name}');\n"
RUST_READER = 'fn find(name: &str) -> String {{ format!("{prefix}::{{name}}") }}\nfn main() {{ find("{name}"); }}\n'
FSTRING_READER = "find = lambda n: f\"{prefix}::{{n}}\"\nfind('{name}')\n"
JOINED_READER = "find = lambda n: '{prefix}::' + n\nfind('{name}')\n"
LOOKUP_PROBE = "tools/sysml/tests/test_lookup_probe.py"
FIXTURE_READER = 'STATION = "package Core {{"\nfind = lambda n: f"{prefix}::{{n}}"\nfind(\'{name}\')\n'


def reader(form: str, prefix: str = "Core", name: str = "Run") -> str:
    return form.format(prefix=prefix, name=name)


def lookup_cases() -> dict:
    """L1 to L5 and N1 to N6: (base files, head files); the head moves Run unless named."""
    run_moved = moved(BASE, ticket=False)
    imported = edit(RUN_ONLY, CORE_PATH, "    private import Meta::*;\n", "    private import Meta::*;\n    public import Ops::Run;\n")
    gauge_moved = edit(edit(BASE, "docs/sysml/Extra.sysml", GAUGE, ""), CORE_PATH, RUN,
                       RUN + GAUGE.replace(": Limits", ": Extra::Limits"))
    return {
        "L1": (BASE, {**run_moved, "tests/lookup.cjs": reader(JS_READER)}),
        "L2 tests": (BASE, {**run_moved, "server/tests/lookup.rs": reader(RUST_READER)}),
        "L2 module": (BASE, {**run_moved, "server/src/lookup_tests.rs": reader(RUST_READER)}),
        "L3 format": (BASE, {**run_moved, "tools/probe_lookup.py": reader(FSTRING_READER)}),
        "L3 joined": (BASE, {**run_moved, "tools/probe_joined.py": reader(JOINED_READER)}),
        "L4 prefix": (BASE, {**limits_moved(BASE), "tests/lookup.cjs": reader(JS_READER, "Core::Limits", "bufferBytes")}),
        "L4 relative": (BASE, {**limits_moved(BASE), "tests/lookup.cjs": reader(JS_READER, name="Limits::bufferBytes")}),
        "L5 composed": (CITED, {**imported, "tests/lookup.cjs": reader(JS_READER)}),
        "L5 whole": (CITED, {**imported, "tests/lookup_whole.cjs": "const name = 'Core::Run';\n"}),
        "N1": (BASE, {**run_moved, "tests/lookup.cjs": reader(JS_READER, "Ops"),
                      "tests/lookup_whole.cjs": reader(JS_READER, name="Ops::Run"),
                      "server/tests/lookup.rs": reader(RUST_READER, "Ops"),
                      "tools/probe_lookup.py": reader(FSTRING_READER, "Ops"),
                      "tools/probe_joined.py": reader(JOINED_READER, "Ops")}),
        "N2": (BASE, {**run_moved, "tests/lookup.cjs": reader(JS_READER, name="Nothing")}),
        "N3": (BASE, {**run_moved, "tests/lookup_text.cjs": "const text = 'see Core:: docs';\nconst name = 'Run';\n",
                      "tests/lookup_comment.cjs": "// Core::${n}\nconst name = 'Run';\n",
                      "server/tests/lookup_brace.rs": 'const TEXT: &str = "Core::{{n}}";\nconst NAME: &str = "Run";\n'}),
        "N4": (BASE, {**run_moved, "server/src/lookup.rs": reader(RUST_READER)}),
        "N5 own": (BASE, {**run_moved, LOOKUP_PROBE: reader(FIXTURE_READER)}),
        "N5 other": (BASE, {**gauge_moved, LOOKUP_PROBE: reader(FIXTURE_READER, "Extra", "Gauge")}),
        "N6": (BASE, {**run_moved, "tests/lookup.cjs": reader(JS_READER, name="Core::Run")}),
    }


# The assignment table of 5da7aab02: part file -> moved identities.
TABLE = {
    "backend/modes/ModesCatalog.sysml": "CL-007-03 CL-007-04 CL-009-01 TC-005-001 TC-005-002 TC-004-001 TC-004-002 TC-004-003",
    "backend/receive/ReceiveCatalog.sysml": "CL-007-01 CL-007-05 CL-008-02 TC-004-004 CL-045-01 CL-045-02 CL-045-03 TC-045-001 TC-045-002",
    "backend/profile/ProfileCatalog.sysml": "CL-005-01 CL-005-04 CL-005-05 CL-006-01 TC-022-002 TC-022-003 TC-018-001 TC-018-002",
    "backend/mcp/McpCatalog.sysml": "CL-012-01 CL-012-02 TC-020-001 TC-020-002",
    "backend/audio/AudioCatalog.sysml": "CL-044-07 TC-044-006",
    "backend/radioControl/RadioControlCatalog.sysml": "CL-008-06 CL-022-04 CL-044-01 CL-044-02 CL-044-03 CL-044-04 "
    "TC-044-001 TC-044-003 CL-044-09 TC-044-012 CL-044-10 TC-044-008 CL-044-15 TC-044-020 TC-044-022 TC-044-021",
    "backend/web/WebCatalog.sysml": "CL-003-03 CL-003-06 TC-021-005 TC-021-008 CL-051-01",
    "backend/station/StationCatalog.sysml": "CL-008-07 CL-044-16 TC-044-023",
    "backend/transmit/TransmitCatalog.sysml": "CL-009-02 CL-009-03 CL-009-04 TC-006-001 TC-008-003 TC-008-002 CL-043-02",
    "backend/qso/QsoCatalog.sysml": "CL-011-03 CL-010-01 CL-010-04 CL-010-15 CL-010-12 TC-007-001 TC-007-005 TC-011-001 "
    "TC-011-002 CL-039-21 CL-039-23 TC-039-022 CL-055-01 TC-055-001 CL-110-01 TC-110-001 TC-110-002 TC-110-003 "
    "TC-110-005 TC-110-006 CL-111-02 CL-111-05 CL-111-08 CL-111-10 TC-111-003 TC-111-004 TC-111-006 TC-111-012 "
    "TC-111-016 CL-024-02 TC-024-005 TC-024-006 CL-024-03 TC-024-007 TC-024-008 TC-024-009 CL-024-04 TC-024-011 "
    "TC-024-012 TC-024-013 TC-024-014 CL-099-01 CL-099-02 TC-099-001 TC-099-002 TC-099-003 TC-099-004 CL-063-01 "
    "CL-063-02 TC-063-001 TC-063-002 TC-063-003 TC-063-004 CL-063-06 TC-063-011 CL-097-02 CL-097-03 CL-097-05 "
    "TC-097-004 TC-097-005 TC-097-006 TC-097-007 TC-097-008 TC-097-010",
    "interfaces/UdpCatalog.sysml": "CL-040-01 CL-040-02 CL-040-03 CL-040-04 CL-040-06 TC-012-006 CL-040-07 TC-012-007 "
    "TC-012-001 TC-012-002 TC-012-003 TC-012-004 CL-112-01 CL-112-02 CL-112-03 CL-112-04 CL-112-06 TC-112-001 "
    "TC-112-002 TC-112-003 TC-112-004 TC-112-006",
    "frontend/FrontendCatalog.sysml": "CL-010-16 CL-010-06 CL-073-01 TC-073-001 TC-073-002 TC-073-003 CL-057-03 TC-057-004 "
    "CL-039-04 CL-055-04 CL-055-05 TC-055-007 CL-051-02 CL-051-03 TC-051-002 CL-050-01 CL-050-02 CL-054-02 TC-050-001 "
    "TC-050-002 CL-050-03 CL-050-05 TC-050-003 TC-050-005 CL-050-07 TC-050-007 CL-050-08 TC-050-008 TC-054-002 "
    "CL-060-01 TC-060-001 CL-061-01 TC-061-001 TC-061-002 CL-037-01 CL-037-02 CL-037-03 TC-037-001 TC-037-002 "
    "CL-065-02 TC-065-003 TC-082-004 CL-037-04 TC-037-003 CL-061-02 TC-061-003 CL-061-03 TC-061-004 CL-061-05 "
    "TC-061-008 TC-061-009 CL-096-01 TC-096-001 TC-096-002",
}


class Repository:
    """A temporary git repository; `commit` writes a whole tree of files."""

    def __init__(self, folder: Path):
        self.root = folder
        self.git("init", "-q", "-b", "main")

    def git(self, *args: str) -> str:
        env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        env.update(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
        return subprocess.run(["git", "-c", "core.autocrlf=false", "-C", str(self.root), *args], check=True,
                              capture_output=True, text=True, env=env).stdout.strip()

    def commit(self, files: dict, message: str = "change") -> str:
        for entry in self.root.iterdir():
            if entry.name != ".git":
                shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
        for path, text in files.items():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8", newline="\n")
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD")


def run(*argv: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = tool.main(["--cache-dir", str(CACHE), *argv])
    return code, out.getvalue(), err.getvalue()


class SyntheticEquivalenceTests(unittest.TestCase):
    """E2 to E9 and E12 on one temporary repository, compared in one batch."""

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        repository = Repository(Path(cls.folder.name))
        commits = {}

        def sha(files):
            key = tuple(sorted(files.items()))
            if key not in commits:
                commits[key] = repository.commit(files)
            return commits[key]

        cases = {**CASES, **reader_cases(), **lookup_cases()}
        names = list(cases)
        pairs = [(sha(base), sha(head)) for base, head in cases.values()]
        cls.broken = sha(edit(BASE, CORE_PATH, "part def Base;", "part def Base :> Missing;"))
        cls.base = sha(BASE)
        cls.patch = mock.patch.object(tool, "ROOT", repository.root)
        cls.patch.start()
        results, cls.exports = tool.compare_revisions(pairs, CACHE)
        cls.results = dict(zip(names, results))

    @classmethod
    def tearDownClass(cls):
        cls.patch.stop()
        cls.folder.cleanup()

    def outcome(self, name: str, code: int, *expected: str):
        """The case exits with `code` and prints a line starting with each of `expected`."""
        found, lines = self.results[name]
        self.assertEqual(found, code, f"{name}:\n" + "\n".join(lines))
        for prefix in expected:
            self.assertTrue(any(line.startswith(prefix) for line in lines), f"{name}: no line {prefix!r}:\n" + "\n".join(lines))
        return lines

    def kind(self, name: str, prefix: str, word: str):
        """The case exits 1 with a line starting with `prefix` that names the kind `word`."""
        lines = self.outcome(name, 1, prefix)
        self.assertTrue(any(line.startswith(prefix) and word in line for line in lines),
                        f"{name}: no {prefix!r} line naming {word}:\n" + "\n".join(lines))

    def test_e2_doc_character(self):
        """TV-050 (TR-21): E2: doc character."""
        self.outcome("E2", 1, "changed Station doc Core.sysml -> Core.sysml")

    def test_e3_dropped_element(self):
        """TV-051 (TR-21): E3: dropped element."""
        self.outcome("E3 attribute", 1, "missing Limits::peers Core Core.sysml")
        self.outcome("E3 action", 1, "missing Run Core Core.sysml")

    def test_e4_changed_target(self):
        """TV-052 (TR-21): E4: changed target."""
        self.kind("E4 dependency", "changed d1 ", "Dependency")
        self.kind("E4 verify", "changed check1 ", "RequirementVerificationMembership")
        lines = self.outcome("E4 type", 1, "changed Engine::size ")
        self.assertTrue(any("FeatureTyping" in line for line in lines if line.startswith("changed Engine::size ")), lines)

    def test_e5_value_multiplicity_rename(self):
        """TV-053 (TR-21): E5: value multiplicity rename."""
        self.outcome("E5 value", 1, "changed Engine::rpm ")
        lines = self.outcome("E5 multiplicity", 1, "changed Limits::peers ")
        self.assertTrue(any("MultiplicityRange" in line for line in lines), lines)
        self.outcome("E5 rename", 1, "missing Run Core Core.sysml", "added Execute Core Core.sysml")

    def test_e6_reference_resolving_to_another_element(self):
        """TV-054 (TR-21): E6: reference resolving to another element."""
        self.outcome("E6", 1, "changed Gauge::limit ")
        self.outcome("E6 qualified", 0, "moved Gauge Extra Extra.sysml -> Core Core.sysml")

    def test_e7_move_listed_and_equivalent(self):
        """TV-055 (TR-21): E7: move listed and equivalent."""
        lines = self.outcome("E7", 0, "moved Run Core Core.sysml -> Ops sub/Ops.sysml",
                             "moved Ticket Core Core.sysml -> Ops sub/Ops.sysml", "pair Core.sysml -> sub/Ops.sysml: 2")
        self.assertEqual(len([line for line in lines if line.startswith("moved ")]), 2, lines)
        self.outcome("E7 citation", 1, "changed Size doc ")
        self.outcome("E7 note", 1, 'missing note "Keep the core small." Core.sysml')

    def test_e8_citations_outside_the_model(self):
        """TV-056 (TR-21): E8: citations outside the model."""
        self.outcome("E8 a", 1, "stale-by-change server/main.rs:1 Core::Run")
        lines = self.outcome("E8 a updated", 0, "unresolved server/main.rs:2 Core::Nothing")
        self.assertFalse(any(line.startswith("stale-by-change") for line in lines), lines)
        self.outcome("E8 b", 1, f"stale-by-change {SUITE_FILE}:1 docs/sysml/Extra.sysml")
        self.outcome("E8 b updated", 0)
        self.outcome("E8 b old root", 1, "stale-by-change .harness/suites.yaml:1 docs/sysml/Extra.sysml")
        lines = self.outcome("E8 d", 0)
        self.assertFalse(any("Core::Run" in line for line in lines), lines)
        for name in ("E8 a", "E8 a updated", "E8 b", "E8 b updated", "E8 b old root", "E8 d"):
            self.assertNoExemption(name)

    def assertNoExemption(self, name: str, path: str = ""):
        """No exempt line of `path` (any file: "") and no exempt entry in the summary."""
        lines = self.results[name][1]
        self.assertFalse([line for line in lines if line.startswith("exempt " + path)], lines)
        self.assertNotIn("; exempt:", lines[-1])

    def test_e15d_fixture_reader_exempts_only_its_declared_package(self):
        """TV-057 (TR-21): E15 d: a fixture reader's citations of its own package are exempt, of another package not."""
        lines = self.outcome("E15 d", 1, f"exempt {FIXTURE_PROBE}:2 Core::Limits (fixture)",
                             f"stale-by-change {FIXTURE_PROBE}:3 Extra::Limits")
        self.assertNotIn(f"stale-by-change {FIXTURE_PROBE}:2 Core::Limits", lines)
        self.assertTrue(lines[-1].endswith(f"; exempt: {FIXTURE_PROBE} 1"), lines)

    def test_e15e_other_files_keep_p6(self):
        """TV-058 (TR-21): E15 e: a file outside tools/sysml/tests/, or one declaring no package, keeps P6."""
        self.outcome("E15 e", 1, "stale-by-change tests/probe.cjs:2 Core::Run", f"stale-by-change {PLAIN_PROBE}:1 Core::Run")
        self.assertNoExemption("E15 e")

    def assertNoStale(self, name: str):
        """The case exits 0 with no stale-by-change line."""
        lines = self.outcome(name, 0)
        self.assertFalse([line for line in lines if line.startswith("stale-by-change")], lines)
        return lines

    def test_l1_javascript_template_prefix(self):
        """TV-203 (TR-21): L1: a JavaScript template prefix joined to a literal cites the moved element."""
        self.outcome("L1", 1, "stale-by-change tests/lookup.cjs:2 Core::Run")

    def test_l2_rust_format_prefix(self):
        """TV-204 (TR-21): L2: a Rust format prefix joined to a literal, below server/tests/ and in a *_tests.rs module."""
        self.outcome("L2 tests", 1, "stale-by-change server/tests/lookup.rs:2 Core::Run")
        self.outcome("L2 module", 1, "stale-by-change server/src/lookup_tests.rs:2 Core::Run")

    def test_l3_python_prefix_and_joined_string(self):
        """TV-205 (TR-21): L3: a Python f-string prefix and a prefix ending its string, each joined to a literal."""
        self.outcome("L3 format", 1, "stale-by-change tools/probe_lookup.py:2 Core::Run")
        self.outcome("L3 joined", 1, "stale-by-change tools/probe_joined.py:2 Core::Run")

    def test_l4_deeper_prefix_and_relative_name(self):
        """TV-206 (TR-21): L4: a deeper prefix and a relative qualified name give the composed line."""
        self.outcome("L4 prefix", 1, "stale-by-change tests/lookup.cjs:1 Core::Limits",
                     "stale-by-change tests/lookup.cjs:2 Core::Limits::bufferBytes")
        self.outcome("L4 relative", 1, "stale-by-change tests/lookup.cjs:2 Core::Limits::bufferBytes")

    def test_l5_declared_not_imported(self):
        """TV-207 (TR-21): L5: a lookup name is judged by declaration, a comment by resolution."""
        for name, line in (("L5 composed", "stale-by-change tests/lookup.cjs:2 Core::Run"),
                           ("L5 whole", "stale-by-change tests/lookup_whole.cjs:1 Core::Run")):
            with self.subTest(name):
                lines = self.outcome(name, 1, line)
                self.assertFalse([found for found in lines if found.startswith("stale-by-change server/main.rs")], lines)

    def test_n1_updated_reader(self):
        """TV-208 (TR-21): N1: readers rewritten to the new package cite nothing stale."""
        self.assertNoStale("N1")

    def test_n2_nothing_declared(self):
        """TV-209 (TR-21): N2: a joined name declared on neither side is no citation."""
        lines = self.assertNoStale("N2")
        self.assertFalse([line for line in lines if "Core::Nothing" in line], lines)

    def test_n3_not_a_prefix(self):
        """TV-210 (TR-21): N3: other text after `::`, a comment and an escaped brace are no prefix."""
        self.assertNoStale("N3")

    def test_n4_not_test_or_tool_code(self):
        """TV-211 (TR-21): N4: the strings of product code hold no lookup prefix."""
        self.assertNoStale("N4")

    def test_n5_fixture_reader(self):
        """TV-212 (TR-21): N5: a lookup of a fixture reader's own package is exempt, of another package not."""
        lines = self.assertNoStale("N5 own")
        self.assertIn(f"exempt {LOOKUP_PROBE}:3 Core::Run (fixture)", lines)
        self.assertTrue(lines[-1].endswith(f"; exempt: {LOOKUP_PROBE} 1"), lines)
        self.outcome("N5 other", 1, f"stale-by-change {LOOKUP_PROBE}:3 Extra::Gauge")
        self.assertNoExemption("N5 other")

    def test_n6_whole_name_not_joined(self):
        """TV-213 (TR-21): N6: a literal that is a whole qualified name is not joined to a prefix."""
        lines = self.outcome("N6", 1)
        self.assertEqual([line for line in lines if line.startswith("stale-by-change")],
                         ["stale-by-change tests/lookup.cjs:2 Core::Run"])
        self.assertFalse([line for line in lines if "Core::Core::Run" in line], lines)

    def test_e9_cannot_compare(self):
        """TV-059 (TR-21): E9: cannot compare."""
        code, _out, err = run("equivalence", "no-such-revision", self.base)
        self.assertEqual(code, 2)
        self.assertIn("unknown revision: no-such-revision", err)
        code, _out, err = run("equivalence", self.base, self.broken)
        self.assertEqual(code, 2)
        self.assertIn("fails the Pilot validation", err)

    def test_e12_each_mutation_is_named(self):
        """TV-060 (TR-21): E12: each mutation is named."""
        expected = {
            "E12 a": ("changed Spare kind",),
            "E12 b": ("changed Engine ",),
            "E12 c": ("changed CommandPort::command ",),
            "E12 d": ("changed Station ",),
            "E12 e": ("changed Station::target ",),
            "E12 f": ("changed Variant::bigEngine ",),
            "E12 g": ("changed system ",),
            "E12 h": ("changed goal1::s ",),
            "E12 i": ("changed system ",),
            "E12 j status": ("changed Engine ",),
            "E12 j module": ("changed Engine ",),
            "E12 k dropped": ('missing package-level Comment "First package note." Core.sysml',),
            "E12 k altered": ('missing package-level Comment "Second package note." Core.sysml',
                              'added package-level Comment "Second package note!" Core.sysml'),
            "E12 l": ("missing package-level ",),
            "E12 m": ("changed Run doc ",),
            "E12 n": ("missing Limits::bufferBytes Extra Extra.sysml", "added Limits::bufferBytes MovedB Moved.sysml"),
        }
        for name, prefixes in expected.items():
            with self.subTest(name):
                self.outcome(name, 1, *prefixes)
        kinds = {
            "E12 b": ("changed Engine ", "declaredShortName"),
            "E12 c": ("changed CommandPort::command ", "direction"),
            "E12 d": ("changed Station ", "Subclassification"),
            "E12 e": ("changed Station::target ", "Subsetting"),
            "E12 f": ("changed Variant::bigEngine ", "Redefinition"),
            "E12 g": ("changed system ", "SatisfyRequirementUsage"),
            "E12 h": ("changed goal1::s ", "FeatureTyping"),
            "E12 i": ("changed system ", "ConnectionUsage"),
            "E12 j status": ("changed Engine ", "MetadataUsage"),
            "E12 j module": ("changed Engine ", "MetadataUsage"),
        }
        for name, (prefix, word) in kinds.items():
            with self.subTest(name):
                self.kind(name, prefix, word)
        self.outcome("E12 n unchanged", 0)

    def test_e12o_values_swapped_between_same_named_owners(self):
        """TV-061 (TR-21): E12 o: values swapped between same named owners."""
        lines = self.outcome("E12 o", 1)
        self.assertTrue(any("Limits" in line for line in lines if not line.startswith(("moved", "pair", "equivalent"))), lines)

    def test_e12s_same_named_owners_pair_by_their_members(self):
        """TV-062 (TR-21): E12 s: same named owners pair by their members."""
        self.outcome("E12 s", 0, "moved Limits Extra Extra.sysml -> Extra A/Extra.sysml")

    def test_e12p_member_moved_between_same_named_owners(self):
        """TV-063 (TR-21): E12 p: member moved between same named owners."""
        self.outcome("E12 p", 1, "changed Limits::peers owner Core.sysml -> Extra.sysml")

    def test_e12q_expose_is_compared(self):
        """TV-064 (TR-21): E12 q: expose is compared."""
        self.kind("E12 q", "changed overview ", "Expose")
        self.kind("E12 q dropped", "changed overview ", "Expose")

    def test_e12r_comment_outside_any_package(self):
        """TV-065 (TR-21): E12 r: comment outside any package."""
        self.outcome("E12 r", 1, 'missing package-level Comment "Shared metadata header." Meta.sysml',
                     'added package-level Comment "Shared metadata header!" Meta.sysml')
        self.outcome("E12 r dropped", 1, 'missing package-level Comment "Shared metadata header." Meta.sysml')

    def test_e13_equal_same_named_elements_pair_in_their_package(self):
        """TV-066 (TR-21): E13: equal same named elements pair in their package."""
        lines = self.outcome("E13", 0, "moved Mode A A.sysml -> A Z/A.sysml")
        self.assertFalse(any(line.startswith("moved ") and " B " in line for line in lines), lines)

    def test_e14_changed_element_leaves_its_equal_namesake_paired(self):
        """TV-067 (TR-21): E14: changed element leaves its equal namesake paired."""
        lines = self.outcome("E14", 1, "missing Mode A A.sysml", "added Mode A Z/A.sysml",
                             "added Mode::ft2 A Z/A.sysml")
        for line in lines:
            if " owner " in line:
                self.assertTrue(line.endswith(" owner A.sysml -> Z/A.sysml"), lines)
        self.assertFalse([line for line in lines if "B.sysml" in line or "FeatureTyping.target" in line], lines)


class IdentityTests(unittest.TestCase):
    def test_e10a_one_identity_of_each_status(self):
        """TV-068 (TR-21): E10 a: one identity of each status."""
        base = """package R {
    requirement <'FR-001'> 'Kept' { doc /* unchanged */ }
    requirement <'CL-001-01'> 'Moved' { doc /* moved */ }
    requirement <'CL-001-02'> 'Changed' { doc /* changed */ }
    verification <'TC-001-001'> 'Removed' { doc /* removed */ }
}
"""
        head = base.replace("    requirement <'CL-001-01'> 'Moved' { doc /* moved */ }\n", "") \
            .replace("/* changed */", "/* changed! */") \
            .replace("    verification <'TC-001-001'> 'Removed' { doc /* removed */ }\n",
                     "    requirement <'FR-002'> 'Added' { doc /* added */ }\n")
        other = "package R2 {\n    requirement <'CL-001-01'> 'Moved' { doc /* moved */ }\n}\n"
        with tempfile.TemporaryDirectory() as folder:
            repository = Repository(Path(folder))
            old = repository.commit({"docs/sysml/R.sysml": base})
            new = repository.commit({"docs/sysml/R.sysml": head, "docs/sysml/sub/Other.sysml": other})
            with mock.patch.object(tool, "ROOT", repository.root):
                code, out, _err = run("identities", old, new)
        self.assertEqual(code, 0, out)
        self.assertEqual(out.splitlines(), [
            "FR-001 unchanged R.sysml -> R.sysml",
            "FR-002 added - -> R.sysml",
            "CL-001-01 moved R.sysml -> sub/Other.sysml",
            "CL-001-02 changed R.sysml -> R.sysml",
            "TC-001-001 removed R.sysml -> -",
            "5 identities: 1 unchanged, 1 moved, 1 changed, 1 added, 1 removed",
        ])

    @staticmethod
    def moved_case(link: str) -> str:
        """The `identities` line of TC-001-001, moved from R.sysml to web/W.sysml in the commit
        that moves Proto.sysml to station/, its link to Proto.sysml rewritten as `link`."""
        def case(package: str, target: str) -> str:
            return f"package {package} {{\n    verification <'TC-001-001'> 'Protocol' {{ doc /* See [protocol]({target}). */ }}\n}}\n"

        proto, other = "package Proto {\n    part def Station;\n}\n", "package Other {\n    part def Spare;\n}\n"
        with tempfile.TemporaryDirectory() as folder:
            repository = Repository(Path(folder))
            old = repository.commit({"docs/sysml/R.sysml": case("R", "Proto.sysml"),
                                     "docs/sysml/Proto.sysml": proto, "docs/sysml/Other.sysml": other})
            new = repository.commit({"docs/sysml/R.sysml": "package R {\n}\n", "docs/sysml/station/Proto.sysml": proto,
                                     "docs/sysml/Other.sysml": other, "docs/sysml/web/W.sysml": case("W", link)})
            with mock.patch.object(tool, "ROOT", repository.root):
                code, out, _err = run("identities", old, new)
        assert code == 0, out
        return out.splitlines()[0]

    def test_e15_link_following_a_moved_file(self):
        """TV-069 (TR-21): E15: link following a moved file."""
        self.assertEqual(self.moved_case("../station/Proto.sysml"), "TC-001-001 moved R.sysml -> web/W.sysml")

    def test_e15_guard_link_retargeted_to_another_file(self):
        """TV-070 (TR-21): E15: guard link retargeted to another file."""
        self.assertEqual(self.moved_case("../Other.sysml"), "TC-001-001 changed R.sysml -> web/W.sysml")

    def test_e10b_real_revisions_list_the_union(self):
        """TV-071 (TR-21): E10 b: real revisions list the union."""
        code, out, _err = run("identities", "8245ec5f0", "0e4b4c73a")
        self.assertEqual(code, 0, out)
        lines = out.splitlines()
        declared = set()
        for revision in ("8245ec5f0", "0e4b4c73a"):
            listing = subprocess.run(["git", "-C", str(ROOT), "grep", "-h", "-o", "-E",
                                      r"(requirement|verification)( def)? '(FR-[0-9]{3}|CL-[0-9]{3}-[0-9]{2}|TC-[0-9]{3}-[0-9]{3})'",
                                      revision, "--", "docs/sysml"], capture_output=True, text=True, check=True).stdout
            declared.update(re.findall(r"'([^']+)'", listing))
        listed = [line.split()[0] for line in lines[:-1]]
        self.assertEqual(len(listed), len(set(listed)))
        self.assertEqual(set(listed), declared)
        counts = [int(number) for number in re.findall(r"(\d+) [a-z]+", lines[-1].split(":", 1)[1])]
        self.assertEqual(sum(counts), len(listed))
        self.assertTrue(lines[-1].startswith(f"{len(listed)} identities: "), lines[-1])


class RealHistoryTests(unittest.TestCase):
    """E1: the parent of 5da7aab02 against 5da7aab02, which divided Requirements.sysml."""

    def test_e1_divided_requirements_are_equivalent(self):
        """TV-072 (TR-21): E1: divided requirements are equivalent."""
        status = subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain"], capture_output=True, text=True).stdout
        results, exports = tool.compare_revisions([("5da7aab02^1", "5da7aab02"), ("5da7aab02", "5da7aab02")], CACHE)
        (code, lines), (same, same_lines) = results
        self.assertEqual(code, 0, "\n".join(line for line in lines if not line.startswith(("unresolved", "moved")))[:6000])
        self.assertEqual(same, 0, "\n".join(same_lines)[-3000:])
        self.assertEqual(exports, 2)
        self.assertEqual(subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain"], capture_output=True, text=True).stdout, status)
        code, out, _err = run("identities", "5da7aab02^1", "5da7aab02")
        self.assertEqual(code, 0, out)
        lines = out.splitlines()
        rows = {line.split()[0]: line.split()[1:] for line in lines[:-1]}
        self.assertEqual(len(rows), 522)
        self.assertEqual(sum(1 for identity in rows if identity.startswith("FR-")), 24)
        self.assertEqual(sum(1 for identity in rows if identity.startswith("CL-")), 195)
        self.assertEqual(sum(1 for identity in rows if identity.startswith("TC-")), 303)
        table = {identity: file for file, listed in TABLE.items() for identity in listed.split()}
        self.assertEqual(len(table), 202)
        moved = {identity: row[3] for identity, row in rows.items() if row[0] == "moved"}
        self.assertEqual(moved, table)
        self.assertEqual(sum(1 for row in rows.values() if row[0] == "unchanged"), 320)
        self.assertIn("TC-021-005", moved)
        self.assertIn("TC-021-008", moved)
        self.assertEqual(lines[-1], "522 identities: 320 unchanged, 202 moved, 0 changed, 0 added, 0 removed")


class ReaderRecognitionTests(unittest.TestCase):
    """R-real: the fixture readers of this repository."""

    def test_r_real_readers_of_this_repository(self):
        """TV-073 (TR-21): R-real: the architecture tests' fixture trees are fixture readers of the
        packages they declare; server/src/main.rs reads no model of its own."""
        integrity, oracle = "tools/sysml/tests/test_architecture_integrity.py", "tools/sysml/tests/test_architecture_oracle.py"
        texts = {path: (ROOT / path).read_text(encoding="utf-8") for path in (integrity, oracle, "server/src/main.rs")}
        shared = {"WstxRequirements", "WstxStationLink", "WstxReceiveControl", "WstxCat", "WstxSupervisorPart", "WstxWebPart",
                  "WstxReceivePart", "WstxRadioControlPart", "WstxBrowserClientPart", "WstxProfilePart", "WstxShack",
                  "WstxContext", "WstxModelBindings"}
        self.assertEqual(tool.citation_reader(integrity, texts[integrity]), ("fixture", shared | {
            "WstxStationCommands", "WstxOperatorInteraction", "WstxRadioProperties", "WstxMcpPart", "WstxAudioPart",
            "WstxModesPart", "WstxClockPart", "WstxTransmitPart", "WstxOperatingPart", "WstxRankingPart",
            "WstxAutoPart", "WstxQsoPart", "WstxLogPart", "WstxSpotsPart", "WstxUdpPart", "WstxFlexAdapterPart"}))
        self.assertEqual(tool.citation_reader(oracle, texts[oracle]), ("fixture", shared))
        self.assertIsNone(tool.citation_reader("server/src/main.rs", texts["server/src/main.rs"]))

    def test_r_lookup_readers_of_this_repository(self):
        """TV-214 (TR-21): R-lookup: the composed names of the profile tests are lookup citations that
        resolve on HEAD by declaration, and HEAD against itself has no stale citation."""
        path = "tests/profiles.test.cjs"
        text = subprocess.run(["git", "-C", str(ROOT), "show", f"HEAD:{path}"], capture_output=True, text=True,
                              encoding="utf-8", check=True).stdout
        expected = {}
        for literal, name in (("access('ProfileConfig::displayName')", "WstxProfileAccess::ProfileConfig::displayName"),
                              ("access('ShackConfig::grid')", "WstxProfileAccess::ShackConfig::grid")):
            numbers = [number for number, line in enumerate(text.splitlines(), 1) if literal in line]
            self.assertEqual(len(numbers), 1, literal)
            expected[(path, numbers[0], "joined", name)] = name
        seen, original = [], tool.Side.citations

        def citations(side, tops):
            found = original(side, tops)
            seen.append((side, found))
            return found

        with mock.patch.object(tool.Side, "citations", autospec=True, side_effect=citations):
            (code, lines), = tool.compare_revisions([("HEAD", "HEAD")], CACHE)[0]
        self.assertEqual(len(seen), 1)
        side, found = seen[0]
        for citation, name in expected.items():
            self.assertIn(citation, found)
            self.assertTrue(tool.on_side(side, "joined", name), name)
        self.assertEqual(code, 0, "\n".join(line for line in lines if line.startswith("stale-by-change")))
        self.assertFalse([line for line in lines if line.startswith("stale-by-change")])


class MarkedCommitTests(unittest.TestCase):
    def test_e11_marked_commits_against_their_first_parent(self):
        """TV-074 (TR-21): E11: marked commits against their first parent."""
        with tempfile.TemporaryDirectory() as folder:
            repository = Repository(Path(folder))
            repository.commit(BASE, "base")
            repository.git("checkout", "-q", "-b", "work")
            first = repository.commit(moved(BASE, run=False), "Move Ticket\n\nModel-Move: pure")
            second = repository.commit(moved(BASE), "Move Run\n\nModel-Move: pure")
            unmarked = repository.commit(edit(moved(BASE), CORE_PATH, "attribute def Spare;",
                                              "attribute def Spare { doc /* spare */ }"), "Document Spare")
            with mock.patch.object(tool, "ROOT", repository.root):
                code, out, _err = run("equivalence", "--marked")
                self.assertEqual(code, 0, out)
                lines = out.splitlines()
                self.assertIn(f"checked {first}", lines)
                self.assertIn(f"checked {second}", lines)
                self.assertIn(f"skipped {unmarked} (no Model-Move: pure)", lines)
                self.assertIn("3 exports", lines)
                altering = repository.commit(edit(edit(moved(BASE), CORE_PATH, "attribute def Spare;",
                                                       "attribute def Spare { doc /* spare */ }"),
                                                  CORE_PATH, "The station.", "The station!"),
                                             "Move nothing\n\nModel-Move: pure")
                code, out, _err = run("equivalence", "--marked")
                self.assertEqual(code, 1, out)
                self.assertIn(f"commit {altering}: differences", out.splitlines())
                self.assertIn(f"differences in {altering}", out)
                repository.git("checkout", "-q", "-b", "plain", "main")
                repository.commit(edit(BASE, CORE_PATH, "The station.", "The station!"), "Plain change")
                code, out, _err = run("equivalence", "--marked")
                self.assertEqual(code, 0, out)
                self.assertIn("no marked commit", out.splitlines())


if __name__ == "__main__":
    unittest.main()
