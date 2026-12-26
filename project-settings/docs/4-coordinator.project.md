# 4. The coordinator: this product

- **4.3** A HarnessChangeRequest has its issue in `SensorsIot/harness`. The ProductSpecificHarness in this
  repository is `project-settings/` and the list `harness_paths` of its `config.yaml`; everything else is
  product. The list declares no product path; the gate cannot see that, so the list changes on the principal's
  word only.
- **4.4** The experiment folder is `machine:scratch/experiments/<issue>/`, never committed. Its
  scripts read the recordings under `.git/migration-data/recordings/`, the logs, the old
  software at `../wsjtx-rust-old` and WSJT-X at `../wsjtx`;
  one without a RealDevice or a simulator opens no COM port, uses no station client and keys no radio.
- **4.5** The planner may read the station data under `%LOCALAPPDATA%/WstxRust/` and
  `%LOCALAPPDATA%/wsjt-rust/` and changes nothing there; no secret in it is printed and nothing private
  leaves the PC. No other role reads it. No role reads the notifier's
  secrets file `~/.harness/wsjtx-rust/secrets.md` or the credential hand-off
  `%LOCALAPPDATA%\WstxMigration\credential-tools\PRIVATE-CREDENTIAL-HANDOFF.md`; their
  readiness is checked without reading a value.
- **4.5** No recursive search goes over a whole drive, the user's folder or `D:\Dropbox`: Dropbox would
  load files that are only online. A search names its folder.
- **4.5** The product is built for Windows only for now; no work goes into Linux. A failure nobody meets in
  normal operation, such as a cable pulled during a QSO, gets no ProductChangeRequest.
- **4.5** What the principal adds to an issue goes into its body, as the present state, not into a comment.
  A change of the harness is called by the number in its title, 10000 plus the number of its issue; a bare `#N` is
  one of the product.
- **4.5** The authority over a ProductChangeRequest is not enforced here, by the principal's decision: one Windows
  user, no branch protection, no required check. AccessHooks, GitHooks and gates guard
  against accidents and shortcuts, not against a deliberate swap. Accounts of their own, sandboxes and
  a deploy authority are not proposed.
