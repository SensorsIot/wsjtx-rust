# Reference outputs

What the programs of the behaviour baseline WSJT-X 3.3.0-beta4 gave for an audio file, each file as
the program printed it, without carriage returns and trailing blanks. The tolerances are those of
`DecodeQuality` in `docs/sysml/receive/Receive.sysml`; the tests read them there. No product code
made any of these files.

| Files | Program and call | Input |
| --- | --- | --- |
| `recordings/jt9/*.txt`, FT8 | `jt9.exe -8 -d 3 -a . -t . -L 200 -H 3500 <wav>` | the recording of that name |
| `recordings/jt9/000000_000002.txt` | `jt9.exe -5 -d 3 -a . -t . -L 200 -H 3500 <wav>` | WSJT-X's FT4 sample |

Each call runs in an empty folder of its own, so that no call knows a callsign of another and `-a`
and `-t` find nothing left by an earlier one.

The recordings are not in this repository: `fixtures/decoder/` holds no audio of other stations.
The tests look for them in `migration-data/recordings`, `.git/migration-data/recordings` and
`wsjtx/samples/` of the folders above the checkout, then, from a linked worktree, of those above the
git folder its `.git` file names, among them the main checkout.
