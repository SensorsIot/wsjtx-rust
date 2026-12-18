---
name: harness-sysml-authoring
description: The modeller's skill for writing the SysmlModel and the ProductOntology,
  and the checker's for judging that writing. Use it for every edit of a .sysml file
  or of the ProductOntology, however small; when asked where a change fits, which
  of several placements to take or how something is written; and for a judgement of
  SysmlModel text. Reading it is sysml-reading's, an independent judgement of readiness
  readiness-review's.
---

Read [the canonical sysml-authoring skill](../../../harness/general/core/skills/sysml-authoring/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/sysml-authoring/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=be67ae4e1573905e2e3a475d03ac6cc22a42061a4cdaa39af57fc2fb4d29f85d -->
<!-- source harness/project/docs/Skills.md#sysml-authoring sha256=66b935b99bf989b8b5de52f845ae4e0447e42f4fa4b90e74501ba7d4428a5cff -->

## This project

- The SysmlModel stands in `docs/sysml/`, one folder per part and per OutsideThing (`shack`,
  `receive`, `radio`, `operator`, ...); `needs/Needs.sysml` holds the needs and the behaviour
  baseline, `carriers/` the ConnectionCarriers, `shared/Marks.sysml` the marks,
  `shared/Protocol.md` the FT8 and FT4 protocol as WSJT-X does it, with its data in `fixtures/`,
  and `ontology.yaml` the ProductOntology. How each thing is written: the skill's
  `references/content.md` and `references/forms.md`.
- A package is `Wstx` plus its folder's name (`WstxShack`, `WstxMarks`); a file is named after
  its part, its requirements file adds `Requirements`.
- The names on the wire and in saved files are the SysmlModel's names in snake case. A sentence
  that states such a name states the SysmlModel's name; there is no second name per feature.
- A difference from WSJT-X that is wanted for its own sake is stated by its requirement in its
  own sentences, and its `@DiffersFromSource` names that requirement. WSJT-X is
  `WstxNeeds::BehaviorBaseline`.
- No word of the work's process in the SysmlModel: no person, issue number, date or
  "permission"; "planned" only as a BuildProgress.
- `@BuildStatus` takes `planned`, `partlyBuilt` or `built`; a VerificationCase carries none. A
  `@NotStated` stays only where no decision and no WSJT-X decide a point; it says what is open
  and what holds meanwhile. The SysmlModel binds to the code by `@ImplementedIn`.
- The checks of the SysmlModel are `python tools/sysml.py check` and the cheap contract check
  `traces`, run with the `tools/sysml.py` of the workspace they judge; the JDK and the pilot
  implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

<!-- harness-forwarder-v1 sha256=44775b1bbe47eb93b86f06efdc066b4ac05ed0865f8b9e8ad9af8ce27632f7ea -->
