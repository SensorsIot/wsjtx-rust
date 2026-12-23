"""TR-23: `check <rev>`, the model check at a revision. `check` without a revision is TV-113's.

`check` needs the pinned toolchain, so these cases run in the suite that runs `check`. The
fixture is a temporary git repository whose first `main` commit is a small model that
passes `check` (FILES, its oracle written by `oracle`), a Node test and a Rust test; its later
commits rename one target clause's identity in the model, or add a comment line to the clock's
file. The tool runs as a process with the fixture as its repository, in the fixture's folder;
this repository is read only. `check HEAD` on this repository is TV-189's.
"""
from concurrent.futures import ThreadPoolExecutor
import importlib.util
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

TOOL = Path(__file__).resolve().parents[2] / "sysml.py"
ROOT = TOOL.parents[1]
spec = importlib.util.spec_from_file_location("revision_check_tool", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

RUNNER = ("import importlib.util, sys\nfrom pathlib import Path\n"
          "spec = importlib.util.spec_from_file_location('sysml_tool', sys.argv[1])\n"
          "tool = importlib.util.module_from_spec(spec)\nspec.loader.exec_module(tool)\n"
          "root = tool.ROOT = Path(sys.argv[2])\ntool.MODELS, tool.FSD = root / 'docs/sysml', root / 'docs/WSTX Rust FSD.md'\n"
          "tool.ORACLE = root / 'tools/sysml/architecture-oracle.json'\nraise SystemExit(tool.main(sys.argv[3:]))\n")
CLOCK = "docs/sysml/clock/Clock.sysml"
BINDINGS = """package WstxModelBindings {
    private import ScalarValues::*;

    doc /* Shared metadata for the product model: how far an element is built, and the code
         that implements it. */

    enum def ImplementationStatus {
        doc /* How far an element is built. */
        enum target { doc /* Planned, not built. */ }
        enum partial { doc /* Partly built. */ }
        enum implemented { doc /* Built. */ }
    }
    metadata def BuildStatus {
        doc /* The status of the element it marks. */
        attribute build : ImplementationStatus;
    }
    metadata def ImplementedIn {
        doc /* The modules of the code that implement the element it marks, separated by
             semicolons. */
        attribute module : String;
    }
}
"""
FILES = {
    "docs/sysml/shared/ModelBindings.sysml": BINDINGS,
    "docs/sysml/shared/CaseLevel.sysml": """package WstxCaseLevel {
    private import ScalarValues::*;

    metadata def CaseLevel {
        doc /* The test level of a verification case, from 1 to 4. */
        attribute level : Integer;
    }
}
""",
    "docs/sysml/needs/Requirements.sysml": """package WstxRequirements {
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WsjtRustClock::Clock;

    requirement <'FR-001'> 'Time kept' {
        subject clock : Clock;
        doc /* The station MUST keep time. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
}
""",
    "docs/sysml/structure/Context.sysml": """package WsjtRustContext {
    private import WsjtRustClock::Clock;

    part def Shack {
        doc /* The shack with its clock. */
        part clock : Clock;
    }
    part context : Shack;
}
""",
    CLOCK: """package WsjtRustClock {
    private import WstxModelBindings::ImplementationStatus;
    private import WstxModelBindings::BuildStatus;
    private import WstxCaseLevel::CaseLevel;

    part def Clock {
        doc /* The station clock. */
    }
    requirement <'CL-001-01'> 'Station time held' {
        subject clock : Clock;
        doc /* The clock MUST hold station time. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
    requirement <'CL-001-02'> 'Station time corrected' {
        subject clock : Clock;
        doc /* The clock MUST correct its time from the stations heard. */
        @BuildStatus { build = ImplementationStatus::target; }
    }
    verification <'TC-001-001'> 'The correction checked' {
        subject clock : Clock;
        objective { verify 'CL-001-02'; }
        @CaseLevel { level = 2; }
    }
}
""",
    "tests/clock.test.cjs": "test('the clock holds time', () => {});\n",
    "server/src/lib.rs": "#[test]\nfn clock_holds_time() {}\n",
}


def environment(temporary=None) -> dict:
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    if temporary is not None:
        env.update(TMP=str(temporary), TEMP=str(temporary), TMPDIR=str(temporary))
    return env


def run(root: Path, *argv: str, temporary=None) -> tuple[int, list[str], str]:
    """(exit code, stdout lines, stderr with `\\n` line ends) of the tool on the repository `root`."""
    result = subprocess.run([sys.executable, "-c", RUNNER, str(TOOL), str(root), *argv], cwd=root,
                            capture_output=True, env=environment(temporary), timeout=1200)
    return (result.returncode, result.stdout.decode("utf-8", "replace").splitlines(),
            result.stderr.decode("utf-8", "replace").replace("\r\n", "\n"))


def timeless(result: tuple[int, list[str], str]) -> tuple[int, list[str], str]:
    """`result` with the measured seconds of the validator's duration line left out (TR-02)."""
    code, lines, errors = result
    return code, lines, re.sub(r"(?m)^validator: \d+\.\d s ", "validator: <s> s ", errors)


class RevisionCheckTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory(prefix="sysml-check-test-")
        cls.root = root = Path(cls.folder.name) / "repo"
        cls.temporary = Path(cls.folder.name) / "temporary"
        cls.temporary.mkdir()
        for key, text in FILES.items():
            (root / key).parent.mkdir(parents=True, exist_ok=True)
            (root / key).write_bytes(text.encode("utf-8"))
        cls.git("init", "-q", "-b", "main")
        (root / "tools/sysml").mkdir(parents=True)
        cls.oracle = run(root, "oracle")
        cls.commit("a small model")
        entries = tool.canonical_catalog(root / "docs/sysml", root)
        cls.kept = next(identity for identity, entry in sorted(entries.items())
                        if identity.startswith("CL-") and entry["state"] == "target" and not entry["cases"])
        cls.renamed = next(cls.kept[:-2] + str(number) for number in range(90, 100) if cls.kept[:-2] + str(number) not in entries)
        cls.rename(cls.kept, cls.renamed)
        cls.before_drop = cls.commit("rename")
        cls.rename(cls.renamed, cls.kept)
        cls.clean = cls.commit("rename back")
        cls.git("checkout", "-q", "-b", "again")
        cls.rename(cls.kept, cls.renamed)
        cls.again = cls.commit("rename again")
        again = tool.canonical_catalog(root / "docs/sysml", root)[cls.renamed]
        removed = cls.git("log", "-1", "--format=%h", cls.clean)
        cls.reuse = f"Identity declared again: {cls.renamed}, removed on main by {removed}: {again['file']}:{again['line']}"
        cls.git("checkout", "-q", "-b", "fault", "main")
        cls.writing = cls.writing_fault()
        cls.faulty = cls.commit("comment")
        cls.git("checkout", "-q", "main")
        cls.status = cls.git("status", "--porcelain")
        runs = {"clean": (root, "check", cls.clean), "faulty": (root, "check", cls.faulty),
                "again": (root, "check", cls.again), "before drop": (root, "check", cls.before_drop),
                "HEAD": (ROOT, "check", "HEAD")}
        # Two Pilot runs at a time stay inside the validator's time bound.
        with ThreadPoolExecutor(max_workers=2) as pool:
            futures = {name: pool.submit(run, *argv) for name, argv in runs.items()}
            cls.results = {name: future.result() for name, future in futures.items()}
        cls.stashes = cls.git("stash", "list")
        cls.changed = cls.change_working_tree()
        try:
            cls.working_faults = tool.fault_lines(tool.writing_faults(tool.Model(root / "docs/sysml")))
            cls.results["changed clean"] = run(root, "check", cls.clean, temporary=cls.temporary)
            cls.after = (cls.git("status", "--porcelain"), cls.git("stash", "list"),
                         sorted(path.name for path in cls.temporary.iterdir()))
        finally:
            cls.git("checkout", "-q", "--", ".")
            cls.git("clean", "-q", "-f", "--", "tests", "docs/sysml")

    @classmethod
    def change_working_tree(cls) -> str:
        """The working tree changed: a test added to a Node file and one removed from a Rust file,
        a clause's state edited, an untracked test and model file and a writing-rule fault
        added. Returns its status."""
        script = sorted((cls.root / "tests").glob("*.test.cjs"))[0]
        script.write_bytes(script.read_bytes() + b"\ntest('added in the working tree', () => {});\n")
        rust = next(path for path in sorted((cls.root / "server").rglob("*.rs"))
                    if b"#[test]" in path.read_bytes() and b"Proves:" not in path.read_bytes())
        rust.write_bytes(rust.read_bytes().replace(b"#[test]", b"#[allow(dead_code)]", 1))
        clause = cls.root / CLOCK
        clause.write_bytes(clause.read_bytes().replace(b"ImplementationStatus::target", b"ImplementationStatus::partial", 1))
        (cls.root / "tests/untracked.test.cjs").write_bytes(b"test('untracked', () => {});\n")
        (cls.root / "docs/sysml/Untracked.sysml").write_bytes(b"package WsjtRustUntracked {\n}\n")
        cls.working_fault = cls.writing_fault()
        return cls.git("status", "--porcelain")

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    @classmethod
    def git(cls, *args: str) -> str:
        env = environment()
        env.update(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
        return subprocess.run(["git", "-c", "core.autocrlf=false", "-C", str(cls.root), *args], check=True,
                              capture_output=True, text=True, env=env).stdout.strip()

    @classmethod
    def commit(cls, message: str) -> str:
        cls.git("add", "-A")
        cls.git("commit", "-q", "-m", message)
        return cls.git("rev-parse", "HEAD")

    @classmethod
    def rename(cls, old: str, new: str):
        """Every `old` in the model files becomes `new`."""
        for path in (cls.root / "docs/sysml").rglob("*.sysml"):
            text = path.read_bytes().decode("utf-8")
            if old in text:
                path.write_bytes(text.replace(old, new).encode("utf-8"))

    @classmethod
    def writing_fault(cls) -> str:
        """A `//` comment as the last line of the clock's file; its fault line."""
        path = cls.root / CLOCK
        text = path.read_bytes().decode("utf-8")
        newline = "\r\n" if "\r\n" in text else "\n"
        text = text if text.endswith("\n") else text + newline
        path.write_bytes((text + "// a note" + newline).encode("utf-8"))
        return f"comment //: clock/Clock.sysml:{text.count(chr(10)) + 1}"

    def passed(self, result) -> list[str]:
        code, lines, errors = result
        self.assertEqual(code, 0, errors[-3000:] + "\n".join(lines[-20:]))
        self.assertRegex(lines[-1], r"^Model rules passed: \d+ model files\.$")
        return lines

    def refused(self, result, fault: str):
        code, lines, errors = result
        self.assertEqual(code, 2, errors[-3000:])
        self.assertIn(fault, lines)
        self.assertTrue(errors.endswith("SysML check failed: 1 faults\n"), errors[-3000:])
        self.assertFalse(any(line.startswith("Model rules passed") for line in lines))

    def test_tv187_model_check_at_a_revision(self):
        """TV-187 (TR-23): a clean revision passes while the working tree has a writing-rule fault;
        the revision with that fault fails while the working tree is clean; an identity `main`
        dropped and the revision declares again is refused, accepted at a revision before the
        drop."""
        self.assertEqual(self.oracle[0], 0, self.oracle[2][-3000:])
        self.passed(self.results["clean"])
        self.refused(self.results["faulty"], self.writing)
        self.refused(self.results["again"], self.reuse)
        self.passed(self.results["before drop"])
        self.assertEqual(self.passed(self.results["changed clean"]), self.results["clean"][1])
        self.assertIn(self.working_fault, self.working_faults)

    def test_tv181_check_does_not_read_the_working_tree(self):
        """TV-181 (TR-23): `check <rev>` prints the same lines and exit code after a test is added
        and one removed, a clause's state edited and an untracked test and model file added; the
        status, the stash list and the temporary folder are unchanged."""
        self.assertNotEqual(self.changed, self.status)
        self.passed(self.results["clean"])
        self.assertEqual(timeless(self.results["changed clean"]), timeless(self.results["clean"]))
        self.assertEqual(self.after, (self.changed, self.stashes, []))
        self.assertEqual(self.git("status", "--porcelain"), self.status)

    def test_tv189_check_head(self):
        """TV-189 (TR-23): `check HEAD` passes on this repository."""
        self.passed(self.results["HEAD"])


if __name__ == "__main__":
    unittest.main()
