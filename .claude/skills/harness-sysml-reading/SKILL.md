---
name: harness-sysml-reading
description: Read the SysmlModel and the ProductOntology before anything is said,
  decided or built from them, and decide a word, such as two words for one thing,
  one word for two things, status against state, a word the ProductOntology does not
  know, a term another skill (grill-me, triage) cannot rely on. Use it for every question
  to the SysmlModel, when a question it leaves open is sorted, and when a VerificationCase
  and its factors are written, judged or tested. Writing the SysmlModel is sysml-authoring's.
---

Read [the canonical sysml-reading skill](../../../harness/general/core/skills/sysml-reading/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/sysml-reading/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=a8789815db6ef3fa791311f6c14cb0f883773b31e3826e51e0a24ad514dd277f -->
<!-- source harness/project/docs/Skills.md#sysml-reading sha256=1e2c48c46962e6567b8fdd8c5847fd0f0ae8e5b5631f8a68a7095ecf1bad5ad1 -->

## This project

- The SysmlModel stands in `docs/sysml/`, one folder per part and per OutsideThing (`shack`,
  `receive`, `radio`, `operator`, ...); `needs/Needs.sysml` holds the needs and the behaviour
  baseline, `carriers/` the ConnectionCarriers, `shared/Marks.sysml` the marks,
  `shared/Protocol.md` the FT8 and FT4 protocol as WSJT-X does it, with its data in `fixtures/`,
  and `ontology.yaml` the ProductOntology.
- A package is `WsjtRust` plus its folder's name (`WsjtRustShack`); the marks stand in
  `WstxMarks`. A file is named after its part, its requirements file adds `Requirements`.
- The names on the wire and in saved files are the SysmlModel's names in snake case. A sentence
  that states such a name states the SysmlModel's name; there is no second name per feature.
- A difference from WSJT-X that is wanted for its own sake is stated by its requirement in its
  own sentences, and its `@DiffersFromSource` names that requirement. WSJT-X is
  `WsjtRustNeeds::BehaviorBaseline`.
- `@BuildStatus` takes `planned`, `partlyBuilt` or `built`; a VerificationCase carries none. The
  SysmlModel binds to the code by `@ImplementedIn`.
- The checks of the SysmlModel are the model tool's `check` and the cheap contract check `traces`
  (`python harness/general/core/skills/sysml-authoring/scripts/sysml.py`), run in the workspace they
  judge; the JDK and the pilot implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

<!-- harness-forwarder-v1 sha256=91d6fa3bb0441b5bb259940ed491378a73f174d6acb3c2363321d22e633f40fd -->
