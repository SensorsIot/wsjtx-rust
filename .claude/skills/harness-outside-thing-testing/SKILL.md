---
name: harness-outside-thing-testing
description: Run a test on a simulator or on a RealDevice without damage and without
  fooling yourself. Use it for every TestRun that works with an OutsideThing, such
  as "run the cases of the TestBay", "test this on the simulator", "try it on the
  real device", a fail or a missing result of such a TestRun, getting a simulator
  ready or recovering one, and whenever a running installed product or a device another
  person may use is touched, even read-only.
---

Read [the canonical outside-thing-testing skill](../../../harness/general/core/skills/outside-thing-testing/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/outside-thing-testing/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=cecda90efaff4acd8b2e2dcfee6e6269965dc133ef51753d71c3987ed52f36fd -->
<!-- source harness/project/docs/Skills.md#outside-thing-testing sha256=4c64c966fd49bcf7da266b840c10959be012acca9b8ee489b3f13cd289e3842d -->

## This project

The simulators of this project:

| OutsideThing | Simulator | Where it is | How it is started | The principal's word in general |
|---|---|---|---|---|
| the radio on CAT | the IC-7300 simulator with the FT-8 Band Simulator | the projects `IC-7300 simulator` and `FT-8-Simulator`, outside this repository | by the TestSuite around its tests, through `ic7300_simulator.py` and `band_simulator.py` | asked for: "simulator for all tests where a real interface is used" |
| PSK Reporter | the PSK Reporter mock of the FT-8 Band Simulator | the project `FT-8-Simulator`, outside this repository | by the tester, through the band simulator's MCP (`pskr_start`) | asked for: "simulator for all tests where a real interface is used" |

- The product has no test bench: no equipment VerificationCase runs until the product's software
  brings one.
- The RealDevice is the principal's IC-7300 transmitter, later every transceiver of the
  Hamlib list. The product's interface to them has VerificationCases that run on the real transceiver.
  The IC-7300 is used on the principal's word. While he is away it transmits at 5 % RF power at
  most, in short transmissions on a free spot, with no QSO, no CQ and no call to a station; a QSO
  needs him at the radio. No role but the tester and the TestWriter needs to know a transceiver
  exists.
- The IC-7300 is on COM3 with the USB Audio CODEC; the principal runs it on 20 m FT8 (14.074
  MHz USB-D), AGC SLOW. The official WSJT-X 3.3.0-beta4 runs beside it as `WSTX-Comparison`
  (Rig=None, no CAT or PTT).
- The band simulator's manual is `D:/Github/FT-8-Simulator/skills/wsjtx-simulator-testing/SKILL.md`;
  no role changes the simulator projects. A run on a simulator never touches the principal's
  logbook.
- A TestSuite whose tests need a simulator they do not start themselves begins, in `run:` and in its
  filter form alike, with `python harness/project/tools/simulator_ready.py NAME &&`; `NAME` stands
  in `simulator_answers:` of `harness/project/config.yaml`. A simulator that does not answer makes
  the run INCONCLUSIVE, not a FAIL.
- A TestSuite whose tests need the IC-7300 simulator runs them, in `run:` and in its filter form
  alike, inside `python harness/project/tools/ic7300_simulator.py --`: it serves COM5 of the
  com0com pair, does the tests' lines `TESTER:` and stops the simulator at the end. Tests that
  also need the FT-8 Band Simulator run inside it with `python harness/project/tools/band_simulator.py
  band --`, which plays the band in each test's mode (FT4 for a test whose name holds `ft4`, else
  FT8) and stops it after; those that need its steady tone on CABLE Input with `tone --`. The
  tools' paths, devices and the AudioEndpoint ids the tests get stand in `simulator_runs:` of
  `harness/project/config.yaml`. The tests open COM4 alone: no variable of the real IC-7300
  reaches them. A simulator a tool cannot prepare makes the run INCONCLUSIVE.
- The simulators share one reservation, `simulator`. A TestWriter and the tester hold it only while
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
- The principal's consent for the real IC-7300: "You are allowed to test transmit with max. 5%
  power". A test keys only after the RF power is set to 5 % or less and read back, only on 10, 15,
  20 or 40 m, and afterwards puts back the power and every setting it changed and reads them back.
  A QSO test, and any higher power, is agreed with the principal, who is at the radio.
- The real transceiver is not operated during a heavy gate, nor while the principal operates,
  unless agreed.
- An experiment on a RealDevice or a simulator ends after three runs without an answer, and that is reported.
- A live run writes only under `D:/wstx-tmp/live/<issue>/`, removed when the issue closes.
- The live services a test downloads from (Club Log, country-files.com) are RealDevices of the
  reservation `live-service`. A TestSuite that reaches one names `reservations: live-service`
  and runs only on the principal's request, between `capacity.py device live-service on` and
  `off`, by `gate.py --suite <name> --device live-service`; it only downloads, read-only. A
  ProductChangeRequest whose diff selects such a suite asks the principal for that run.

<!-- harness-forwarder-v1 sha256=450b0f97da7d9fe7405318cd43c0a54cf3262252064dd8c6c87064e85b1179cf -->
