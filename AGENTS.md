# Working in this repository

The main session is the coordinator: load the skill `harness-coordinator` first.

Once per clone: `python3 harness/general/core/tools/install_hooks.py`, and for a new project
`install_hooks.py --mode local|github|both`, which chooses where the gate runs; and in `harness/general`
itself `install_hooks.py --terms-from ../..`, so that a commit there is scanned too. The skills and roles:
`python3 harness/general/core/tools/install_skills.py --project .`.
