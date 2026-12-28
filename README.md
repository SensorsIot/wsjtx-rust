# wsjt-rust

wsjt-rust makes FT8 and FT4 contacts with a radio beside a Windows PC. It receives and decodes, calls
stations by hand or by itself, writes each contact into the log, uploads the log to LoTW and works in a
browser window, also on a second PC or a phone. It belongs to the WSJT family and is compared with WSJT-X
v3.3.0-beta4.

**How to install and use it is in the [user guide](docs/user/README.md).**

What the product does is stated in its model, `docs/sysml/`, and only there: the needs
([Needs.sysml](docs/sysml/needs/Needs.sysml)), the shack and its stations
([Shack.sysml](docs/sysml/shack/Shack.sysml)), one folder for each part and each thing outside
the shack, and the words of the domain ([ontology.yaml](docs/sysml/ontology.yaml)).

The software in `crates/` is built from the model, whose elements say how far each is built
(`planned`, `partlyBuilt` or `built`); an earlier software stands under the tag `old-software`.

## Repository layout

| Path | Contents |
| --- | --- |
| `crates/` | The software, one crate for each part. |
| `docs/sysml/` | The model: needs, parts, connections, requirements, behaviour and verification, and the ontology. |
| `docs/reference/` | The references, such as the FT8 and FT4 protocol as WSJT-X does it. |
| `docs/user/` | The user guide. |
| `fixtures/` | The protocol data and WSJT-X's worked values that [Protocol.md](docs/reference/Protocol.md) names. |
| `tools/` | What the check of the model compares with: the architecture oracle. |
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
