---
name: harness-test-writing
description: Derive and write tests from the SysmlModel - the PositiveTests, EdgeTests
  and NegativeTests of a VerificationCase, each with the TestTag of its VerificationCase
  and its kind - and the tests of the inside of a part. Use it whenever tests are
  written, changed or judged, such as the TestWriter writing the tests of a VerificationCase
  ("write the tests of TC-..."), "which tests does this case need", deriving tests
  from a StateDefinition, from the rules of a requirement or from its values and limits,
  finding the edges of a promise and the ways to break it, giving tests their TestTags,
  the coder writing the tests of his own code, adding the RealDevice details of a
  test at the TestBay, deciding whether a test is wrong or one is missing, and checking
  that the tests of a VerificationCase are complete. Use it even when the request
  only says "add a test for this".
---

Read [the canonical test-writing skill](../../../harness/general/core/skills/test-writing/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/test-writing/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=3b376f716cd932195632d3b112d5526eabf675dce00f12d828c59bb61afc8198 -->
<!-- source harness/project/docs/Skills.md#test-writing sha256=f1cd7e34aa9a9c9571ba54b918ae30292fcc698a2acdf2248e1d41aaae3b3649 -->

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
- A test uses the code's constant of a value of the SysmlModel and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=e33bd14c6db0ff51a7efeccd2c7811919c646c32510ed8d419151fd181f9d558 -->
