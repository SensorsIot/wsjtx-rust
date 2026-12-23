"""TR-27: each model name a code or test file reads through a model-value reader resolves in
the model by the readers' rules; a name built at run time is a note.

Isolated fixtures in a temporary folder; every fault and note is written by hand from the
fixture lines below.
"""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("names_tool", Path(__file__).resolve().parents[2] / "sysml.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

MODEL = """package WsjtRustDemo {
    part def Limits {
        attribute fileBytes = 5;
        attribute 'bind' = "x";
        attribute :>> rateHz = 8;
    }
    enum def Outcome { enum ok; }
}
"""
RUST = """use wsjt_rust_test_tools::model_values;
fn limit(feature: &str) -> u64 {
    let name = format!("WsjtRustDemo::Limits::{feature}");
    model_values::Model::load().number(&name).unwrap();
    0
}
fn pick(mode: &str) -> u64 {
    limit(if mode == "ft8" { "fileBytes" } else { "rateHz" })
}
#[test]
fn reads() {
    let members = model_values::Model::load().enum_members("WsjtRustDemo::Outcome");
    limit("fileBytes");
}
"""
HOLDER = """use wsjt_rust_test_tools::model_values;
fn bound(feature: &str) -> u64 {
    model_values::Model::load().number(&format!("WsjtRustDemo::Limits::{feature}")).unwrap();
    0
}
"""
CALLER = """fn uses() {
    bound("fileBytes");
}
"""
JAVASCRIPT = """const {openModel}=require('../tools/test/node/model-values.cjs');
const limit=feature=>openModel().number(`WsjtRustDemo::Limits::${feature}`);
const access = name => openModel().string(`WsjtRustDemo::${name}`);
test(() => {
  limit('fileBytes');
  access("Limits::'bind'");
  openModel().enumMembers('WsjtRustDemo::Outcome');
});
"""
FILES = {"server/src/demo_tests.rs": RUST, "server/src/holder.rs": HOLDER, "server/src/caller.rs": CALLER,
         "tests/demo.test.cjs": JAVASCRIPT, "tests/other.test.cjs": "const old = 'WsjtRustGone::Outcome';\n"}
RESOLVE = "model name the readers cannot resolve: "


class ModelNameTests(unittest.TestCase):
    def run_rule(self, model: str = MODEL, files: dict = FILES, **changes) -> tuple[list[str], list[str]]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for key, text in {"docs/sysml/Demo.sysml": model, **files}.items():
                (root / key).parent.mkdir(parents=True, exist_ok=True)
                for old, new in changes.get(key, ()):
                    self.assertIn(old, text)
                    text = text.replace(old, new)
                (root / key).write_text(text, encoding="utf-8")
            notes = []
            faults = tool.reader_faults(tool.Model(root / "docs/sysml"), root, notes)
            return tool.fault_lines(faults), tool.fault_lines(notes)

    def test_every_read_form_resolves(self):
        """TV-266 (TR-27): a whole literal, a Rust format prefix joined to each literal its helper
        is passed (an if/else included, a compared literal left out), a helper called only in
        another file, a JavaScript template prefix, a quoted segment and a redefined name all
        resolve; a file without a reader is not read."""
        self.assertEqual(self.run_rule(), ([], []))

    def test_each_unresolved_name_is_listed_in_one_run(self):
        """TV-267 (TR-27): a missing package, a missing element, a missing feature joined through
        a Rust or a JavaScript helper or through a helper of another file, and a name declared
        twice are each refused with file and line; all of one run are listed at once."""
        rust, script = "server/src/demo_tests.rs", "tests/demo.test.cjs"
        cases = (
            ({rust: [('"WsjtRustDemo::Outcome"', '"WsjtRustGone::Outcome"')]},
             [f"{RESOLVE}WsjtRustGone::Outcome (no model file has the package WsjtRustGone): {rust}:12"]),
            ({script: [("'fileBytes'", "'fileSize'")]},
             [f"{RESOLVE}WsjtRustDemo::Limits::fileSize (not declared: WsjtRustDemo::Limits::fileSize): {script}:5"]),
            ({rust: [('"rateHz"', '"rateMs"')]},
             [f"{RESOLVE}WsjtRustDemo::Limits::rateMs (not declared: WsjtRustDemo::Limits::rateMs): {rust}:8"]),
            ({script: [("Limits::'bind'", "Gone::'bind'")]},
             [f"{RESOLVE}WsjtRustDemo::Gone::'bind' (not declared: WsjtRustDemo::Gone): {script}:6"]),
            ({"server/src/caller.rs": [('"fileBytes"', '"nothing"')]},
             [f"{RESOLVE}WsjtRustDemo::Limits::nothing (not declared: WsjtRustDemo::Limits::nothing): server/src/caller.rs:2"]),
            ({rust: [('"WsjtRustDemo::Outcome"', '"WsjtRustGone::Outcome"')], script: [("'fileBytes'", "'fileSize'")]},
             [f"{RESOLVE}WsjtRustGone::Outcome (no model file has the package WsjtRustGone): {rust}:12",
              f"{RESOLVE}WsjtRustDemo::Limits::fileSize (not declared: WsjtRustDemo::Limits::fileSize): {script}:5"]),
        )
        for changes, expected in cases:
            with self.subTest(expected[0]):
                self.assertEqual(self.run_rule(**changes), (expected, []))
        twice = "WsjtRustDemo::Limits::fileBytes (declared twice in one body: WsjtRustDemo::Limits::fileBytes)"
        doubled = MODEL.replace("attribute fileBytes = 5;", "attribute fileBytes = 5;\n        attribute fileBytes = 6;")
        self.assertEqual(self.run_rule(doubled)[0], [f"{RESOLVE}{twice}: server/src/caller.rs:2",
                                                     f"{RESOLVE}{twice}: {rust}:8", f"{RESOLVE}{twice}: {rust}:13",
                                                     f"{RESOLVE}{twice}: {script}:5"])

    def test_tv296_names_below_crates(self):
        """TV-296 (TR-27): a model name a file below `crates/` reads resolves, and a missing one is
        refused with its file and line."""
        crate = "crates/demo/tests/demo.rs"
        files = {crate if key == "server/src/demo_tests.rs" else key: text for key, text in FILES.items()}
        self.assertEqual(self.run_rule(files=files), ([], []))
        self.assertEqual(self.run_rule(files=files, **{crate: [('"WsjtRustDemo::Outcome"', '"WsjtRustGone::Outcome"')]}),
                         ([f"{RESOLVE}WsjtRustGone::Outcome (no model file has the package WsjtRustGone): {crate}:12"], []))

    def test_a_name_built_at_run_time_is_a_note(self):
        """TV-268 (TR-27): a helper passed a variable, a placeholder inside a name and a helper
        nobody calls are notes with file and line, not faults and not hidden."""
        rust = "server/src/demo_tests.rs"
        changes = {rust: [('limit("fileBytes");', 'limit(feature);\n    let x = format!("WsjtRustDemo::{part}::fileBytes");')],
                   "server/src/caller.rs": [('bound("fileBytes");', "")]}
        self.assertEqual(self.run_rule(**changes), ([], [
            f"model name built at run time: WsjtRustDemo::Limits::feature: {rust}:13",
            f"model name built at run time: WsjtRustDemo::{{part}}::fileBytes: {rust}:14",
            "model name built at run time: WsjtRustDemo::Limits:: (no call of bound): server/src/holder.rs:3"]))


if __name__ == "__main__":
    unittest.main()
