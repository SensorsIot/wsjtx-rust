---
name: harness-readiness-review
description: 'The checker''s skill. Judge before any code is written that a DefinerOutput
  is complete, free of contradictions and buildable without a question, and test a
  SysmlModel by a BlindBuild. Use it for every check of a DefinerOutput, such as "is
  this ready to build", "check the definition of #123", a second round after rework,
  a readiness review of a SysmlModel or a ModelSlice of it, "could someone build from
  this model", and a BlindBuild. Finished changes are conformance-review''s.'
---

Read [the canonical readiness-review skill](../../../harness/general/core/skills/readiness-review/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/readiness-review/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=441449a3d8e4152c349e067bd933449d6b964f92868d8b9b687ff5532b54e96d -->
<!-- source harness/project/docs/Skills.md#readiness-review sha256=9d751e0b86b0edd914594816aab23409b632f7b7161fe84a3990afacd0c8e059 -->

## This project

- In a part of the first version the checker reads the part's ModuleAPI as the list of what a
  caller sends and receives, and judges the ModelSlice against it: a call or value the
  ModelSlice leaves unsaid is a finding. He does not judge the code.

<!-- harness-forwarder-v1 sha256=01a5e542ae67d0a2ec282900940d86999cb9f9a8edb4bbd02d10de4d46e29a1d -->
