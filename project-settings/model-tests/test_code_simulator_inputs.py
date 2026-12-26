"""The entries of the TestSuites on a simulator or on the real IC-7300 name what their test targets are
built from, and every target of their crates with an ignored test is run by one of them.

`cargo metadata` gives the crates and the targets. From the root of each target the test follows the
`mod` lines with their `#[path]`, and takes the files of the `include*!` lines and of the
`rerun-if-changed` lines of a build script. A crate the tested one depends on is compiled without
`cfg(test)`. What a test reads while it runs is not followed. Nothing is compiled.
"""
import copy
import functools
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import unittest

import yaml

import checkout

ROOT = checkout.ROOT
# {suite: (the crate, the test targets its run builds beside those it names)}.
SUITES = {"shack-simulator": ("wsjt-rust-shack", ()), "install-simulator": ("wsjt-rust-shack", ("installed_program",)),
          "shack-ic7300": ("wsjt-rust-shack", ()), "hamlib-simulator": ("wsjt-rust-hamlib", ()),
          "hamlib-ic7300": ("wsjt-rust-hamlib", ())}
# Suites that select less than they are built from: a run of theirs takes the real radio.
SELECTS_LESS = {"hamlib-ic7300", "shack-ic7300"}
# The prefixes of an entry this test can judge; the others name tools and what the tests read.
JUDGED = ("crates/", "docs/", "Cargo.")

TOKEN = re.compile(r"""//[^\n]*|/\*.*?\*/|\br(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'""", re.S)
MOD = re.compile(r"^((?:[ \t]*#\[[^\n]*\][ \t]*\n\s*)*)([ \t]*)(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", re.M)
PATH = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
INCLUDE = re.compile(r"\binclude(?:_bytes|_str)?!")
# The file of an include; after `concat!` the literal is only the start of its path.
INCLUDED = re.compile(r'\binclude(?:_bytes|_str)?!\s*\(\s*(concat!\s*\(\s*)?"([^"]+)"')
RERUN = re.compile(r"cargo::?rerun-if-changed=([^\"\s]+)")
IGNORED = re.compile(r"#\[(?:cfg_attr\([^\]]*,\s*)?ignore\b")


@functools.lru_cache(maxsize=None)
def code(path):
    """The text of a Rust file without its comments."""
    return TOKEN.sub(lambda m: "" if m.group().startswith(("//", "/*")) else m.group(),
                     path.read_text(encoding="utf-8"))


def files_from(start):
    """The files whose path begins with `start`, which may end inside a name."""
    folder = Path(start) if start.endswith("/") else Path(start).parent
    return {p for p in folder.rglob("*") if p.is_file() and p.as_posix().startswith(start)}


def compiled(root, test):
    """The files compiled into the target with the root file `root`; `test`: with `cfg(test)`."""
    found, pending = set(), [(Path(os.path.normpath(root)), True)]
    while pending:
        path, owns_folder = pending.pop()
        if path in found:
            continue
        found.add(path)
        text = code(path)
        for attributes, indent, name in MOD.findall(text):
            if indent:
                raise ValueError(f"{path}: `mod {name};` inside another module is not followed")
            if not test and "cfg(test)" in attributes:
                continue
            if given := PATH.search(attributes):
                pending.append((Path(os.path.normpath(path.parent / given.group(1))), True))
                continue
            folder = path.parent if owns_folder else path.with_suffix("")
            file = folder / f"{name}.rs"
            pending.append((file, False) if file.is_file() else (folder / name / "mod.rs", True))
        includes = INCLUDED.findall(text)
        if len(includes) != len(INCLUDE.findall(text)):
            raise ValueError(f"{path}: an include whose file cannot be read from its line")
        for start_only, literal in includes:
            file = Path(os.path.normpath(path.parent / literal))
            found |= files_from(file.as_posix() + "/" * literal.endswith("/")) if start_only else {file}
    return found


def packages():
    """{name: package} of the workspace, as cargo reads the manifests."""
    out = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT, capture_output=True,
                         check=True).stdout
    return {p["name"]: p for p in json.loads(out)["packages"]}


def targets(package, *kinds):
    return [t for t in package["targets"] if set(kinds) & set(t["kind"])]


def built_with(name, known):
    """The names of the crates of the workspace the tests of the crate are built with, itself included."""
    names, pending = set(), [(name, True)]
    while pending:
        crate, tested = pending.pop()
        if crate in names:
            continue
        names.add(crate)
        pending += [(d["name"], False) for d in known[crate]["dependencies"]
                    if d.get("path") and (tested or d["kind"] != "dev")]
    return names


def inputs(name, tests, known):
    """The files, relative to the checkout, the named test targets of the crate are built from."""
    found = {ROOT / "Cargo.toml", ROOT / "Cargo.lock"}
    for crate in built_with(name, known):
        package = known[crate]
        folder = Path(package["manifest_path"]).parent
        found.add(folder / "Cargo.toml")
        for target in targets(package, "lib", *(["bin"] if crate == name else [])):
            found |= compiled(Path(target["src_path"]), test=False)
        for target in targets(package, "custom-build"):
            script = Path(target["src_path"])
            found |= compiled(script, test=False)
            for read in RERUN.findall(code(script)):
                path = folder / read
                found |= files_from(path.as_posix() + "/") if path.is_dir() else {path}
    for target in targets(known[name], "test"):
        if target["name"] in tests:
            found |= compiled(Path(target["src_path"]), test=True)
    return {p.relative_to(ROOT).as_posix() for p in found}


def named_targets(command):
    words = shlex.split(command)
    return {words[i + 1] for i, word in enumerate(words) if word == "--test"}


def with_ignored(package):
    """The names of the targets of the crate that hold a test with `#[ignore]`."""
    return {t["name"] for t in targets(package, "test", "lib", "bin")
            if any(IGNORED.search(code(p)) for p in compiled(Path(t["src_path"]), test=True) if p.suffix == ".rs")}


def judged_whole(row):
    """The lists of the entry that name all its test targets are built from."""
    return ("paths",) if row["suite"] in SELECTS_LESS else ("paths", "select")


def left_to(suite, rows, ignored):
    """The targets with an ignored test that no other suite of the same crate runs."""
    others = [rows[s] for s, (crate, _) in SUITES.items() if s != suite and crate == SUITES[suite][0]]
    return ignored - {name for row in others for name in named_targets(row["run"])}


def findings(row, built, ignored):
    """What the entry leaves out, names too much, or does not run."""
    found = [f"run leaves out {name}" for name in sorted(ignored - named_targets(row["run"]))]
    of_tests = {p.relative_to(ROOT).as_posix() for p in ROOT.glob("crates/*/tests/**/*") if p.is_file()}
    for key in ("paths", "select"):
        prefixes = tuple(row[key])
        if key in judged_whole(row):
            found += [f"{key} leaves out {p}" for p in sorted(built) if not p.startswith(prefixes)]
        found += [f"{key} covers {p}, which is not compiled" for p in sorted(of_tests - built) if p.startswith(prefixes)]
        found += [f"{key} names {start}, of which nothing is compiled" for start in prefixes
                  if start.startswith(JUDGED) and not any(p.startswith(start) for p in built)]
    return found


class SimulatorInputs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        known = packages()
        rows = {suite: yaml.safe_load((ROOT / "project-settings/suites" / f"{suite}.yaml").read_text(encoding="utf-8"))[0]
                for suite in SUITES}
        cls.judged = {suite: (rows[suite], inputs(crate, named_targets(rows[suite]["run"]) | set(built_too), known),
                              left_to(suite, rows, with_ignored(known[crate])))
                      for suite, (crate, built_too) in SUITES.items()}

    def each(self):
        for row, built, ignored in self.judged.values():
            yield copy.deepcopy(row), built, ignored

    def test_each_entry_names_what_its_test_targets_are_built_from(self):
        for row, built, ignored in self.each():
            with self.subTest(row["suite"]):
                self.assertEqual(findings(row, built, ignored), [])

    def test_a_prefix_left_out_of_an_entry_is_found(self):
        for row, built, ignored in self.each():
            for key in judged_whole(row):
                for start in [p for p in row[key] if p.startswith(JUDGED)]:
                    less = {**row, key: [p for p in row[key] if p != start]}
                    self.assertTrue(any(f.startswith(f"{key} leaves out {start}") for f in findings(less, built, ignored)),
                                    (key, start))

    def test_a_file_of_the_tests_that_is_not_compiled_is_found(self):
        for row, built, ignored in self.each():
            row["select"] = [*row["select"], "crates/ui/tests/"]
            self.assertIn("select covers crates/ui/tests/page/browser.rs, which is not compiled",
                          findings(row, built, ignored))

    def test_a_target_with_an_ignored_test_left_out_of_the_run_is_found(self):
        for row, built, ignored in self.each():
            self.assertTrue(ignored)
            for name in ignored:
                less = {**row, "run": row["run"].replace(f"--test {name}", "")}
                self.assertEqual(findings(less, built, ignored), [f"run leaves out {name}"])

    def test_a_target_another_suite_of_its_crate_runs_is_left_to_that_suite(self):
        rows = {"shack-simulator": {"run": "--test a"}, "install-simulator": {"run": "--test e"},
                "shack-ic7300": {"run": "--test f"},
                "hamlib-simulator": {"run": "--test b"}, "hamlib-ic7300": {"run": "--test c"}}
        ignored = {"a", "b", "c", "d", "e", "f"}
        self.assertEqual(left_to("hamlib-simulator", rows, ignored), {"a", "b", "d", "e", "f"})
        self.assertEqual(left_to("hamlib-ic7300", rows, ignored), {"a", "c", "d", "e", "f"})
        self.assertEqual(left_to("shack-simulator", rows, ignored), {"a", "b", "c", "d"})
        self.assertEqual(left_to("install-simulator", rows, ignored), {"b", "c", "d", "e"})
        self.assertEqual(left_to("shack-ic7300", rows, ignored), {"b", "c", "d", "f"})

    def test_a_dependency_is_followed_without_its_unit_tests(self):
        for _, built, _ in self.each():
            self.assertIn("crates/receive/src/waveform.rs", built)
            self.assertNotIn("crates/receive/src/waveform/tests.rs", built)


if __name__ == "__main__":
    unittest.main()
