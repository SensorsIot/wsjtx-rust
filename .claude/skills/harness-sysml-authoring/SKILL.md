---
name: harness-sysml-authoring
description: The modeller's skill. Write or change textual SysML v2 in the SysmlModel
  so that each fact is stated once, owned by one part and connected by SysmlModel
  relationships. Use this skill for every edit of a .sysml file, however small, such
  as adding or changing a requirement, a rule of a promise, a StateDefinition or a
  VerificationCase with its CaseLevel, writing what the definer decided into the SysmlModel,
  modelling parts, interfaces, data formats or screens, and moving, splitting or cleaning
  SysmlModel text. Also use it when asked where a change fits in the SysmlModel, what
  it affects, how something should be written, or for a judgement of SysmlModel text.
  Use readiness-review instead for an independent judgement of readiness.
---

Read [the canonical sysml-authoring skill](../../../harness/general/core/skills/sysml-authoring/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/sysml-authoring/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=d0d7c6307fa547fe3217d3185fab2a244583457e65458c2e7b421b9175486506 -->
<!-- source harness/project/docs/Skills.md#sysml-authoring sha256=2d7f93aa5f4274f3f3903c4850f08173669fd94ec4bc115df772a46373bb152a -->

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
- A clause that prevents something has a NegativeTest.
- The ProductOntology's file `docs/sysml/ontology.yaml` is written from the SysmlModel:
  `python harness/general/core/skills/domain-modeling/scripts/model_terms.py docs/sysml/*/*.sysml
  --ontology docs/sysml/ontology.yaml`; the TestSuite `product-ontology` fails when it is not.
- The checks of the SysmlModel are `python tools/sysml.py check` and the cheap contract check
  `traces`, run with the `tools/sysml.py` of the workspace they judge; the JDK and the pilot
  implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

<!-- harness-forwarder-v1 sha256=474d3e62aa9dd1861f479799447f9b0b194111ccc7a501f6a0946e470c463759 -->
