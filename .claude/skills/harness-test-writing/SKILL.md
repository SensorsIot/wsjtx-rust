---
name: harness-test-writing
description: Derive and write tests from the SysmlModel - those of a VerificationCase
  and those of the inside of a part. Use it whenever tests are written, changed or
  judged, such as "write the tests of TC-...", "which tests does this case need",
  "add a test for this", the coder's tests of the inside of a part, the RealDevice
  details of a test at the TestBay, and deciding whether a test is wrong or one is
  missing.
---

Read [the canonical test-writing skill](../../../harness/general/core/skills/test-writing/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/test-writing/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=f7dd352235b49714935aa581b3f84f9af86e35a380b302921090652ecfc62543 -->
<!-- source harness/project/docs/Skills.md#test-writing sha256=233b86c7ee9afac7b58c71585d88f9224079c17b514c03ed4e933fa8874391f8 -->

## This project

- The recorded test inputs are in `.git/migration-data/` of the main checkout.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel
  in `paths` and `select`, a TimingTest also in `timing_inputs`. A crate's own
  TestSuite has no file: its `Cargo.toml` names the SysmlModel's file as `test_inputs`.
- No test uses a secret.
- The old software is no source for the TestWriter: neither `D:/Github/wsjtx-rust-old`, nor the
  tag `old-software`, nor its folders `server/` and `client/` in the history of git. The hook
  refuses the plain forms only; the history of the new code stays open to read.
- A test of a VerificationCase carries `Proves: <TC>-P`, `-E` or `-N` in a comment on a real
  test that exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A test uses the code's constant of a value of the SysmlModel and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=7867a95e4d4950a01b37e25ff7a1718634031b0abac5c0298a1a7024a6b5fb6e -->
