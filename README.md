# wsjt-rust

A WSJT-family program for the shack: its stations, their radios, receiving and transmitting FT8
and FT4, the log and the work without a person at the PC. It is compared with WSJT-X
v3.3.0-beta4.

What the product does is stated in its model, `docs/sysml/`, and only there: the needs
([Needs.sysml](docs/sysml/needs/Needs.sysml)), the shack and its stations
([Shack.sysml](docs/sysml/shack/Shack.sysml)), one folder for each part and each thing outside
the shack, and the words of the domain ([ontology.yaml](docs/sysml/ontology.yaml)). This README
gives orientation and licensing.

The software in `crates/` is built from the model, whose elements say how far each is built
(`planned`, `partlyBuilt` or `built`); an earlier software stands under the tag `old-software`.
How to install and uninstall the program is in
[Installing and starting wsjt-rust](docs/user/installing.md).

## Starting and ending the program

**Start.** Choose **wsjt-rust** in the Start menu; a program that is not installed is started by its
file `wsjt-rust.exe`. Its page opens in a window of Microsoft Edge, at the size and place it had
before, or in the default browser where Edge cannot be started. A window left open from the run before
is used again. There is no console window. What the program writes to its standard output
and standard error, the address of the page among it, is seen by starting the file with them
redirected.

**Start it again** while it runs, and its window comes to the front; where you have closed it, it opens
again. One program runs on a PC, whichever Windows user started it. Closing a page or the browser ends
nothing.

**End** the program with "Stop server" in the page. It also ends in order when you log off or shut
the PC down. Its windows of Edge on this PC close with it, and a setting you typed and did not give is
lost. A page in a tab of a browser or on another device stays open.

**A message on the PC** says why the page does not open:

| Message | What to do |
| --- | --- |
| Page not opened · an address | Neither Edge nor the default browser could be started. Open the address in a browser yourself. |
| Page not opened · the shack that runs gives no address | The program runs already, but did not answer within 10 s, as while it is hung or of an earlier version. End it, if need be in the Task Manager, and start again. |
| Page not served · a cause · an address | The program could not serve its page and has ended. End the other program that uses the address, or correct the address, the origin or the TLS files. |

## Where the program keeps its files

The settings and the shack log stand in the data folder, `%LOCALAPPDATA%\wsjt-rust`, and the link
byte log and the radio link log in the folder `Logs` in it. The radio link log, `radio-link.log`,
has a line for each exchange with a radio through CAT that failed: what was asked, and how it ended.
The shack log is one file for each callsign,
`wsjt-rust-shacklog-<callsign>.adi`, with "/" written as "_": `wsjt-rust-shacklog-HB9BLA_P.adi`
is that of HB9BLA/P. Every version of the program uses the data folder, wherever its own file
stands. A settings directory named in the settings holds the settings and all these logs instead.
Add or replace files in the data folder only while the program is ended.

**Files of a version that kept them beside the program.** The installed program stands in a folder of
its own and does not find them: copy them into the data folder before the first install. Only a
program that stands beside them takes them itself: while the data folder holds no settings and no
shack log, a start copies them there and leaves the originals as they are. A first start from an empty folder begins with an empty data folder, and once that holds
a file, nothing is copied. A TLS file that `WSJT_RUST_TLS_CERT` or `WSJT_RUST_TLS_KEY` names
by a relative path is not copied: move it to the data folder yourself, or the program does not
start.

**"Data folder not ready".** The start ended because of the file or folder the message names. Close
the program that holds it, or make it readable, and start again.

**Going back to an earlier version.** Before a new version first changes a file in an older form, it
keeps that file as a copy beside it, named by the number of the form and a running number:
`wanted_list.json` of form 1 as `wanted_list.form-1-1.json`, of form 2 as
`wanted_list.form-2-1.json`, of form 3 as `wanted_list.form-3-1.json`. To go back, end the program,
move the present file to another folder and give the copy the name without `.form-1-1`, `.form-2-1`
or `.form-3-1`. Take the copy of the form the earlier version wrote: it refuses a file of a newer
form. For a version that kept its files beside the program, put them there. Every change made after
the copy stands only in the file you moved away.

**Going back to a version with one shack log for every callsign.** That version kept the log as
`wsjt-rust-shacklog.adi`. The first start of this version with a callsign divides it among the files
of the callsigns and keeps the old file whole beside them as `wsjt-rust-shacklog.aside-1.adi`, or
with the next free number if there was one already; it makes no `.form-` copy of it. To go back:

1. Export the log once for each callsign, since an export holds only the log of the present
   callsign and new QSOs stand only in the files of the callsigns: set the callsign, wait for the
   restart, export.
2. End the program. If a `wsjt-rust-shacklog.adi` stands there, move it to another folder: it holds
   QSOs that wait for a damaged log.
3. Give the file that the first start kept aside, normally `wsjt-rust-shacklog.aside-1.adi`, the
   name `wsjt-rust-shacklog.adi`. A file kept aside later holds only QSOs that had waited, and an
   earlier version refuses it.
4. Put the other files back by their copies, as above, start the earlier version and import every
   file exported.

Leave the files of the callsigns where they are: an earlier version does not read them. When this
version starts again, it divides `wsjt-rust-shacklog.adi` anew and adds no QSO twice.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/` | The software, one crate for each part. |
| `docs/sysml/` | The model: needs, parts, connections, requirements, behaviour and verification, and the ontology. |
| `docs/reference/` | The references, such as the FT8 and FT4 protocol as WSJT-X does it. |
| `docs/user/` | The user guide. |
| `fixtures/` | The protocol data and WSJT-X's worked values that [Protocol.md](docs/reference/Protocol.md) names. |
| `tools/` | What the check of the model compares with: the architecture oracle and the comment exceptions. |
| `project-settings/` | How the factory builds, tests and installs this product: its settings, its TestSuites, its simulators, its install tool. The factory itself is [SensorsIot/harness](https://github.com/SensorsIot/harness). |
| `AGENTS.md`, `CLAUDE.md` | How an agent begins here. |
| `.github/` | The issue templates. |
| `.gitignore`, `.gitattributes` | The Git settings. |

The upstream WSJT-X source (Fortran, C, C++, Qt, CMake) is this repository's history up to
commit `967c85a61`; read a file of it with `git show 967c85a61:<path>`.

## License and attribution

The project is distributed under GPLv3. See [COPYING](COPYING), [AUTHORS](AUTHORS), [THANKS](THANKS), and the retained notices below.

WSJT-X, MAP65, QMAP, and their program icons are subject to the upstream [trademark policy](TRADEMARK.md). This is an independent project and does not claim endorsement by the WSJT Development Team. Relevant third-party notices are retained for components that are ported or reused.

### Retained upstream credits

The original license, authors list, acknowledgments and trademark policy are retained
unchanged as `COPYING`, `AUTHORS`, `THANKS` and `TRADEMARK.md`. These credits describe
the archived upstream project; they do not identify authors of new code.

The WSJT-X About dialog at the baseline credits copyright 2001-2026 to:

- Joe Taylor, K1JT
- Bill Somerville, G4WJS
- Steve Franke, K9AN
- Nico Palermo, IV3NWV
- Uwe Risse, DG2YCB
- Brian Moran, N9ADG
- Roger Rehr, W3SZ
- John Nelson, G4KLA
- Charlie Suckling, DL3WDG
- Terrell Deppe, KJ5HST

It acknowledges contributions from AC6SL, AE4JY, DF2ET, DJ0OT, DL3WDG, EA4AC, G4KLA, IW3RAB, JA7UDE, K3WYC, KA1GT, KA6MAL, KA9Q, KB1ZMX, KD6EKQ, KG4IYS, KI7MT, KK1D, ND0B, PY1ZRJ, PY2SDR, VE1SKY, VK3ACF, VK4BDJ, VK7MO, VR2UPU, W3DJS, W4TI, W4TV, and W9MDB.

The MAP65 and QMAP About dialogs credit copyright 2001-2026 to Joe Taylor, K1JT, and the WSJT Development Group.

The reference to `about.cpp` in the retained `AUTHORS` file refers to the original application source. See the pinned baseline files:

- [WSJT-X credits](https://github.com/WSJTX/wsjtx/blob/967c85a6119110788b0df3782cf796485b2cee14/widgets/about.cpp)
- [MAP65 credits](https://github.com/WSJTX/wsjtx/blob/967c85a6119110788b0df3782cf796485b2cee14/map65/about.cpp)
- [QMAP credits](https://github.com/WSJTX/wsjtx/blob/967c85a6119110788b0df3782cf796485b2cee14/qmap/about.cpp)

These summary credits are not an exhaustive inventory of file-level copyrights or third-party licenses. Component provenance is recorded and the applicable notices are carried with each component.

Translation into Rust does not remove applicable copyright or license obligations.
Distributed binaries must provide access to complete corresponding source under the
applicable GPL requirements. Bundled components and assets may have separate terms;
record their provenance and retain applicable notices. The license check of this
repository is not a complete dependency audit. Licensing and trademarks remain separate.

### Component notices

- Obtain recording fixtures directly from the pinned ft8_lib revision and keep its MIT license and attribution with any imported material. The root license names copyright 2018 Karlis Goba; no separate sample-specific license was found in the reviewed tree.
- [ft8_lib MIT license](https://github.com/kgoba/ft8_lib/blob/9fec6ca39886edbf96f4f5e71edc76da5074e871/LICENSE)
