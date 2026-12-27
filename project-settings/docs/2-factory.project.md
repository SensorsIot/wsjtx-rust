# 2. The factory: this product

- **2.1** The to-do list is the GitHub issues of `SensorsIot/wsjtx-rust`. The MainBranch is
  `main` on the remote `origin`; the gate compares against `origin/main`.
- **2.3** The factory and its gate run on the Windows PC `RadioPC`. At the Windows PC `HB9BLA` are the
  transceiver, the TestRuns with a simulator or a RealDevice, the test inputs of these TestRuns, and the
  installed program. Fortran is never installed on either PC.
- **2.4** The ShipBay installs a shipped version at `HB9BLA` with `project-settings/tools/install.py`
  (`factory: install:` in `config.yaml`): it builds the commit, closes the running program in order, puts
  the new version in its place and starts it. The version comes up receiving only, with Auto and CQ off;
  once it has proven itself, Auto goes on again where it was on before.
  The install waits (exit 3) while a station transmits, tunes, or has a QSO or a message to
  send; while a state cannot be read; and while too little time is left for the way back. An install that
  fails brings back the version before it.
- **2.5** The gate runs at BELOW_NORMAL on the PC of the factory and at normal priority where the simulators and the RealDevices are; the roles run at IDLE.
