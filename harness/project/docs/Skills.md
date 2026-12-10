# Skills: this project

What this project adds to a skill, one section per skill. A skill is general; whatever holds
for this project only stands here. `empty` means the project adds nothing to that skill.

## coding

- The product is Rust (the server), JavaScript (the browser client and the Node tests)
  and Python (tools).
- A part's Rust code stands in `server/src/<part>/` (`operating` with `ranking/`,
  `auto/`, `qso/`), its browser code in `client/src/<part>/`, new code no part owns in
  `server/src/shared/`, a test file beside its module. Every module belongs to one part by its
  `@ImplementedIn`.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- `unsafe` is allowed only in the crate `wstx-rust`, in `server/src/audio/windows.rs`,
  `server/src/modes/playback/windows.rs`, `server/src/radioControl/windows.rs` and
  `server/src/clock/windows_time.rs`; the library root denies it elsewhere and
  `server/src/main.rs` forbids it.
- The root Cargo workspace holds `server/` and `tools/test/rust/`; Cargo runs from the
  repository root; the `client/` files are embedded at compile time.
- Rust comes through rustup with the Visual Studio C++ Build Tools; the target is
  `x86_64-pc-windows-msvc`, with `rust-toolchain.toml`. clippy and build run with
  `--workspace --locked --all-targets --target x86_64-pc-windows-msvc`, fmt with `--all`, a test by its
  name; the release binary is
  `target/x86_64-pc-windows-msvc/release/wstx-rust.exe`. Browser tests run on Node 24 from the
  repository root.
- Each workspace builds in its own folder, outside every workspace: the environment gives it
  (`CARGO_TARGET_DIR`, `TEMP`, `TMP`, `CARGO_BUILD_JOBS`, `NODE_PATH`), and nobody sets it.
- How the reference product behaves is read in its source, WSJT-X in the release the SysmlModel names
  (`D:/Github/wsjtx`), and cited.
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

## conformance-review

empty

## defining

- How the reference product behaves is read in its source, WSJT-X in the release the SysmlModel names
  (`D:/Github/wsjtx`), and cited.
- Decoding and its timing, and the FT8 and FT4 protocol, copy WSJT-X at that release: a point of
  them is read in its source and is not asked of the principal. The description a coder works from is
  the SysmlModel's `Protocol.md`.
- The principal's decisions on an issue are the comments that begin "Operator" with a date, and those
  the coordinator quotes as his.
- No promise names the IC-7300 as its RealDevice: a candidate cannot run on it (wsjtx-rust#354).
- A browser control that writes to the radio or keys it states what it does before its scripts have
  loaded over the 32 kbit/s link, and after they fail to load.

## diagnose

empty

## documentation

- The UserDocumentation is `README.md`.

## domain-modeling

empty

## equipment-testing

The simulators of this project:

| Equipment | Simulator | Where it is | How it is started | The principal's word in general |
|---|---|---|---|---|
| the radio on CAT | the IC-7300 simulator | the project `IC-7300 simulator`, outside this repository | `tools/test/powershell/emulator.ps1 -Start` | asked for: "simulator for all tests where a real interface is used" |
| the FlexRadio | the Flex simulator | `tools/test/node/flex-emulator.cjs` | by the test that works with it, on the loopback network | asked for: "simulator for all tests where a real interface is used" |
| the stations on the air, in FT4 and FT8 | the FT-8 Band Simulator | the project `FT-8-Simulator`, outside this repository | by the tester, as his own server | asked for: "simulator for all tests where a real interface is used" |

The last column says one of: asked for (every test that uses the real interface at this
connection works with the simulator), allowed (the definer decides for each VerificationCase),
or only where an issue says so. A test that does not use the real interface works with a
TestFake.

- The equipment is the principal's IC-7300 transmitter, later every transceiver of the
  Hamlib list. The product's interface to them has VerificationCases that run on the real transceiver.
  The principal is present while the IC-7300 is used, so he can intervene. No role but the tester
  and the TestWriter needs to know a transceiver exists.
- The IC-7300 is on COM3 with the USB Audio CODEC; the principal runs it on 20 m FT8 (14.074
  MHz USB-D), AGC SLOW. The official WSJT-X 3.3.0-beta4 runs beside it as `WSTX-Comparison`
  (Rig=None, no CAT or PTT).
- The simulator is the band simulator (its manual is
  `D:/Github/FT-8-Simulator/skills/wsjtx-simulator-testing/SKILL.md`; no role changes the simulator projects) plus the
  IC-7300 simulator on the profile `SIM-IC7300`: CAT and PTT on COM4 (the process of the IC-7300 simulator on COM5), its
  own `contacts.adi`, `udp.json` to `127.0.0.1:22370`, `pskr.json` disabled,
  `radio-discovery.json` with `at_start` false. What this needs is checked by the TestSuites, which end
  inconclusive where it is missing. A run on the simulator never touches the principal's profile `ic7300` and its
  logbook. The simulator stands in for three OutsideThings: the radio on CAT (the
  IC-7300 simulator), the sound device (the band simulator gives the receive audio through one
  virtual audio cable to the capture endpoint and takes the transmit audio from the render
  endpoint through a second one) and PSK Reporter (its mock).
- There is one simulator, the EquipmentReservation `simulator`. A TestWriter and the tester hold it only while
  they run VerificationCases; a run of the bench or the IC-7300 simulator outside a TestSuite stands under it
  (`reserve.py run simulator --by <role> -- <command>`). The program of the EquipmentReservations records who held it and
  who waited.
- An open contact on the simulator is never the principal's: who holds its EquipmentReservation aborts it and takes
  the simulator. A stop that a test triggers never aborts a contact at or after RR73 or 73.
- The candidate bench (`tools/test/powershell/candidate-bench.ps1`) starts the
  candidate's own build on a scratch simulator profile at `127.0.0.1`, with the other COM ports
  locked away; `tools/test/node/bench-page.cjs` drives the page headless, and each VerificationCase's page
  is its CaseEvidence. `station-switch.ps1 -To simulator` selects the simulator, `-To back` returns
  to `ic7300` after the IC-7300 simulator stopped; an install also returns it. A remote desktop session
  can remove the VB-Audio endpoints: its audio setting is "do not play".
- Before every keying of the IC-7300 simulator the tester confirms that the active profile is
  `SIM-IC7300`. No simulated contact reaches the real logbook, the principal's logger, Club Log or
  PSK Reporter.
- A new profile and every change of its CAT setup need the principal's receive-only
  confirmation in the browser (Settings, "CAT receive-only confirmation"); until then CAT stays
  closed. No role changes the CAT endpoint during a simulator run.
- A LiveTest sets back band, frequency, mode, strategy, Auto, Hold Tx, Tx/Rx, theme and
  power.
- The IC-7300's DeviceFeedback includes the RF POWER level read back. RF POWER (CI-V
  `14 0A`) is the radio's control from `0000` to `0255`, not watts; the level read back is what
  counts, and CI-V writes only on a difference. On 20 m at -19 dB, `0128` gave Po 34-43 %;
  `0003`, `0013` and `0026` gave 0 to 1 %.
- The principal's consent for the real IC-7300, once it may be used again (wsjtx-rust#354):
  "Transmitting is not a concern: tests transmit at 1 % RF power, except QSO tests." A test
  keys only after `radio-preflight.ps1` has set RF POWER `0003` with read-back, only on 10, 15,
  20 or 40 m, and afterwards puts back the power and every setting it changed. A QSO test keys
  its SWR check at `0128` and its QSO at `0255`.
- The real transceiver is keyed only after the radio preflight (`radio-preflight.ps1`) and under its
  lease, with short test transmissions. `GET /radio` reads `ready` when CAT works. The old power stands in
  `preflight.jsonl` and is put back with `radio-preflight.ps1 -PowerBcd <old value>`, then `-Release`, also
  after the lease has ended.
- The real transceiver is not operated during a heavy gate. `radio-preflight.ps1` restarts the station
  and does not see a person watching: it does not run while the principal operates, unless agreed.
- A run on the installed station with the IC-7300 simulator: `station-switch.ps1 -To simulator`, then
  `emulator.ps1 -Start` once the station has opened COM4, no restart of the station while it runs,
  `emulator.ps1 -Stop` before `station-switch.ps1 -To back`, also after an early end. The station is driven
  only through `tools/deploy/agent-client.ps1`. `qso-test.ps1` recognises neither a Fox's plain CQ
  nor ARRL Digi and WW Digi.
- An experiment on equipment ends after three runs without an answer, and that is reported.
- A candidate is tested on the candidate bench, never on the installed station, which runs the
  MainBranch. The bench owns the IC-7300 simulator: nobody starts or stops it around a bench; `candidate-bench.ps1 -Stop` ends
  both, after an abort too. `station-switch.ps1` serves only a test on the installed product.
- LiveTests are marked `#[ignore]`, have their own TestSuites and run only on HB9BLA. A
  live run writes only under `D:/wstx-tmp/live/<issue>/`, removed when the issue closes.

## fsd-from-model

empty

## grill-me

empty

## improvement

empty

## prototype

empty

## readiness-review

empty

## restructuring

empty

## rule-sweep

empty

## sysml-authoring

- The SysmlModel stands in `docs/sysml/`, one folder per part (`qso`, `radio`, `rx`, `tx`, ...);
  `needs/Requirements.sysml` holds the FRs, `structure/` the shack, its context and the
  connections, `shared/` the terms, units and marks (`ModelNotes`, `ModelBindings`, `CaseLevel`),
  `data/` only the data files the SysmlModel names. How each thing is written: the skill's
  `references/content.md` and `references/forms.md`.
- A package is `Wstx` plus its file's name; a part's own file adds `Part`. Lines wrap at 100
  characters.
- The names on the wire and in saved files are the SysmlModel's names in snake case: keys of
  the profile's files and of a strategies file, the station link, events, refusal codes, routes,
  MCP. A sentence that states such a name states the SysmlModel's name; there is no second name
  per feature. Where the code differs, the clause is `partial` and an issue asks the code to
  follow: the SysmlModel is the target.
- A difference from WSJT-X that is wanted for its own sake is stated by its requirement in its
  own sentences, and its `@DiffersFromSource` names that requirement. WSJT-X is
  `WstxRequirements::BehaviorBaseline`.
- No word of the work's process in the SysmlModel: no person, issue number, date, "planned" or
  "permission".
- A function that is ordered and not built is defined with `@BuildStatus` `target`; the words are
  `target`, `partial` and `implemented`, and a VerificationCase carries none. A `@NotStated`
  stays only where no decision, no WSJT-X and no code decides a point; it says what is open and
  what holds meanwhile. The SysmlModel binds to the code by `@ImplementedIn`.
- A clause that prevents something has a NegativeTest.
- The ProductOntology's file `docs/sysml/ontology.yaml` is written from the SysmlModel:
  `python harness/general/core/skills/domain-modeling/scripts/model_terms.py docs/sysml/*/*.sysml
  --ontology docs/sysml/ontology.yaml`; the TestSuite `product-ontology` fails when it is not.
- The checks of the SysmlModel are `python tools/sysml.py check` and the cheap contract check
  `traces`, run with the `tools/sysml.py` of the workspace they judge; the JDK and the pilot
  implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

## test-writing

- The test tools stand in `tools/test/rust/` (crate `wstx-test-tools`),
  `tools/test/node/`, `tools/test/python/` and `tools/test/powershell/`; shared files in
  `tools/test/`; fixture generators and their data in `fixtures/<area>/`.
- The test inputs are in `.git/migration-data/`, named by the `WSTX_*` variables of
  `gate: env`; a push that selects a TestSuite whose inputs are missing is refused. `WSTX_TEST_EXE`
  selects an exact executable for the tests. Screenshots and link reports go to the ignored
  `test-results/`. The WSJT-X vector generator `fixtures/transmit/generate.py` uses reference
  binaries under `C:/WSJT/` only.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel and `Units.sysml` in `paths`
  and `select`, a TimingTest also in `timing_inputs`.
- `WSTX_TEST_EXE` names the build of the same workspace. The FailBeforeChange of a Node test is proven by a
  command that builds first and sets no `WSTX_TEST_EXE`: `bash -c "cargo build --locked --bin wstx-rust &&
  node --test ..."`.
- No test uses a secret.
- A test of a VerificationCase
  carries `// Proves: <TC>-P`, `-E` or `-N` on a real `#[test]` (or Node `test(...)`) that
  exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

## triage

- No ProductChangeRequest names the IC-7300 as its RealDevice: a candidate cannot run on it (wsjtx-rust#354).
