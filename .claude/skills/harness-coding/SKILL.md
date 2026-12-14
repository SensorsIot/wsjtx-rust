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

<!-- canonical-source-sha256=bf1636b72930ba5b64770fd9bc7c1faed66f2eaa6e4ec3a2743956f6af3ed992 -->
<!-- source harness/project/docs/Skills.md#coding sha256=533aa1239575fd817bcc36c37e05a9d71bc9ee60c48fe41691056caf66cd251b -->

## This project

- The product has no code; it is built from the SysmlModel. The old software (the tag
  `old-software`, read-only at `D:/Github/wsjtx-rust-old`) and WSJT-X in the release the SysmlModel
  names (`D:/Github/wsjtx`) are sources: read and cited, never built on.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=4b69bae871ef1bf4c02620968c09356d4a11d994630f0319e683c79b7cd7ca75 -->
