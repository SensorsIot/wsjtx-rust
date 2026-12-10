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

<!-- canonical-source-sha256=e323ba686a0a6fdce5b1cc95de5e5484a0be3a44389c987a89276b55745043f7 -->
<!-- harness-forwarder-v1 sha256=f47b6dcd26368d29d1cde6d3958508a0a38fb4b388605493477002e858b2e2f3 -->
