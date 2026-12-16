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
| `families/*.txt` | `jt9.exe -8 -a . -t . <wav>`, for an FT4 file `-5` | the WAV file of that name that the exporter makes |
| `apriori/*.txt` | the call in `calls.sh` beside the exported WAV files | the WAV files named in it |
| `apriori/*.jsonl` | `wsjt-codec.exe --stream -a . -t .` with the configuration of that name that the exporter makes | the same WAV file |
| `noise/*.txt` | the `jt9.exe` call the test names | the noise period that the exporter makes |

Each call has an empty folder of its own for `-a` and `-t`, so that no call knows a callsign of
another.

The exporter makes the WAV files and the calls from the tests' own signal maker:
`cargo test -p wstx-receive --test export -- --ignored`.

The recordings are not in this repository: `fixtures/decoder/` holds no audio of other stations.
The tests look for them in `migration-data/recordings` and in `wsjtx/samples/` of the folders above
the checkout.
