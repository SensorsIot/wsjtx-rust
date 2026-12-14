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

<!-- canonical-source-sha256=74f3840430be489aba1ec487715b3920dcae2592821ac3e2c7a09181afa965e7 -->
<!-- source harness/project/docs/Skills.md#test-writing sha256=b7fbcb757993a7c4783d0de76630773faeb20818dc7b57e6939071a7f4cda0ad -->

## This project

- The recorded test inputs are in `.git/migration-data/` of the main checkout.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel
  in `paths` and `select`, a TimingTest also in `timing_inputs`.
- No test uses a secret.
- The old software is no source for the TestWriter: neither `D:/Github/wsjtx-rust-old`, nor the
  tag `old-software`, nor its folders `server/` and `client/` in the history of git. The hook
  refuses the plain forms only; the history of the new code stays open to read.
- A test of a VerificationCase carries `Proves: <TC>-P`, `-E` or `-N` in a comment on a real
  test that exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A test uses the code's constant of a value of the SysmlModel and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=aaa080cadcbbc0d337f96daa1c140d352008f7768d9ffbcb7f441cae92edee86 -->
