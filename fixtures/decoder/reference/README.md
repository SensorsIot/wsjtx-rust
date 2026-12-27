# Reference outputs

What the programs of the behaviour baseline WSJT-X 3.3.0-beta4 gave for an audio file, each file as
the program printed it, without carriage returns and trailing blanks. The tolerances are those of
`DecodeQuality` in `docs/sysml/receive/Receive.sysml`; the tests read them there. No product code
made any of these files.

| Files | Program and call | Input |
| --- | --- | --- |
| `recordings/jt9/*.txt`, FT8 | `jt9.exe -8 -d 3 -a . -t . -L 200 -H 3500 <wav>` | the recording of that name |
| `recordings/jt9/000000_000002.txt` | `jt9.exe -5 -d 3 -a . -t . -L 200 -H 3500 <wav>` | WSJT-X's FT4 sample |
| `recordings/codec-ap-off/*.jsonl` | `wsjt-codec.exe --stream -a . -t .`, depth 3, `ft8_ap_on` false, `mycall` K1ABC, `his_call` W9XYZ, `his_grid` EN37, `rxfreq` 1500, `nfa` 200, `nfb` 3500, `utc` 00:00:00, `ap_width_hz` 50 | the recording of that name, its samples from 172800 on set to zero |
| `families/*.txt` | the call in `calls.txt` beside the exported WAV files | the WAV file of that name |
| `apriori/*.txt` | the call in `calls.txt` | the WAV files named in it, the earlier period first |
| `apriori/*.jsonl` | the call in `calls.txt` | the stream `in.bin`: for each period, the earlier one first, its configuration and its samples, in FT8 those from 172800 on set to zero |
| `rejected/*.txt` | the call in `calls.txt` | the two WAV files named in it |
| `signals/ft8.txt` | the calls in `calls.txt`, one for each period, their outputs one after the other | the FT8 periods with signals of `DecodeQuality`, 140 |
| `noise/ft8.txt`, `noise/ft4.txt` | the calls in `calls.txt`, one for each noise period, their outputs one after the other | the noise periods of that mode |

`apriori/*.jsonl` are the references of the cases jt9 cannot be told (CL-007-10): CQ only
(`ft8-cq-only`, `ft8-step3-cq-only`, `ft4-step2-cq-only`), Enable AP off (`ft8-ap-off`), the Tx
offset (`ft8-tx`, `ft8-a8-at-tx`) and the window of 50 Hz (`ft8-step3-away`). The `.txt` of the
same name, and `ft4-tx-at-rx.txt` for `ft4-tx.txt`, is a control: it shows what the audio holds for
a decoder that tries what the case leaves out, or, for `ft8-tx`, what it tries at the Tx offset.
`ft4-step2-cq-only.txt` has messages of the types 2 and 3 and lacks the CQ that only type 1
finds.

Each call runs in an empty folder of its own, two folders below the exported files, so that no call
knows a callsign of another and `-a` and `-t` find nothing left by an earlier one.

The exporter makes the WAV files, the streams and `calls.txt` from the tests' own signal maker:
`cargo test -p wsjt-rust-receive --test fakes export -- --ignored --nocapture`. It writes them to the
folder named by the environment variable `WSJT_RUST_EXPORT`, without it to
`target/tmp/reference-export`, and
prints how many lines `calls.txt` has.

The recordings are not in this repository: `fixtures/decoder/` holds no audio of other stations.
The tests look for them in `migration-data/recordings`, `.git/migration-data/recordings` and
`wsjtx/samples/` of the folders above the checkout, then, from a linked worktree, of those above the
git folder its `.git` file names, among them the main checkout.
