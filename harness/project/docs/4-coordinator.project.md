# 4. The coordinator: this project

- **4.3** The common harness is the submodule `harness/general/`
  (`https://github.com/SensorsIot/harness`, branch `main`) at the pinned commit; the
  ProjectSettings are `harness/project/`. Everything under `harness/` and in `harness_paths` is the harness,
  everything else is product. A HarnessChangeRequest has its issue in `SensorsIot/harness`.
- **4.3** The harness paths are the list `harness_paths` of `harness/project/config.yaml`.
  `tools/sysml.py` and `tools/sysml/` are product paths. The list declares no product path; the gate cannot see
  that, so the HarnessExaminer of a change to the list does. The entry of a new TestSuite for new product coverage
  belongs to the ProductChangeRequest.
- **4.4** The experiment folder is `D:/wstx-tmp/experiments/<issue>/`, never committed. Its
  scripts read the recordings under `.git/migration-data/recordings/`, the logs, the old
  software at `D:/Github/wsjtx-rust-old` and WSJT-X at `D:/Github/wsjtx`;
  one without a RealDevice or a simulator opens no COM port, uses no station client and keys no radio.
- **4.5** No role reads the station data under `%LOCALAPPDATA%/WstxRust/`, the notifier's
  secrets file `~/.harness/wsjtx-rust/secrets.md` or the credential hand-off
  `%LOCALAPPDATA%\WstxMigration\credential-tools\PRIVATE-CREDENTIAL-HANDOFF.md`; their
  readiness is checked without reading a value.
- **4.5** The authority over a ProductChangeRequest is not enforced here, by the principal's decision: one Windows
  user, no branch protection, no required check. AccessHooks, GitHooks and gates guard
  against accidents and shortcuts, not against a deliberate swap. Accounts of their own, sandboxes and
  a deploy authority are not proposed.
