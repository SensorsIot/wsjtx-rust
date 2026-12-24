"""The parts of the install tool (project-settings/tools/install.py).

Task: put a commit of the product on this PC, start it and prove it
Used by: module

- `procedure`: the install, the startup command, the way back and the install that was cut off.
- `limits`: the time each step gets. `outcome`: how a run ends.
- `places`: where everything stands. `record`: what the tool keeps of an unfinished install.
- `kept_files`: the operator's files, copied and put back. `adif`: the QSOs of a log file.
- `web`, `program_link`: what is asked of the program. `builder`: its build.
- `windows`: the processes, the Start menu and "Installed apps". `start.ps1` and `uninstall.ps1` stand
  beside the installed program.
- `former_station`: the station before this program, its state and its end. `former_files`,
  `former_strategies`: its files in the form of the program. `take_over`: their values taken over.
"""
