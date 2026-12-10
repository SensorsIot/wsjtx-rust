# 2. The factory: this project

- **2.1** The to-do list is the GitHub issues of `SensorsIot/wsjtx-rust`. The MainBranch is
  `master` on the remote `origin`; the gate compares against `origin/master`.
- **2.3 coder, TestWriter, tester** The factory runs on one Windows PC, HB9BLA (`DESKTOP-HB9BLA`, `192.168.0.37`),
  checkout `D:\Github\wsjtx-rust`: the transceiver, the station, the test inputs and the gate.
  Fortran is never installed on it.
- **2.3 tester, TestWriter** The station is `https://192.168.0.37:18081`, scheduled task `WSTX Rust Station
  HB9BLA`.
- **2.4** There is one install: the Windows release executable built on HB9BLA and installed at
  user level by the scripts under `tools/deploy/`. The installed commit is the header
  `x-wstx-source-commit` of `https://192.168.0.37:18081/`.
- **2.4** Startup: the scheduled task `WSTX Rust Station HB9BLA` starts the station
  (`station-update.ps1` runs it after the install); `tools/deploy/startup.ps1` proves that it has
  started, runs the shipped commit and answers.
- **2.4** GitHub Actions (`windows-rust.yml`) is a manual alternative; pushes trigger nothing,
  and its artifact `wstx-rust-windows-x64` is build evidence only, never installed.
- **2.5** The station task runs at High; the gate at BELOW_NORMAL with unbounded build
  parallelism; the roles at IDLE with `CARGO_BUILD_JOBS` 2.
