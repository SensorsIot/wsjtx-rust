# 2. The factory: this product

- **2.1** The to-do list is the GitHub issues of `SensorsIot/wsjtx-rust`. The MainBranch is
  `main` on the remote `origin`; the gate compares against `origin/main`.
- **2.3** The factory runs on one Windows PC, HB9BLA: the transceiver, the test inputs and the
  gate. Fortran is never installed on it.
- **2.4** The ShipBay installs a shipped version on this PC with `project-settings/tools/install.py`
  (`factory: install:` in `config.yaml`): it builds the commit, closes the running program in order, puts
  the new version in its place and starts it. The version comes up receiving only, with Auto and CQ off.
  The install waits (exit 3) while a station has Auto on, transmits, tunes, or has a QSO or a message to
  send; while a state cannot be read; and while too little time is left for the way back. An install that
  fails brings back the version before it, or at the first install the former station.
- **2.5** The gate runs at BELOW_NORMAL, the roles at IDLE.
