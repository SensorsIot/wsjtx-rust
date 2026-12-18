---
name: harness-rule-sweep
description: The checker's skill. Sweep the SysmlModel, one subject after the other
  from the highest down, for the general rules behind its many rules - cases that
  one rule decides, a rule stated in several places, a part that says what its neighbour
  or a higher subject owns - and give each general rule one owner, a formal form and
  a guard. Use it after a large change of the SysmlModel, at each inspection interval,
  when the principal is asked one case after another of the same subject, and on request,
  such as "are there double rules", "find the general rules", "can this be said more
  simply", "clean up the rules". One DefinerOutput before it is built is readiness-review's.
---

Read [the canonical rule-sweep skill](../../../harness/general/core/skills/rule-sweep/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/rule-sweep/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=31e69ca8b714063ce4e37881e2c90908181ec208fed8bdf2ab6d18b5f4aa1b7e -->
<!-- harness-forwarder-v1 sha256=985c0b3e07bb3e8460f13ba3e21a317f19ee9ca29d7e3fa7a54db59a4bef6122 -->
