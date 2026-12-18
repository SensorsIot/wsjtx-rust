---
name: harness-coding
description: The coder's way from a ready ProductChangeRequest to a candidate and
  its CoderOutput. Use it whenever a ProductChangeRequest is built or repaired, such
  as "build this issue", "implement CL-...", "the test fails, fix the code", "the
  review sent it back", "make it work"; when you decide whether something the SysmlModel
  does not say is yours to decide or what to do with a test you think is wrong; when
  you give the TestWriter an entry point and CodeSeams; and when you write the CoderOutput.
---

Read [the canonical coding skill](../../../harness/general/core/skills/coding/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/coding/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=3c31cbbd5b37fe074418e427c8048811c92c3507fc94b7b1104593072dfa3972 -->
<!-- source harness/project/docs/Skills.md#coding sha256=ab1f05c0d9f70cb4391bbe662767882955d70fcbe95ccbce05a6de32edaac8e5 -->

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
  the model tool compares the two. A test uses the constant and writes no value of the
  SysmlModel again.
- The crates that need `unsafe`: `wstx-shacktime` (`crates/shacktime/`), only to read Windows'
  performance counter and its frequency (`QueryPerformanceCounter`,
  `QueryPerformanceFrequency`) for the PC's monotonic time (`PCTimePort::monotonicMs`).

<!-- harness-forwarder-v1 sha256=ef1aa0adda828b32ee1da2bb9daf5616e5bcd62e4864e15ef1f07f5842b85aa9 -->
