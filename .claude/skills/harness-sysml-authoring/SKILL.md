---
name: harness-sysml-authoring
description: The one skill for all work with the SysmlModel and the ProductOntology
  - every role and every dialogue reads them by it, and only the modeller writes by
  it. Use it before anything is said, decided or built from the SysmlModel - what
  it says about a subject, where a fact stands, what a change affects; for every edit
  of a .sysml file or of the ProductOntology, however small - a term, a requirement,
  a rule of a promise, a StateDefinition, a VerificationCase with its CaseLevel, a
  part, connection, value or DisplayPart placed, moved, renamed or removed, what the
  definer decided, a CoderChoice, the BuildStatus; when a word must be decided - two
  words for one thing, one word for two things, status against state, a word the ProductOntology
  does not know, a term another skill (grill-me, triage) cannot rely on; when asked
  where a change fits or how something is written; and for a judgement of SysmlModel
  text. Use readiness-review for an independent judgement of readiness.
---

Read [the canonical sysml-authoring skill](../../../harness/general/core/skills/sysml-authoring/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/sysml-authoring/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=5523526fb67aa1dd5fa85fac7319f2d17e2cf656325b8cdf4bca9b5efa3b6261 -->
<!-- source harness/project/docs/Skills.md#sysml-authoring sha256=cd1b070e0c32d4fbe43b9622c483b879cd59e9c3a0d5563990ee10d09ac31774 -->

## This project

- The SysmlModel stands in `docs/sysml/`, one folder per part (`qso`, `radio`, `rx`, `tx`, ...);
  `needs/Requirements.sysml` holds the FRs, `structure/` the shack, its context and the
  connections, `shared/` the terms, units and marks (`ModelNotes`, `ModelBindings`, `CaseLevel`),
  `data/` only the data files the SysmlModel names. How each thing is written: the skill's
  `references/content.md` and `references/forms.md`.
- A package is `Wstx` plus its file's name; a part's own file adds `Part`. Lines wrap at 100
  characters.
- The names on the wire and in saved files are the SysmlModel's names in snake case: keys of
  the profile's files and of a strategies file, the station link, events, refusal codes, routes,
  MCP. A sentence that states such a name states the SysmlModel's name; there is no second name
  per feature. Where the code differs, the clause is `partial` and an issue asks the code to
  follow: the SysmlModel is the target.
- A difference from WSJT-X that is wanted for its own sake is stated by its requirement in its
  own sentences, and its `@DiffersFromSource` names that requirement. WSJT-X is
  `WstxRequirements::BehaviorBaseline`.
- No word of the work's process in the SysmlModel: no person, issue number, date, "planned" or
  "permission".
- A function that is ordered and not built is defined with `@BuildStatus` `target`; the words are
  `target`, `partial` and `implemented`, and a VerificationCase carries none. A `@NotStated`
  stays only where no decision, no WSJT-X and no code decides a point; it says what is open and
  what holds meanwhile. The SysmlModel binds to the code by `@ImplementedIn`.
- The checks of the SysmlModel are `python tools/sysml.py check` and the cheap contract check
  `traces`, run with the `tools/sysml.py` of the workspace they judge; the JDK and the pilot
  implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

<!-- harness-forwarder-v1 sha256=63fcb8a4bc3310f3bb6f89d2317fafe326d64cd80a83b03aae621e12d87e27b3 -->
