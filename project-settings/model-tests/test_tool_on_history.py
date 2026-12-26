"""The model tool on fixed revisions of this checkout's history: `paths` on the last model that
names code, and `identities` and `equivalence` on revisions that moved or divided the model.

The tool is the one of the harness in use, with this checkout's ProductSpecificHarness; the revisions named
here must be in the checkout's history. Nothing is written to the checkout.
"""
import contextlib
import hashlib
import io
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest import mock

import checkout

tool = checkout.load("history_tool")
ROOT = checkout.ROOT
CACHE = tool.CACHE
# The last revision whose model names code and that holds that code.
CODE_REVISION = "05e1a0e3b"
WHOLE_PATH = r"(?<![\w./-])(?:\.\./)*{}(?![\w-]|\.[\w/-])"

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


def run(*argv: str) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = tool.main(["--cache-dir", str(CACHE), *argv])
    return code, out.getvalue(), err.getvalue()


def status() -> str:
    return subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain"], capture_output=True, text=True).stdout


class PathRewriteTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "repo"
        self.models = self.root / tool.FOLDER
        self.list = Path(self.temporary.name) / "renames.txt"

    def run_tool(self, *argv: str) -> tuple[int, str, str]:
        output, errors = io.StringIO(), io.StringIO()
        with mock.patch.object(tool, "ROOT", self.root), mock.patch.object(tool, "MODELS", self.models), \
                mock.patch.object(tool, "FSD", self.root / tool.RETIRED_FILE), \
                mock.patch.object(tool, "validate", side_effect=AssertionError("validator invoked")), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
            code = tool.main(list(argv))
        return code, output.getvalue(), errors.getvalue()

    def outside(self) -> dict:
        return {path.relative_to(self.root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
                for path in self.root.rglob("*") if path.is_file() and not path.is_relative_to(self.models)}

    def test_tv110_a_moved_client_file_is_rewritten_and_traces_keep_their_verdict(self):
        """TV-110 (TR-20): on the model of CODE_REVISION, the last revision whose model names code,
        every path of a moved client file is rewritten, nothing outside the model is written, and
        `traces` gives the verdict it gave before the move; the checkout is not written."""
        tool.extract(CODE_REVISION, self.root, (tool.FOLDER, "client", "server", "tests"))
        texts = [path.read_bytes().decode("utf-8") for path in self.models.rglob("*.sysml")]
        for path in sorted((self.root / "client").rglob("*.js")):
            old = path.relative_to(self.root).as_posix()
            count = sum(len(re.findall(WHOLE_PATH.format(re.escape(old)), text)) for text in texts)
            if count:
                break
        else:
            self.fail("the model names no client file")
        new = "client/moved/" + old.rpartition("/")[2]
        traced = self.run_tool("traces")
        (self.root / new).parent.mkdir(parents=True, exist_ok=True)
        os.replace(self.root / old, self.root / new)
        outside = self.outside()
        self.list.write_bytes(f"{old} -> {new}\n".encode("utf-8"))
        code, output, errors = self.run_tool("paths", str(self.list))
        self.assertEqual((code, errors), (0, ""), output)
        lines = output.splitlines()
        self.assertEqual(len([line for line in lines if line.startswith("rewrote ")]), count)
        self.assertEqual(lines[-1].split(" rewrites in ")[0], f"Path rewrite: {count}")
        self.assertEqual(self.outside(), outside)
        self.assertEqual(self.run_tool("traces"),
                         tuple(part.replace(old, new) if isinstance(part, str) else part for part in traced))
        self.assertFalse((ROOT / new).exists())
        self.assertEqual([path for path in (ROOT / tool.FOLDER).rglob("*.sysml")
                          if new in path.read_bytes().decode("utf-8")], [])


class EquivalenceTests(unittest.TestCase):
    def test_tv071_e10b_real_revisions_list_the_union(self):
        """TV-071 (TR-21): E10 b: `identities` of 8245ec5f0 and 0e4b4c73a lists the union of their
        identities once each."""
        code, out, _err = run("identities", "8245ec5f0", "0e4b4c73a")
        self.assertEqual(code, 0, out)
        lines = out.splitlines()
        declared = set()
        for revision in ("8245ec5f0", "0e4b4c73a"):
            listing = subprocess.run(["git", "-C", str(ROOT), "grep", "-h", "-o", "-E",
                                      r"(requirement|verification)( def)? '(FR-[0-9]{3}|CL-[0-9]{3}-[0-9]{2}|TC-[0-9]{3}-[0-9]{3})'",
                                      revision, "--", tool.FOLDER], capture_output=True, text=True, check=True).stdout
            declared.update(re.findall(r"'([^']+)'", listing))
        listed = [line.split()[0] for line in lines[:-1]]
        self.assertEqual(len(listed), len(set(listed)))
        self.assertEqual(set(listed), declared)
        counts = [int(number) for number in re.findall(r"(\d+) [a-z]+", lines[-1].split(":", 1)[1])]
        self.assertEqual(sum(counts), len(listed))
        self.assertTrue(lines[-1].startswith(f"{len(listed)} identities: "), lines[-1])

    def test_tv072_e1_divided_requirements_are_equivalent(self):
        """TV-072 (TR-21): E1: the parent of 5da7aab02 against 5da7aab02, which divided
        Requirements.sysml, is equivalent, and every identity it moved is listed as moved."""
        before = status()
        results, exports = tool.compare_revisions([("5da7aab02^1", "5da7aab02"), ("5da7aab02", "5da7aab02")], CACHE)
        (code, lines), (same, same_lines) = results
        self.assertEqual(code, 0, "\n".join(line for line in lines if not line.startswith(("unresolved", "moved")))[:6000])
        self.assertEqual(same, 0, "\n".join(same_lines)[-3000:])
        self.assertEqual(exports, 2)
        self.assertEqual(status(), before)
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

    def test_tv214_head_against_itself_has_no_stale_citation(self):
        """TV-214 (TR-21): HEAD against itself reads its citations once and has no stale
        citation."""
        seen, original = [], tool.Side.citations

        def citations(side, tops):
            found = original(side, tops)
            seen.append((side, found))
            return found

        with mock.patch.object(tool.Side, "citations", autospec=True, side_effect=citations):
            (code, lines), = tool.compare_revisions([("HEAD", "HEAD")], CACHE)[0]
        self.assertEqual(len(seen), 1)
        self.assertEqual(code, 0, "\n".join(line for line in lines if line.startswith("stale-by-change")))
        self.assertFalse([line for line in lines if line.startswith("stale-by-change")])


if __name__ == "__main__":
    unittest.main()
