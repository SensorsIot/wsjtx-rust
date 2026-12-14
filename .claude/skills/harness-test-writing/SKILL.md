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

<!-- canonical-source-sha256=65e902ff5823d875f071a1b9e4aedbdfc2940ae6876fb8ee647cbf5d1ed38bec -->
<!-- source harness/project/docs/Skills.md#test-writing sha256=9b289a707bc9204c95f7ed1326e1003ad0ff439c38a80bc6b170b2adb201c9b5 -->

## This project

- The recorded test inputs are in `.git/migration-data/` of the main checkout.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel
  in `paths` and `select`, a TimingTest also in `timing_inputs`.
- No test uses a secret.
- A test of a VerificationCase carries `Proves: <TC>-P`, `-E` or `-N` in a comment on a real
  test that exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A test uses the code's constant of a value of the SysmlModel and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=ce863b3113ad2ec08e5d7ff60335844c7cad814b764e668b2004b67ed8142b57 -->
