# Working in this repository

This product is built with a factory whose rules and programs stand outside this repository:
`https://github.com/SensorsIot/harness`, whose README says how a machine gets them. The project's settings
are in `project-settings/`.

Two sessions are started here, each with `claude --settings harness/settings.json`, which holds the guard that refuses
a command around a gate: the planner, who serves the principal, and the coordinator, who operates the factory. A session
is the planner, unless it is told that it is the coordinator. It runs `python <harness>/source/core/tools/pin.py show`
first and reads its own skill of the two named there.
