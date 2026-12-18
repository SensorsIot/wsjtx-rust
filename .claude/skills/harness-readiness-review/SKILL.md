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

<!-- canonical-source-sha256=b286be4959969248d36c4b3ce72635af79124398337551be61b0dde763bc07b6 -->
<!-- source harness/project/docs/Skills.md#readiness-review sha256=9d751e0b86b0edd914594816aab23409b632f7b7161fe84a3990afacd0c8e059 -->

## This project

- In a part of the first version the checker reads the part's ModuleAPI as the list of what a
  caller sends and receives, and judges the ModelSlice against it: a call or value the
  ModelSlice leaves unsaid is a finding. He does not judge the code.

<!-- harness-forwarder-v1 sha256=64d7b93e4009c1f17d6749d5fdccc4610e6d65f7f172e78a91cd217ce5533c79 -->
