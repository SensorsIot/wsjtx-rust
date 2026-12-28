# The TQSL simulator

A program that the tests of the shack log run in place of ARRL's TQSL. It records what it is given and never judges it.
The product never runs it, and no installation carries it.

## What it imitates

One run of TQSL in batch mode as the shack log starts it: its command line, its exit code and its signed file.

| What | Source |
|---|---|
| the command line | ARRL, TQSL's command line (`lotw.arrl.org/lotw-help/cmdline`) |
| that TQSL does not empty a file that stands where it writes | the source of TQSL 2.8.1 (`apps/tqsl.cpp`) |
| the exit codes 0, 8 and 9 and the form of the signed file | `WsjtRustCarriers::TQSL` and the references named there |
| a QSO signed before that stands in the signed file twice | TQSL 2.8.2 and later (`WsjtRustCarriers::TQSL`, `signedFile`) |

**Arguments.** It reads `-u`, `-a`, `-o` and the last argument, which names the ADIF file. It records every other
argument and does not act on it.

**The ADIF file.** Each length counts bytes. The names of fields count in any case, and a `submode` goes before the
`mode`. A QSO is signed only with a call, a band, a date of 8 digits and a time of 4 or 6 digits.

**The end.** Where the control file gives none:

| Run | Exit code |
|---|---|
| without `-u` | 0 where every QSO is signed, 9 where some are, 8 where none is |
| with `-u` | 0 where any QSO is signed, else 8 |

**The signed file.** A run without `-u` that ends with 0 or 9 writes it to the path `-o` names, compressed with gzip. It
writes over the start of a file that stands there and leaves the rest of that file. No other run writes one. A time of
4 digits gets 00 for its seconds.

## Where it differs on purpose

- It signs with no certificate, uploads nothing and opens no network connection.
- It checks neither the station location nor the callsign nor the mode, and takes no band from a frequency.
- It writes the signed file only where `-o` says, also where TQSL up to 2.8.1 ignores `-o`.
- Where the signed file cannot be written, it says so on stderr and ends with the same exit code.
- The control file can give an end that does not fit the QSOs.
- Exit code 255 means that it has no control file it can use.

## How a test uses it

A test copies the program (`CARGO_BIN_EXE_tqsl-simulator`) as `tqsl.exe` into a folder of its own and writes the control
file `tqsl-simulator-control.txt` next to it. `TqslSimulator` in `tests/support/mod.rs` does both and reads the records.

**The control file** is UTF-8 text and can be empty. Blank lines and blanks around a line or a value do not count. Each
other line is one of these; any other makes the file one it cannot use.

| Line | Meaning |
|---|---|
| `leave out: <call>` | A QSO with this call, in any case, cannot be signed. |
| `signed before: <call>` | A QSO with this call, in any case, was signed in an earlier run. With `-a all` it is signed again and stands in the signed file twice; with any other `-a`, or none, it is left out. |
| `seconds: 00` | The signed file has 00 for the seconds of every QSO. |
| `sign: <end>` | The end of a run without `-u`. |
| `upload: <end>` | The end of a run with `-u`. |

An end is an exit code, a whole number, or `no end`: the run goes on until it is ended from outside. Several lines of a
kind are for the runs of that kind in their order, and the last one is for every later run.

**The records.** Before it ends or waits, run n of the folder, counted from 1, writes into the folder, each file whole
and in this order:

1. `tqsl-simulator-run-<n>-file.adi`: a copy of the file its last argument names, where that file can be read;
2. `tqsl-simulator-run-<n>-arguments.txt`: its arguments without the program's own path, one per line, each line ending
   with a line feed, in UTF-8. A character that is not Unicode becomes U+FFFD.

A run without a control file it can use is recorded and counted too. A test that takes the records out has the runs
counted from 1 again, and with them the lines `sign` and `upload`.

## Test cases

The tests stand in `tests/tqsl_simulator_tests.rs`.

| Test case | Given | Expected |
|---|---|---|
| `TQSL-SIM-01` | an empty control file; QSOs with and without a `submode`, with field names and calls in either case | exit code 0; the signed file holds each QSO in TQSL's form |
| `TQSL-SIM-02` | `leave out` for one of two QSOs, in another case and between blanks | exit code 9; the signed file holds the other |
| `TQSL-SIM-03` | no QSO that can be signed: each left out, or none in the file | exit code 8; no signed file |
| `TQSL-SIM-04` | `signed before` for one of two QSOs, `-a all` | exit code 0; that QSO stands in the signed file twice |
| `TQSL-SIM-05` | the same with another `-a`, and with none | exit code 9; that QSO is left out |
| `TQSL-SIM-06` | times of 6 and 4 digits, without and with `seconds: 00` | the seconds of the QSO, 00 for 4 digits; with the line 00 for each |
| `TQSL-SIM-07` | several `sign` and `upload` lines, runs of both kinds in turn | each kind takes its own lines in order, then its last one |
| `TQSL-SIM-08` | `sign` with an end that does not fit the QSOs | a signed file after 0 and 9, none after another code |
| `TQSL-SIM-09` | `no end` for a run of each kind | the run is recorded, goes on and writes no signed file |
| `TQSL-SIM-10` | `-u` with all, some and none of the QSOs signed, and `-o` | exit codes 0, 0 and 8; no signed file |
| `TQSL-SIM-11` | a value with a character of two bytes, its length in bytes | the field behind it is read, and the QSO signed |
| `TQSL-SIM-12` | a QSO without its call, band, date or time, or with a date or time of another length or not of digits | it is not signed |
| `TQSL-SIM-13` | three runs, with arguments that are empty, not ASCII or not Unicode | the records of each run, numbered from 1 |
| `TQSL-SIM-14` | a last argument that names no file | the arguments are recorded without a copy; exit code 8 |
| `TQSL-SIM-15` | the records taken out between two runs | the next run is run 1 and takes the first `sign` line |
| `TQSL-SIM-16` | no control file | exit code 255; the run is recorded; no signed file |
| `TQSL-SIM-17` | a control file with a line it does not know, or not in UTF-8 | exit code 255 |
| `TQSL-SIM-18` | a longer file where the signed file goes | its start is written over, its rest stays |
| `TQSL-SIM-19` | `-o` in a folder that is not there | exit code 0; no signed file |
