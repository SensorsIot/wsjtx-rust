"""The model tool's rules on this checkout's own SysmlModel, code and tests: each passes on HEAD.

The tool is the one of the harness in use, with this checkout's ProjectSettings; the tests read the
checkout and write nothing to it.
"""
from concurrent.futures import ThreadPoolExecutor
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import checkout

tool = checkout.load("checkout_tool")


class CodeProofTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        runs = {"tests HEAD": ("tests", "HEAD"), "traces HEAD": ("traces", "HEAD"), "tests HEAD^": ("tests", "HEAD^"),
                "traces": ("traces",), "check HEAD": ("check", "HEAD")}
        with ThreadPoolExecutor(max_workers=3) as pool:
            futures = {name: pool.submit(checkout.run, *argv) for name, argv in runs.items()}
            cls.results = {name: future.result() for name, future in futures.items()}

    def passed(self, name: str) -> list[str]:
        code, lines, errors = self.results[name]
        self.assertEqual(code, 0, errors[-3000:] + "\n".join(lines[-20:]))
        return lines

    def test_tv189_this_repository(self):
        """TV-189 (TR-23): `tests HEAD` lists one `rust` line per test attribute of the source roots
        and `node` lines of every `tests/*.test.cjs`, none for a product without tests;
        `traces HEAD` lists every FR, CL and TC of the catalog; `tests` passes at HEAD^."""
        lines = self.passed("tests HEAD")
        with tempfile.TemporaryDirectory(prefix="sysml-proof-test-") as folder:
            tree = Path(folder)
            tool.extract("HEAD", tree)
            attributes = sum(len(tool.RUST_TEST_ATTRIBUTE.findall(path.read_text(encoding="utf-8")))
                             for name in tool.SOURCE_BINDING_ROOTS for path in (tree / name).rglob("*.rs"))
            self.assertEqual(len([line for line in lines if line.startswith("rust ")]), attributes)
            for path in sorted((tree / "tests").glob("*.test.cjs")):
                with self.subTest(path.name):
                    titles = tool.node_tests(path.name, path.read_text(encoding="utf-8"))
                    self.assertTrue(titles)
                    self.assertTrue(all("node " + title in lines for title in titles))
            entries = tool.canonical_catalog(tree / tool.FOLDER, tree)
        listing = self.passed("traces HEAD")
        self.assertEqual([line.split(" ", 1)[0] for line in listing],
                         sorted(entries, key=lambda name: (("FR", "CL", "TC").index(name[:2]), name)))
        self.passed("tests HEAD^")

    def test_tv190_traces_without_a_revision(self):
        """TV-190 (TR-23): `traces` without a revision prints its summary line on this repository."""
        self.assertRegex(self.passed("traces")[-1], r"^Canonical source/model trace checks passed: \d+ identities; ")

    def test_tv189_check_head(self):
        """TV-189 (TR-23): `check HEAD` passes on this checkout."""
        self.assertRegex(self.passed("check HEAD")[-1], r"^Model rules passed: \d+ model files\.$")


class ModelRuleTests(unittest.TestCase):
    def test_tv163_traces_uses_every_comment_exception(self):
        """TV-163 (TR-22): `traces` on the checkout passes and every exception entry is used."""
        listed = tool.COMMENT_EXCEPTIONS and tool.ROOT / tool.COMMENT_EXCEPTIONS
        entries = json.loads(listed.read_text(encoding="utf-8")) if listed and listed.is_file() else []
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(tool.main(["traces"]), 0, output.getvalue())
        self.assertIn(f", {len(entries)} comment exceptions used;", output.getvalue())

    def test_tv202_traces_prints_no_duration_line(self):
        """TV-202 (TR-02): `traces` on the checkout's own model starts no Pilot and prints no
        duration line."""
        output, errors = io.StringIO(), io.StringIO()
        unavailable = mock.Mock(side_effect=AssertionError("traces started the Pilot"))
        with mock.patch.object(tool, "tool_paths", unavailable), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
            status = tool.main(["traces"])
        self.assertEqual(status, 0, errors.getvalue())
        self.assertRegex(output.getvalue().splitlines()[-1], r"^Canonical source/model trace checks passed: \d+ identities; ")
        self.assertNotIn("validator:", output.getvalue() + errors.getvalue())
        unavailable.assert_not_called()

    def test_tv253_test_hooks_match_the_list(self):
        """TV-253 (TR-24): `test-hooks` on the checkout passes."""
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(tool.main(["test-hooks"]), 0, output.getvalue())

    def test_tv155_writing(self):
        """TV-155 (TR-18): the checkout's own model meets the writing rules."""
        self.assertEqual(tool.fault_lines(tool.writing_faults(tool.Model(tool.MODELS))), [])

    def test_tv260_links(self):
        """TV-260 (TR-25): the links of the checkout's own model meet the rule in the model's form."""
        form = tool.model_form(tool.MODELS)
        self.assertEqual(tool.fault_lines(tool.link_faults(tool.requirement_links(tool.MODELS), form)), [])

    def test_tv263_no_dead_definition(self):
        """TV-263 (TR-26): the checkout's own model holds no dead definition."""
        self.assertEqual(tool.fault_lines(tool.dead_faults(tool.Model(tool.MODELS))), [])


if __name__ == "__main__":
    unittest.main()
