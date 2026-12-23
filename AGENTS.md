# Working in this repository

This product is built with a factory whose rules and programs stand outside this repository:
`https://github.com/SensorsIot/harness`, whose README says how a machine gets them. The project's settings
are in `project-settings/`.

The main session is the coordinator. It is started here with `claude --settings harness/settings.json`, which holds
the guard that refuses a command around a gate; a session without it operates no factory. It runs
`python <harness>/source/core/tools/pin.py show` first and reads the skill named there.
