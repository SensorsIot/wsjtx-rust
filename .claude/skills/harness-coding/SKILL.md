---
name: harness-coding
description: The coder's way from a ready ProductChangeRequest to a candidate that
  can be handed back - reading the issue and the SysmlModel, sorting what they leave
  open (your own choice, a question for the modeller, the definer, the principal or
  the coordinator), giving the TestWriter an entry point and the CodeSeams his TestFakes
  fill, building with the least code, looping until the checks pass without touching
  a test, and the CoderOutput. Use it whenever a ProductChangeRequest is built or
  repaired, such as "build this issue", "implement CL-...", "the test fails, fix the
  code", "the review sent it back", deciding whether something the SysmlModel does
  not say is yours to decide, deciding what to do with a test you think is wrong,
  and writing the CoderOutput of a ProductChangeRequest. Use it even when the request
  only says "make it work".
---

Read [the canonical coding skill](../../../harness/general/core/skills/coding/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/coding/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=86e041ab7c1c9bae920912a78cef205bc9b7cef6fa84a5ee26ed2cc8095e9c4b -->
<!-- source harness/project/docs/Skills.md#coding sha256=553987abc6210b49b6892328d303f46ea6e33fc3e576410a166d043846098e5c -->

## This project

- The product is built from the SysmlModel. WSJT-X in the release the SysmlModel names
  (`D:/Github/wsjtx`) is a source: read and cited, never built on. The old software is none for
  the coder: neither `D:/Github/wsjtx-rust-old`, nor the tag `old-software`, nor its folders
  `server/` and `client/` in the history of git. The hook refuses the plain forms only; the
  history of the new code stays open to read.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.
- The crates that need `unsafe`: `wstx-shacktime` (`crates/shacktime/`), only to read Windows'
  performance counter and its frequency (`QueryPerformanceCounter`,
  `QueryPerformanceFrequency`) for the PC's monotonic time (`PCTimePort::monotonicMs`).

<!-- harness-forwarder-v1 sha256=7927d7a7578974231828d2208d46867b5339cd8b9d2f53e5da0b9fb89da505b2 -->
