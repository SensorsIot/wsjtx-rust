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

<!-- canonical-source-sha256=4a2019b9623acd648c614721a717f7b55aad8d69431f0f560a058f26a80579e0 -->
<!-- source harness/project/docs/Skills.md#outside-thing-testing sha256=d4d652fd19dd8c5fc7dd2383e3bd6a8c1e6a9ae43b6703aad2af43290164e002 -->

## This project

The simulators of this project:

| OutsideThing | Simulator | Where it is | How it is started | The principal's word in general |
|---|---|---|---|---|
| the radio on CAT | the IC-7300 simulator with the FT-8 Band Simulator | the projects `IC-7300 simulator` and `FT-8-Simulator`, outside this repository | the band simulator by the tester, as his own server | asked for: "simulator for all tests where a real interface is used" |
| PSK Reporter | the PSK Reporter mock of the FT-8 Band Simulator | the project `FT-8-Simulator`, outside this repository | by the tester, through the band simulator's MCP (`pskr_start`) | asked for: "simulator for all tests where a real interface is used" |

- The product has no test bench: no equipment VerificationCase runs until the product's software
  brings one.
- The RealDevice is the principal's IC-7300 transmitter, later every transceiver of the
  Hamlib list. The product's interface to them has VerificationCases that run on the real transceiver.
  The principal is present while the IC-7300 is used, so he can intervene. No role but the tester
  and the TestWriter needs to know a transceiver exists.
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
- The simulators share one reservation, `simulator`. A TestWriter and the tester hold it only while
  they run VerificationCases; a run of a simulator outside a TestSuite stands under it
  (`reserve.py run simulator --by <role> -- <command>`).
- An open contact on the simulator is never the principal's: who holds its reservation aborts it and takes
  the simulator. A stop that a test triggers never aborts a contact at or after RR73 or 73.
- No simulated contact reaches the real logbook, the principal's logger, Club Log or PSK Reporter.
- A LiveTest sets back band, frequency, mode, strategy, Auto, Hold Tx, Tx/Rx, theme and
  power.
- The IC-7300's DeviceFeedback includes the RF POWER level read back. RF POWER (CI-V
  `14 0A`) is the radio's control from `0000` to `0255`, not watts; the level read back is what
  counts, and CI-V writes only on a difference. On 20 m at -19 dB, `0128` gave Po 34-43 %;
  `0003`, `0013` and `0026` gave 0 to 1 %.
- The principal's consent for the real IC-7300, once it may be used again (wsjtx-rust#354):
  "Transmitting is not a concern: tests transmit at 1 % RF power, except QSO tests." A test
  keys only after RF POWER is set to `0003` with read-back, only on 10, 15, 20 or 40 m, and
  afterwards puts back the power and every setting it changed. A QSO test keys its SWR check at
  `0128` and its QSO at `0255`.
- The real transceiver is not operated during a heavy gate, nor while the principal operates,
  unless agreed.
- An experiment on a RealDevice or a simulator ends after three runs without an answer, and that is reported.
- A live run writes only under `D:/wstx-tmp/live/<issue>/`, removed when the issue closes.
- The live services a test downloads from (Club Log, country-files.com) are RealDevices of the
  reservation `live-service`. A TestSuite that reaches one names `reservations: live-service`
  and runs only on the principal's request, between `capacity.py device live-service on` and
  `off`, by `gate.py --suite <name> --device live-service`; it only downloads, read-only. A
  ProductChangeRequest whose diff selects such a suite asks the principal for that run.

<!-- harness-forwarder-v1 sha256=eebd3253b8a99d00f4fc37445ab8ba447eae1989c2bc9d0dab7a62286684ad61 -->
