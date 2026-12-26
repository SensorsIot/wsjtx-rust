# Skills: this product

What this product adds to a skill, one section per skill. A skill is general; whatever holds
for this product only stands here. `empty` means it adds nothing to that skill.

## coding

- The product is built from the SysmlModel. WSJT-X in the release the SysmlModel names
  (`../wsjtx`) is a source: read and cited, never built on. The old software is none for
  the coder: neither `../wsjtx-rust-old`, nor the tag `old-software`, nor its folders
  `server/` and `client/` in the history of git. The hook refuses the plain forms only; the
  history of the new code stays open to read.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  the tool `sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

## conformance-review

empty

## defining

- How the reference product behaves is read in its source, WSJT-X in the release the SysmlModel names
  (`../wsjtx`), and cited.
- Decoding and its timing, and the FT8 and FT4 protocol, copy WSJT-X at that release: a point of
  them is read in its source and is not asked of the principal. The description a coder works from is
  `docs/reference/Protocol.md`.
- The principal's decisions on an issue stand in its body, in the line `**Decision:**` and where the planner quotes him.
- A promise that only the radio can prove may name the IC-7300 as its RealDevice; its tests keep the
  SafetyLimits of the section `outside-thing-testing`.
- A browser control that writes to the radio or keys it states what it does before its scripts have
  loaded over the 32 kbit/s link, and after they fail to load.

## diagnose

empty

## documentation

- The UserDocumentation is `README.md` and the user guide in `docs/user/`.

## first-version

- **Step 1.** Once the definer has resolved the open review findings, the coder writes the
  ModuleAPI of step 2 for the ModelSlice. Each readiness round gets the ModuleAPI with the
  ModelSlice (`readiness-review`, this product); what the coder names as unsaid is a finding of
  that round. After a repair that changes a port, an item, a CodeSeam or an observable rule, the
  coder updates the signatures it changes and no other, and names what is newly unsaid.
- **Step 2** begins with the TestWriter's single pass: the ModuleAPI and its omissions are
  settled in step 1. The freeze stays.
- **Step 5.** A CoderChoice the modeller writes after the build goes to the TestWriter, who adds
  its tests before the reviewer judges.

## fsd-from-model

empty

## grill-me

empty

## improvement

empty

## model-start

empty

## outside-thing-testing

The simulators of this product:

| OutsideThing | Simulator | Where it is | Its specification | How it is started | The principal's word in general |
|---|---|---|---|---|---|
| the radio on CAT | the IC-7300 simulator with the FT-8 Band Simulator | the repositories `IC-7300 simulator` and `FT-8-Simulator`, outside this repository | `docs/FSD.md` in each | by the TestSuite around its tests, through `ic7300_simulator.py` and `band_simulator.py` | asked for: "simulator for all tests where a real interface is used" |
| PSK Reporter | the PSK Reporter mock of the FT-8 Band Simulator | the repository `FT-8-Simulator`, outside this repository | `docs/PSK-Reporter.md` there | by the TestSuite around its tests, through `pskr_simulator.py` | asked for: "simulator for all tests where a real interface is used" |
| TQSL | the TQSL simulator | `crates/shacklog/simulators/` | `crates/shacklog/simulators/tqsl_simulator.md` | by the test itself, a copy in a folder of its own | asked for: "simulator for all tests where a real interface is used" |
| an external log | the ExternalLog simulator | `crates/shacklog/tests/external_log_simulator/` | `crates/shacklog/tests/external_log_simulator/external_log_simulator.md` | by the test itself, on a free port of its own | asked for: "simulator for all tests where a real interface is used" |

Its TestConnector joins the sound of the FT-8 Band Simulator to the program without a sound device:
`project-settings/tools/band_sound.py` is the band's end, `crates/shack/tests/common/band_sound.rs` the program's.
The text at the top of the first is its specification.

- The RealDevice is the principal's IC-7300 transmitter, later every transceiver of the
  Hamlib list. The product's interface to them has VerificationCases that run on the real transceiver.
- The factory may use the real transmitter whenever it is available. Tests with less than 5 % power run at any time on a silent spot. Tests with more power, or with a QSO, run only with the principal at the station.
  - Available means that the radio is on and that no QSO runs on it. A silent spot is on 10, 15, 20
    or 40 m.
  - The factory may end the installed program for a test and start it again, and it may test with the
    installed program itself.
- `python project-settings/tools/ic7300_radio.py --there` says whether the IC-7300 is there; the
  factory asks it by itself (`real_devices:` of `project-settings/config.yaml`).
  `python project-settings/tools/ic7300_radio.py -- COMMAND` runs a command with the radio free: it ends
  the installed program in order, unless that transmits, is about to or has a QSO, and starts it again
  after the command. A test on the IC-7300 that needs its port runs inside it and under the reservation.
- The FLEX-6600 belongs to the next phase and is not tested now. It transmits only on the principal's word.
- The IC-7300 is on the port `machine:radio-port` with the USB Audio CODEC; the principal runs it on 20 m FT8 (14.074
  MHz USB-D), AGC SLOW. The official WSJT-X 3.3.0-beta4 runs beside it as `WSTX-Comparison`
  (Rig=None, no CAT or PTT).
- The band simulator's manual is `../FT-8-Simulator/skills/wsjtx-simulator-testing/SKILL.md`;
  the planner alone changes the simulators' repositories. A run on a simulator never touches the principal's
  logbook.
- A TestSuite whose tests need a simulator that neither they nor a tool around them starts begins, in
  `run:` and in its filter form alike, with `python project-settings/tools/simulator_ready.py NAME &&`;
  `NAME` stands in `simulator_answers:` of `project-settings/config.yaml`. A simulator that does not
  answer makes the run INCONCLUSIVE, not a FAIL.
- A TestSuite whose tests need the PSK Reporter simulator runs them, in `run:` and in its filter form
  alike, inside `python project-settings/tools/pskr_simulator.py --`: it starts the simulator, makes the
  check of `simulator_ready.py`, does the tests' lines `TESTER:` and ends the simulator.
- A TestSuite whose tests need the IC-7300 simulator runs them, in `run:` and in its filter form
  alike, inside `python project-settings/tools/ic7300_simulator.py --`: it serves the simulator on a
  free port of 127.0.0.1, does the tests' lines `TESTER:` and stops the simulator at the end. Tests that
  also need the FT-8 Band Simulator run inside it with `python project-settings/tools/band_simulator.py
  band --`, which plays the band in each test's mode (FT4 for a test whose name holds `ft4`, else
  FT8) and stops it after. Its sound reaches the program over a socket (`band_sound.py`), and a
  block lost on the way fails the run; no test with a simulator opens a sound device. The
  tools' paths and ports stand in `simulator_runs:` of `project-settings/config.yaml`. The tests open the one address that `ic7300_simulator.py` gives them
  in `WSJT_RUST_TEST_SIMULATOR_PORT`, which nothing and nobody else sets: with it a test leaves out
  the safety checks of the real IC-7300. No variable of that radio reaches them. A simulator a tool
  cannot prepare, or an error of the band simulator in its sound, makes the run INCONCLUSIVE.
- Several TestRuns with the simulators run side by side, as many as `places:` in the PC's `machine.yaml` says: each has
  simulators of its own, with their addresses, their band sound and their folder for records. The TestSuite `hamlib-simulator` proves
  the serial line: it runs inside `ic7300_simulator.py --pair`, on the one com0com pair of the PC, one at a time.
- Windows' sound is tested on the USB Audio CODEC of the real IC-7300, by the TestSuite
  `hamlib-ic7300`: `gate.py --suite hamlib-ic7300 --device IC-7300`. Its tests prove
  TC-002-002, TC-008-006 and TC-008-008 with it.
- The IC-7300 simulator and the FT-8 Band Simulator share one reservation, `simulator`; the TQSL simulator and the
  ExternalLog simulator need none, since each test has its own. A TestWriter and the tester hold it only while
  they run VerificationCases; a run of a simulator outside a TestSuite stands under it
  (`reserve.py run simulator --by <role> --minutes <N> -- <command>`).
- An open contact on the simulator is never the principal's: who holds its reservation aborts it and takes
  the simulator. A stop that a test triggers never aborts a contact at or after RR73 or 73.
- No simulated contact reaches the real logbook, the principal's logger, Club Log or PSK Reporter.
- A LiveTest sets back band, frequency, mode, strategy, Auto, Hold Tx, Tx/Rx, theme and
  power.
- The IC-7300's DeviceFeedback includes the RF POWER level read back. RF POWER (CI-V
  `14 0A`) is the radio's control from `0000` to `0255`, not watts; the level read back is what
  counts, and CI-V writes only on a difference. On 20 m at -19 dB, `0128` gave Po 34-43 %;
  `0003`, `0013` and `0026` gave 0 to 1 %.
- A test keys the IC-7300 only after it has set the RF power and read it back, and afterwards sets back
  the power and every setting it changed and reads them back.
- An experiment on a RealDevice or a simulator ends after three runs without an answer, and that is reported.
- A live run writes only under `machine:scratch/live/<issue>/`, removed when the issue closes.
- The live services a test downloads from (Club Log, country-files.com) are RealDevices of the
  reservation `live-service`, which stays switched on. A TestSuite that reaches one names
  `reservations: live-service` and runs by `gate.py --suite <name> --device live-service`.
  `settings-live` runs wherever the TestPlan names its test, without asking the principal. A TestRun of it
  makes one download each from Club Log and country-files.com, read-only and without an account.
  This permits no other service and no other RealDevice.

## prototype

empty

## readiness-review

- In a part of the first version the checker reads the part's ModuleAPI as the list of what a
  caller sends and receives, and judges the ModelSlice against it: a call or value the
  ModelSlice leaves unsaid is a finding. He does not judge the code.

## restructuring

empty

## rule-sweep

empty

## sysml-authoring

- How each thing is written: the skill's `references/content.md` and `references/forms.md`. The
  places, names and marks of the SysmlModel: the section `sysml-reading`.
- No word of the work's process in the SysmlModel: no person, issue number, date or
  "permission"; "planned" only as a BuildProgress.
- A `@NotStated` stays only where no decision and no WSJT-X decide a point; it says what is open
  and what holds meanwhile.

## sysml-reading

- The SysmlModel stands in `docs/sysml/`, one folder per part and per OutsideThing (`shack`,
  `receive`, `radio`, `operator`, ...); `needs/Needs.sysml` holds the needs and the behaviour
  baseline, `carriers/` the ConnectionCarriers, `shared/Marks.sysml` the marks,
  and `ontology.yaml` the ProductOntology.
- `docs/reference/Protocol.md` describes the FT8 and FT4 protocol as WSJT-X does it, with its data
  in `fixtures/`.
- A package is `WsjtRust` plus its folder's name (`WsjtRustShack`); the marks stand in
  `WstxMarks`. A file is named after its part, its requirements file adds `Requirements`.
- The names on the wire and in saved files are the SysmlModel's names in snake case. A sentence
  that states such a name states the SysmlModel's name; there is no second name per feature.
- A difference from WSJT-X that is wanted for its own sake is stated by its requirement in its
  own sentences, and its `@DiffersFromSource` names that requirement. WSJT-X is
  `WsjtRustNeeds::BehaviorBaseline`.
- `@BuildStatus` takes `planned`, `partlyBuilt` or `built`; a VerificationCase carries none. The
  SysmlModel binds to the code by `@ImplementedIn`.
- The checks of the SysmlModel are `check` of the tool `sysml.py` and the cheap contract check `traces`
  (`python $HARNESS_PATH/core/skills/sysml-authoring/scripts/sysml.py`), run in the workspace they
  judge; the JDK and the pilot implementation are in `%USERPROFILE%\.cache\wsjtx-rust\sysml-tools`.

## test-writing

- The recorded test inputs are in `.git/migration-data/` of the main checkout.
- A TestSuite with a test that reads a value of the SysmlModel names that file of the SysmlModel
  in `paths` and `select`, a TimingTest also in `timing_inputs`. A crate's own
  TestSuite has no file: its `Cargo.toml` names the SysmlModel's file as `test_inputs`.
- No test uses a secret.
- The old software is no source for the TestWriter: neither `../wsjtx-rust-old`, nor the
  tag `old-software`, nor its folders `server/` and `client/` in the history of git. The hook
  refuses the plain forms only; the history of the new code stays open to read.
- A test of a VerificationCase carries `Proves: <TC>-P`, `-E` or `-N` in a comment on a real
  test that exercises the promise, naming VerificationCases only; a DetailTest carries none.
- A test uses the code's constant of a value of the SysmlModel and writes no value of the
  SysmlModel again.

## triage

empty

## user-practice

The user is HB9BLA, an experienced radio amateur. He wants to spend his time working stations. An answer
starts with what he is trying to do, where he is looking and what he can still change before the next transmission.
It names FT4 or FT8, manual or Auto, a contest if there is one, and whether the other station has answered yet.

### Where he looks

- **No QSO:** Band Activity on the left and the waterfall, to spot a worthwhile call and find a clear Tx offset.
- **In a QSO:** the right side and the waterfall, to read the exchange, see whether the other station answers, and move Tx
  where he may.
- **Back at Auto:** who is called and why, the progress, how many QSOs are done, who was given up and why, waits and faults.
- **Left:** one ranked receive period. A new one replaces the previous one; the last one stays through our transmission. A period
  without a decode looks different from one in which we transmitted. A click counts for the callsign he clicked, also when the
  list has moved since.
- **Right, the history:** our transmissions, what we received, the other station's messages also when they go to somebody else, and
  decodes on an Rx offset he chose. Each QSO stands apart from the next and keeps its exchange and its outcome: logged, given
  up with the reason, or halted. All of it stays until Erase.
- **Right, the other station now:** callsign, country, locator, distance, bearing, both reports, whether he hears us with time and strength,
  the next message, the unanswered calls, our period and the seconds left. A value that is missing is shown as unknown.
- **Waterfall:** always in sight. Rx, Tx and the dial are three separate things. A place that is quiet here can be occupied at the other end.

### Clicks

- **A single click only looks.** It shows what is known of the station here and gives the callsign to Log4OM. It calls and logs
  nobody, and the running exchange and Auto go on. PSK Reporter opens on request, not at every click.
- **A double-click in manual** calls any station he chooses, and it counts at once: a running QSO ends, and a later click
  continues it. The software helps with the exchange, a free offset and who hears whom; he decides on the next contact.
- **A double-click while Auto is on** gives one station priority over Auto's next choice. Auto stays on.

| At the double-click | What he expects |
|---|---|
| Auto calls nobody | The station is called at the next possible period. |
| Auto calls a station that has not answered | Auto switches to the chosen one at once. |
| That station has answered | That QSO is finished, then the chosen one is called. |

One station waits at most. It is shown apart from the station being worked, another double-click replaces it, and he can cancel it. After its QSO
Auto goes on as usual. Only an answer to us on the air commits us; a spot, a CQ or an answer to somebody else does not.
No click overrides a halt or a period.
Example: Auto exchanges reports with A. He double-clicks B, then C, then clicks D once. A is finished, D is only looked at, C is
called next, and B is forgotten.

### How he works stations

- **What he is after:** mostly DX and what his awards still lack. A country never worked and one worked but not confirmed are worth nearly the
  same. For DXCC only LoTW and paper cards confirm, not eQSL. On a quiet evening he enjoys contacts and watching propagation.
- **Order:** a station that calls us comes first. Then the ranking of the selected strategy or contest decides, in manual and in Auto
  alike, and it also says when a station is given up. One missed decode is no reason to give up.
- **An answered QSO is finished,** in Auto always. Before an answer a better choice may take over as the strategy allows.
- **A station that works somebody else** is left to finish. He works another one meanwhile and calls when that station sends RR73, 73 or
  CQ, in its next listening period.
- **A directed CQ** counts for those it names. Auto never answers one that is not for us.
- **Tx offset:** quiet and away from other callers, never on the DX's own offset. In manual he moves after two or three unanswered
  calls. In Auto only Auto moves it.
- **A DXpedition or special activity** has its own rules; ordinary advice does not apply there unchecked.

### Before transmitting

- The clock is right within a second, and he listens first and calls only whom he decodes.
- The signal is clean: the audio drive does not distort. No more power than the path needs.
- A callsign that is too good to be true is believed when it is decoded a second time.

### Who heard whom

- That a station hears us is shown by a spot with us as sender and that station as receiver, on this band and in this mode. Its
  age counts, and reports come some minutes late.
- **It heard us lately:** all else equal he prefers this station, also with a weaker signal here, and stays on the offset.
- **It reports others, but not us:** another quiet offset may help.
- **No reports, old ones, or the feed is down:** unknown. A missing spot proves nothing.
- A spot shows reception only: no attention, no wish to answer, no complete QSO.

### Contests and awards

- In a contest he wants the highest valid score. The organizer's rules of that edition and category count: bands, times, exchange,
  duplicates, multipliers, assistance and who may start a call.
- Automatic sequencing within a QSO is not the same as starting the next one. WW Digi wants a human to start the call to each station
  and forbids robots that imitate it. The ARRL International Digital Contest and the DXCC rules want each contact started
  directly by the operators on both sides. A button for Auto says nothing about whether it is allowed.
- **His own decision:** for experimental working he lets Auto start contacts all the same, for DXCC and in a contest too. The product neither
  refuses this nor warns of it. What he claims for an award or sends in as a contest log is a separate decision of his.

### Where he looks things up

- Operating: the WSJT-X User Guide (<https://wsjt.sourceforge.io/wsjtx-main_en.html>), its source in `../wsjtx/doc/user_guide/en`, the
  FT8 Operating Guide of ZL2iFB (<https://www.g4ifb.com/FT8_Hinson_tips_for_HF_DXers.pdf>), and for good manners the
  IARU Region 1 (<https://www.iaru-r1.org/on-the-air/eop/>).
- Spots and logging: <https://pskreporter.info/pskdev>, <https://www.log4om.com/integrated/>, and for awards
  <https://www.arrl.org/dxcc-rules>.
- Contests: <https://ww-digi.com/rules/>, <https://ww-digi.com/rules_faq>, <https://www.arrl.org/arrl-digital-contest>, and for any other
  its organizer.
