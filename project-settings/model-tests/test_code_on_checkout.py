"""The model tool's rules on this checkout's own code that `traces` does not check: the list of the
test hooks and the inventory of the tests at HEAD. They run with every change of the code
(TestSuite source-model-traces).
"""
import contextlib
import io
from pathlib import Path
import tempfile
import unittest

import checkout

tool = checkout.load("code_checkout_tool")


class CodeRuleTests(unittest.TestCase):
    def test_tv189_tests_head(self):
        """TV-189 (TR-23): `tests HEAD` lists one `rust` line per test attribute of the source roots
        and `node` lines of every `tests/*.test.cjs`, none for a product without tests."""
        code, lines, errors = checkout.run("tests", "HEAD")
        self.assertEqual(code, 0, errors[-3000:] + "\n".join(lines[-20:]))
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

    def test_tv253_test_hooks_match_the_list(self):
        """TV-253 (TR-24): `test-hooks` on the checkout passes."""
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(tool.main(["test-hooks"]), 0, output.getvalue())


if __name__ == "__main__":
    unittest.main()
