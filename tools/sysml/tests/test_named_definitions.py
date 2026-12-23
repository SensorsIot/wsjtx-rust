"""TR-26: a definition that no other element of the model names is dead; a definition that
specializes another is named through its supertype; a `metadata def` waits for its first use.

Isolated fixtures in a temporary folder; every fault line is written by hand from the fixture
lines below.
"""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("dead_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

KEY = "modes/ModeProcessing.sysml"
ACCEPTED = """package WsjtRustModeProcessing {
    part functions : ModeFunctions;
    part def ModeFunctions {
        attribute payload : PayloadFields;
        attribute figures : Figures;
    }
    attribute def PayloadFields;
    attribute def FreeTextFields :> PayloadFields;
    attribute def TelemetryFields specializes PayloadFields;
    attribute def Figures {
        doc /* The figures of an OperatingMode. */
    }
    enum def OperatingMode { enum ft8; }
    metadata def Unused;
}
"""


class DeadDefinitionTests(unittest.TestCase):
    def faults(self, text: str) -> list[str]:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / KEY
            path.parent.mkdir(parents=True)
            path.write_text(text, encoding="utf-8")
            return tool.fault_lines(tool.dead_faults(tool.Model(Path(directory))))

    def test_named_definitions_are_accepted(self):
        """TV-261 (TR-26): a definition named as a type or in a doc, the variants that specialize
        a supertype (`:>`, `specializes`) and an unused metadata definition are accepted."""
        self.assertEqual(self.faults(ACCEPTED), [])

    def test_each_dead_definition_is_refused(self):
        """TV-262 (TR-26): a definition named nowhere but in its own declaration, of each kind,
        and one whose only use is removed, are each refused with their line."""
        cases = (
            ("    metadata def Unused;", "    attribute def Spare;", f"definition named nowhere: Spare: {KEY}:14"),
            ("    metadata def Unused;", "    part def Spare;", f"definition named nowhere: Spare: {KEY}:14"),
            ("    metadata def Unused;", "    enum def Spare { enum a; }", f"definition named nowhere: Spare: {KEY}:14"),
            ("The figures of an OperatingMode.", "The figures of a mode.",
             f"definition named nowhere: OperatingMode: {KEY}:13"),
            ("    part functions : ModeFunctions;\n", "", f"definition named nowhere: ModeFunctions: {KEY}:2"),
        )
        for old, new, line in cases:
            with self.subTest(line):
                self.assertIn(old, ACCEPTED)
                self.assertEqual(self.faults(ACCEPTED.replace(old, new, 1)), [line])

    def test_real_model_has_no_dead_definition(self):
        """TV-263 (TR-26): the real model `docs/sysml` holds no dead definition."""
        self.assertEqual(tool.fault_lines(tool.dead_faults(tool.Model(tool.MODELS))), [])


if __name__ == "__main__":
    unittest.main()
