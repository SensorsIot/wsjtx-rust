---
name: harness-defining
description: 'The definer''s skill. Turn a ProductChangeRequest into a DefinerOutput
  that can be built without a question - the requirements, the VerificationCases and
  the ChangeScope - and have the modeller write it into the SysmlModel. Use it whenever
  a ProductChangeRequest is defined or a DefinerOutput is answered or changed, such
  as "define #123", "what exactly must this do", "which requirements and cases does
  this need", "what is the scope", answering the findings of the checker, a coder''s
  change that came back because a requirement or a VerificationCase is wrong, deciding
  whether a question is the principal''s, and cutting a ProductChangeRequest that
  is too large.'
---

Read [the canonical defining skill](../../../harness/general/core/skills/defining/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/defining/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=4cffe98b041a1097192fc02e4a0df31456642cb599845f924907061e5fd739a7 -->
<!-- source harness/project/docs/Skills.md#defining sha256=d7ddfb1732fdd6695dbec0bbc6af0ee5a9d34173da0ec8df806eb84bad0f7cbe -->

## This project

- How the reference product behaves is read in its source, WSJT-X in the release the SysmlModel names
  (`D:/Github/wsjtx`), and cited.
- Decoding and its timing, and the FT8 and FT4 protocol, copy WSJT-X at that release: a point of
  them is read in its source and is not asked of the principal. The description a coder works from is
  the SysmlModel's `Protocol.md`.
- The principal's decisions on an issue are the comments that begin "Operator" with a date, and those
  the coordinator quotes as his.
- No promise names the IC-7300 as its RealDevice: a candidate cannot run on it (wsjtx-rust#354).
- A browser control that writes to the radio or keys it states what it does before its scripts have
  loaded over the 32 kbit/s link, and after they fail to load.

<!-- harness-forwarder-v1 sha256=7e391cd6d8dba233d97eff309e529fc3c581e3d2f7a904fea0d95dd921472358 -->
