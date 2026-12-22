"""TR-01: the model is the one functional authority; a model file names no FSD and links no
missing document. Isolated fixtures in a temporary folder; every message is written by hand
from the rule."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("authority_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

REQUIREMENTS = "package WstxRequirements {\n}\n"


class AuthorityTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.models = self.root / "docs/sysml"
        self.fsd = self.root / "docs/WSTX Rust FSD.md"

    def write(self, key: str, text: str) -> None:
        path = self.models / key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_model_files_and_no_fsd_make_sysml_the_authority(self):
        """TV-035 (TR-01): a model file below `docs/sysml` and no FSD make the model the authority."""
        self.write("needs/Requirements.sysml", REQUIREMENTS)
        self.assertEqual(tool.authority(self.models, self.fsd), "sysml")

    def test_each_fault_of_the_authority_is_refused(self):
        """TV-036 (TR-01): no model folder, a folder without model file, and an FSD beside the
        model are each refused with their message."""
        with self.assertRaisesRegex(ValueError, "^No functional authority: no model file below "):
            tool.authority(self.models, self.fsd)
        self.write("modes/Protocol.md", "# Protocol\n")
        with self.assertRaisesRegex(ValueError, "^No functional authority: no model file below "):
            tool.authority(self.models, self.fsd)
        self.write("needs/Requirements.sysml", REQUIREMENTS)
        self.fsd.write_text("# FSD\n", encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "^Two functional authorities: the SysML model and an active FSD$"):
            tool.authority(self.models, self.fsd)

    def test_model_file_naming_the_fsd_is_refused(self):
        """TV-037 (TR-01): a model file that names the FSD as a source is refused with its key."""
        for text in ("doc /* See WSTX Rust FSD. */", "doc /* Canonical FSD wins. */", "doc /* FSD chapter 4 */"):
            with self.subTest(text=text):
                self.write("clock/Clock.sysml", "package WsjtRustClockPart {\n    " + text + "\n}\n")
                with self.assertRaisesRegex(ValueError, "^Canonical model retains a retired FSD dependency: clock/Clock.sysml$"):
                    tool.canonical_catalog(self.models, self.root)

    def test_dangling_documentation_link_is_refused(self):
        """TV-254 (TR-01): a Markdown link of a model file to a missing file is refused; one to an
        existing file or a web page stands."""
        self.write("modes/Protocol.md", "# Protocol\n")
        self.write("modes/Modes.sysml", "package WsjtRustModes {\n    doc /* [protocol](Protocol.md) "
                                        "[web](https://example.org/a) */\n}\n")
        self.assertEqual(tool.canonical_catalog(self.models, self.root), {})
        self.write("modes/Modes.sysml", "package WsjtRustModes {\n    doc /* [protocol](Missing.md) */\n}\n")
        with self.assertRaisesRegex(ValueError, "^Dangling model documentation link: modes/Modes.sysml: Missing.md$"):
            tool.canonical_catalog(self.models, self.root)


if __name__ == "__main__":
    unittest.main()
