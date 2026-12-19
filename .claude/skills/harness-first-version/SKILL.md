---
name: harness-first-version
description: Build the first version of a product's software from its SysmlModel outside
  the factory, one group of dependent parts at a time. Use it after a talk of model-start,
  when the software of a product is rebuilt from a new SysmlModel, and whenever many
  parts must be built that only work together, such as "build the first version",
  "rebuild the core from the model", "build the next part", "how is part X built".
---

Read [the canonical first-version skill](../../../harness/general/core/skills/first-version/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/first-version/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=0ca1922e37a58880a07f176c47b6eb96ac97cf86af1ae7821f41c73022088df2 -->
<!-- source harness/project/docs/Skills.md#first-version sha256=b3d260d6a44e03d86c899f50598f25138a70d4dfec09f24465fe68792862a253 -->

## This project

- **Step 1.** Once the definer has resolved the open review findings, the coder writes the
  ModuleAPI of step 2 for the ModelSlice. Each readiness round gets the ModuleAPI with the
  ModelSlice (`readiness-review`, this project); what the coder names as unsaid is a finding of
  that round. After a repair that changes a port, an item, a CodeSeam or an observable rule, the
  coder updates the signatures it changes and no other, and names what is newly unsaid.
- **Step 2** begins with the TestWriter's single pass: the ModuleAPI and its omissions are
  settled in step 1. The freeze stays.
- **Step 5.** A CoderChoice the modeller writes after the build goes to the TestWriter, who adds
  its tests before the reviewer judges.

<!-- harness-forwarder-v1 sha256=6be0777285eaee9d024d08587fcc3683d4887f08549fb56b87c54ada39576c14 -->
