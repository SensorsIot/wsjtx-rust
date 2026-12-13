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

<!-- canonical-source-sha256=164df07eb15780f518f1ea53852c2f2c837dfb391f1b03d54c3ec7f892ae6b43 -->
<!-- source harness/project/docs/Skills.md#coding sha256=6b96dc45a38458afe199e3f9c158d1fb06c033147f3236137fb84a502769e3f6 -->

## This project

- The product has no code yet; it is built anew from the SysmlModel. The old software (the tag
  `old-software`, read-only at `D:/Github/wsjtx-rust-old`) and WSJT-X in the release the SysmlModel
  names (`D:/Github/wsjtx`) are sources: read and cited, never built on.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=2cdac234eba3c3f037bad6000c91b27aa028555824d4e9e6c81dcda539676f3c -->
