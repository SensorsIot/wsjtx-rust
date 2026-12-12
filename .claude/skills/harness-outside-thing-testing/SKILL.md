---
name: harness-outside-thing-testing
description: Run a test on a simulator or on a RealDevice without damage and without
  fooling yourself - reserve it, record what it changes, judge by the DeviceFeedback,
  set it back. Use it for every TestRun that works with an OutsideThing, such as "run
  the cases of the TestBay", "test this on the simulator", "try it on the real device",
  a fail or a missing result of such a TestRun, getting a simulator ready or recovering
  one, and whenever a running installed product or a device another person may use
  is touched, even read-only.
---

Read [the canonical outside-thing-testing skill](../../../harness/general/core/skills/outside-thing-testing/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/outside-thing-testing/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=85c32a49ea286ca20d8e3bd6241e035c63ec88bb59c2e098c0430298152d1819 -->
<!-- source harness/project/docs/Skills.md#outside-thing-testing sha256=55522e932095b91795fbe76b5f8b082895d6cd439db687f15ee20520167d5b54 -->

## This project

The simulators of this project:

| OutsideThing | Simulator | Where it is | How it is started | The principal's word in general |
|---|---|---|---|---|
| the radio on CAT | the IC-7300 simulator with the FT-8 Band Simulator | the projects `IC-7300 simulator` and `FT-8-Simulator`, outside this repository | `tools/test/powershell/emulator.ps1 -Start`; the band simulator by the tester, as his own server | asked for: "simulator for all tests where a real interface is used" |
| the FlexRadio | the Flex simulator | `tools/test/node/flex-emulator.cjs` | by the test that works with it, on the loopback network | asked for: "simulator for all tests where a real interface is used" |
| PSK Reporter | the PSK Reporter mock of the FT-8 Band Simulator | the project `FT-8-Simulator`, outside this repository | by the tester, through the band simulator's MCP (`pskr_start`) | asked for: "simulator for all tests where a real interface is used" |

- The RealDevice is the principal's IC-7300 transmitter, later every transceiver of the
  Hamlib list. The product's interface to them has VerificationCases that run on the real transceiver.
  The principal is present while the IC-7300 is used, so he can intervene. No role but the tester
  and the TestWriter needs to know a transceiver exists.
- The IC-7300 is on COM3 with the USB Audio CODEC; the principal runs it on 20 m FT8 (14.074
  MHz USB-D), AGC SLOW. The official WSJT-X 3.3.0-beta4 runs beside it as `WSTX-Comparison`
  (Rig=None, no CAT or PTT).
- The simulator of the radio on CAT is the band simulator (its manual is
  `D:/Github/FT-8-Simulator/skills/wsjtx-simulator-testing/SKILL.md`; no role changes the simulator projects) plus the
  IC-7300 simulator on the profile `SIM-IC7300`: CAT and PTT on COM4 (the process of the IC-7300 simulator on COM5), its
  own `contacts.adi`, `udp.json` to `127.0.0.1:22370`, `pskr.json` disabled,
  `radio-discovery.json` with `at_start` false. What this needs is checked by the TestSuites, which end
  inconclusive where it is missing. A run on the simulator never touches the principal's profile `ic7300` and its
  logbook. The IC-7300 simulator answers the
  radio's CAT; the band simulator gives the radio's receive audio through one virtual audio cable
  to the capture endpoint and takes its transmit audio from the render endpoint through a second
  one.
- The simulators share one reservation, `simulator`. A TestWriter and the tester hold it only while
  they run VerificationCases; a run of the bench or the IC-7300 simulator outside a TestSuite stands under it
  (`reserve.py run simulator --by <role> -- <command>`). The program of the reservations records who held it and
  who waited.
- An open contact on the simulator is never the principal's: who holds its reservation aborts it and takes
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
- An experiment on a RealDevice or a simulator ends after three runs without an answer, and that is reported.
- A candidate is tested on the candidate bench, never on the installed station, which runs the
  MainBranch. The bench owns the IC-7300 simulator: nobody starts or stops it around a bench; `candidate-bench.ps1 -Stop` ends
  both, after an abort too. `station-switch.ps1` serves only a test on the installed product.
- LiveTests are marked `#[ignore]`, have their own TestSuites and run only on HB9BLA. A
  live run writes only under `D:/wstx-tmp/live/<issue>/`, removed when the issue closes.

<!-- harness-forwarder-v1 sha256=ef8b1744a3ca98210634c6e75c7dce7c1ec51fd618af2301dfb76810dc109187 -->
