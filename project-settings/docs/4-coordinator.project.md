# 4. The coordinator: this project

- **4.3** A HarnessChangeRequest has its issue in `SensorsIot/harness`. The files about the factory in this
  repository are `project-settings/` and the list `harness_paths` of its `config.yaml`; everything else is
  product. The list declares no product path; the gate cannot see that, so the list changes on the principal's
  word only.
- **4.4** The experiment folder is `machine:scratch/experiments/<issue>/`, never committed. Its
  scripts read the recordings under `.git/migration-data/recordings/`, the logs, the old
  software at `../wsjtx-rust-old` and WSJT-X at `../wsjtx`;
  one without a RealDevice or a simulator opens no COM port, uses no station client and keys no radio.
- **4.5** No role reads the station data under `%LOCALAPPDATA%/WstxRust/`, the notifier's
  secrets file `~/.harness/wsjtx-rust/secrets.md` or the credential hand-off
  `%LOCALAPPDATA%\WstxMigration\credential-tools\PRIVATE-CREDENTIAL-HANDOFF.md`; their
  readiness is checked without reading a value.
- **4.5** The authority over a ProductChangeRequest is not enforced here, by the principal's decision: one Windows
  user, no branch protection, no required check. AccessHooks, GitHooks and gates guard
  against accidents and shortcuts, not against a deliberate swap. Accounts of their own, sandboxes and
  a deploy authority are not proposed.
