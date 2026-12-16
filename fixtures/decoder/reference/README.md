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
| `apriori/*.txt` | the call in `calls.txt` | the WAV files named in it |
| `apriori/*.jsonl` | the call in `calls.txt`, with the stream `in.bin` the exporter makes | the stream |
| `rejected/*.txt` | the call in `calls.txt` | the WAV file of that name |
| `noise/ft8.txt`, `noise/ft4.txt` | the calls in `calls.txt`, one for each noise period, their outputs one after the other | the noise periods of that mode |

Each call runs in an empty folder of its own, two folders below the exported files, so that no call
knows a callsign of another and `-a` and `-t` find nothing left by an earlier one.

The exporter makes the WAV files, the streams and `calls.txt` from the tests' own signal maker:
`cargo test -p wstx-receive --test export -- --ignored`, which writes them to the folder named by
the environment variable `WSTX_EXPORT`.

The recordings are not in this repository: `fixtures/decoder/` holds no audio of other stations.
The tests look for them in `migration-data/recordings` and in `wsjtx/samples/` of the folders above
the checkout.
