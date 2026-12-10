---
name: harness-test-writing
description: Derive and write tests from the SysmlModel - the PositiveTests, EdgeTests
  and NegativeTests of a VerificationCase, each with the TestTag of its VerificationCase
  and its kind - and the tests of the inside of a part. Use it whenever tests are
  written, changed or judged, such as the TestWriter writing the tests of a VerificationCase
  ("write the tests of TC-..."), "which tests does this case need", deriving tests
  from a StateDefinition, from the rules of a requirement or from its values and limits,
  finding the edges of a promise and the ways to break it, giving tests their TestTags,
  the coder writing the tests of his own code, adding the equipment details of a test
  at the TestBay, deciding whether a test is wrong or one is missing, and checking
  that the tests of a VerificationCase are complete. Use it even when the request
  only says "add a test for this".
---

Read [the canonical test-writing skill](../../../harness/general/core/skills/test-writing/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/test-writing/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=816750eef2a64eec5766261add9410d7757a8f306b99b2b623e54b1bbd7b8a09 -->
<!-- source harness/project/docs/Skills.md#test-writing sha256=9d4a4dcb1a78d9924b99ff45a755a159147a2e33164178bb7b71d5ffe954fa03 -->

## This project

- The test tools stand in `tools/test/rust/` (crate `wstx-test-tools`),
  `tools/test/node/`, `tools/test/python/` and `tools/test/powershell/`; shared files in
  `tools/test/`; fixture generators and their data in `fixtures/<area>/`.
- The test inputs are in `.git/migration-data/`, named by the `WSTX_*` variables of
  `gate: env`; a push that selects a TestSuite whose inputs are missing is refused. `WSTX_TEST_EXE`
  selects an exact executable for the tests. Screenshots and link reports go to the ignored
  `test-results/`. The WSJT-X vector generator `fixtures/transmit/generate.py` uses reference
  binaries under `C:/WSJT/` only.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel and `Units.sysml` in `paths`
  and `select`, a TimingTest also in `timing_inputs`.
- `WSTX_TEST_EXE` names the build of the same workspace. The FailBeforeChange of a Node test is proven by a
  command that builds first and sets no `WSTX_TEST_EXE`: `bash -c "cargo build --locked --bin wstx-rust &&
  node --test ..."`.
- No test uses a secret.
- A test of a VerificationCase
  carries `// Proves: <TC>-P`, `-E` or `-N` on a real `#[test]` (or Node `test(...)`) that
  exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=f5a8ad92c8e8390ffb933b8b3d3eaa9b9a71597f5a6518c7f00fa811f4fd0140 -->
