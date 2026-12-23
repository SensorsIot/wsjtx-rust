"""TR-09 in the marks form: the inventory starts at the one concrete part definition that no part
usage types, `oracle` writes it and the comparison passes; the fixed rules refuse none, two, or a
view that adds a part.

The fixture of `test_marks_form` is validated once per model state by the real pinned Pilot, in a
bounded pool; the commands then judge the recorded inventories. Every expected line is written
by hand from the fixture text.
"""
from concurrent.futures import ThreadPoolExecutor
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

from test_marks_form import MARKS_MODEL, SHACK_KEY, edited, write

TOOL = Path(__file__).resolve().parents[2] / "sysml.py"
spec = importlib.util.spec_from_file_location("marks_root_tool", TOOL)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

CACHE = Path.home() / ".cache/wsjtx-rust/sysml-tools"
WORKERS = 2
END = "    part def Radio;\n"
STATES = {
    "base": MARKS_MODEL,
    "abstract and connection": edited(SHACK_KEY, END, END + "    abstract part def Thing;\n"
                                      "    connection def SpareLink { end radio : Radio; end reporter : Reporter; }\n"),
    "none": edited(SHACK_KEY, END, END + "    part environment : ShackEnvironment;\n"),
    "two": edited(SHACK_KEY, END, END + "    part def Antenna;\n"),
    "view part": edited(SHACK_KEY, END, END + "    view picture : StandardViewDefinitions::InterconnectionView {\n"
                                              "        part invented : Radio;\n    }\n"),
}
ROOT = "ShackEnvironment"
PARTS = {
    "ShackEnvironment.shack": "WsjtRustShack::Shack",
    "ShackEnvironment.radio": "WsjtRustShack::Radio",
    "ShackEnvironment.reporter": "WsjtRustShack::Reporter",
    "ShackEnvironment.shack.clock": "WsjtRustClock::Clock",
    "ShackEnvironment.shack.controller": "WsjtRustClock::Controller",
    "ShackEnvironment.shack.controller.ticker": "WsjtRustClock::Ticker",
    "ShackEnvironment.shack.controller.spare": "WsjtRustClock::Spare",
}
CONNECTIONS = {
    "ShackEnvironment": [["shack.clock", "reporter"], ["shack.controller", "radio"]],
    "ShackEnvironment.shack": [["clock", "controller"]],
}


def validate_state(model):
    with tempfile.TemporaryDirectory() as directory:
        for key, text in model.items():
            write(Path(directory) / "docs/sysml" / key, text)
        _keys, paths = tool.model_keys(Path(directory) / "docs/sysml")
        return tool.validate(paths, CACHE, inventory=True, definition_root=True)


class MarksRootTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with ThreadPoolExecutor(max_workers=WORKERS) as pool:
            futures = {state: pool.submit(validate_state, model) for state, model in STATES.items()}
            cls.results = {state: future.result() for state, future in futures.items()}

    def inventory(self, state):
        result = self.results[state]
        diagnostics = "\n".join(line for line in result.stdout.splitlines() if not line.startswith(("Reading ", "AST\t")))
        self.assertEqual(result.returncode, 0, diagnostics + result.stderr[-3000:])
        self.assertIn("syntax/name/semantic validation passed", result.stdout)
        return result

    def test_tv288_root_definition_oracle_and_comparison(self):
        """TV-288 (TR-09): the inventory of the marks form starts at the one concrete part
        definition that no part usage types; `oracle` writes its parts and connections with that
        root and the comparison passes; an abstract part definition and an unused connection
        definition are no root."""
        records = tool.inventory_records(self.inventory("base").stdout)
        self.assertEqual(records["ROOTPART"], [["WsjtRustShack::ShackEnvironment"]])
        paths = [row[0] for kind in ("PART", "REF", "PORT", "ITEM", "EDGE") for row in records.get(kind, [])]
        self.assertEqual([path for path in paths if path != ROOT and not path.startswith(ROOT + ".")], [])
        tool.fixed_rules(records, form=tool.MARKS_FORM)
        tool.fixed_rules(tool.inventory_records(self.inventory("abstract and connection").stdout), form=tool.MARKS_FORM)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for key, text in MARKS_MODEL.items():
                write(root / "docs/sysml" / key, text)
            oracle = root / "tools/sysml/architecture-oracle.json"
            oracle.parent.mkdir(parents=True)
            output, errors = io.StringIO(), io.StringIO()
            with mock.patch.object(tool, "MODELS", root / "docs/sysml"), mock.patch.object(tool, "FSD", root / "docs/FSD.md"), \
                    mock.patch.object(tool, "ORACLE", oracle), \
                    mock.patch.object(tool, "validate", return_value=self.results["base"]) as validate, \
                    contextlib.redirect_stdout(output), contextlib.redirect_stderr(errors):
                code = tool.main(["oracle"])
            self.assertEqual(code, 0, errors.getvalue())
            self.assertTrue(validate.call_args.kwargs["definition_root"])
            self.assertEqual(output.getvalue().splitlines()[-1], "Architecture oracle written: 7 parts, 0 references, "
                                                                 "0 contracts, 0 ports, 3 connections, 0 bindings")
            written = json.loads(oracle.read_text(encoding="utf-8"))
            self.assertEqual(written["root"], "WsjtRustShack::ShackEnvironment")
            self.assertEqual({path: entry["type"] for path, entry in written["parts"].items()}, PARTS)
            self.assertEqual(written["connections"], CONNECTIONS)
            self.assertEqual(tool.architecture_integrity(self.results["base"].stdout, oracle, tool.MARKS_FORM),
                             {"parts": 8, "references": 0, "ports": 0, "connections": 3})

    def test_tv289_fixed_rules_on_the_root_definition(self):
        """TV-289 (TR-09): the fixed rules of the marks form refuse no root part definition, two,
        and a view that adds a part."""
        refusals = {"none": "Architecture integrity: expected one root part definition, found 0",
                    "two": "Architecture integrity: expected one root part definition, found 2: "
                           "WsjtRustShack::Antenna, WsjtRustShack::ShackEnvironment",
                    "view part": "Architecture integrity: views may expose, not create runtime parts/connections"}
        for state, message in refusals.items():
            with self.subTest(state):
                with self.assertRaises(ValueError) as refused:
                    tool.fixed_rules(tool.inventory_records(self.inventory(state).stdout), form=tool.MARKS_FORM)
                self.assertEqual(str(refused.exception), message)

    def test_tv292_one_root_that_is_not_the_oracles(self):
        """TV-292 (TR-09): in the marks form, one root part definition that is not the oracle's root
        is refused with both names, not as a count."""
        records = tool.inventory_records(self.inventory("base").stdout)
        with self.assertRaises(ValueError) as refused:
            tool.fixed_rules(records, "WsjtRustContext::context", tool.MARKS_FORM)
        self.assertEqual(str(refused.exception), "Architecture integrity: root part definition "
                         "WsjtRustShack::ShackEnvironment is not the oracle's root WsjtRustContext::context")
        tool.fixed_rules(records, "WsjtRustShack::ShackEnvironment", tool.MARKS_FORM)


if __name__ == "__main__":
    unittest.main()
