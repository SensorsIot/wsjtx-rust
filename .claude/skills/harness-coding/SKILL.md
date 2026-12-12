---
name: harness-coding
description: The coder's way from a ready ProductChangeRequest to a candidate that
  can be handed back - reading the issue and the SysmlModel, sorting what they leave
  open (your own choice, a question for the modeller, the definer, the principal or
  the coordinator), giving the TestWriter an entry point and the CodeSeams his TestFakes
  fill, building with the least code, looping until the checks pass without touching
  a test, and the CoderOutput. Use it whenever a ProductChangeRequest is built or
  repaired, such as "build this issue", "implement CL-...", "the test fails, fix the
  code", "the review sent it back", deciding whether something the SysmlModel does
  not say is yours to decide, deciding what to do with a test you think is wrong,
  and writing the CoderOutput of a ProductChangeRequest. Use it even when the request
  only says "make it work".
---

Read [the canonical coding skill](../../../harness/general/core/skills/coding/SKILL.md) in full BEFORE following this skill.
Filesystem path relative to this entrypoint: `../../../harness/general/core/skills/coding/SKILL.md`.
Resolve the canonical skill's own references from its source directory, not this entrypoint.
If the source is missing, stop and report it; do not substitute another checkout.

<!-- canonical-source-sha256=164df07eb15780f518f1ea53852c2f2c837dfb391f1b03d54c3ec7f892ae6b43 -->
<!-- source harness/project/docs/Skills.md#coding sha256=164e6653f5f858fdc42da0d0c1ad2b6d8329edbde81b95ee20bcea6fce41cdc4 -->

## This project

- The product is Rust (the server), JavaScript (the browser client and the Node tests)
  and Python (tools).
- A part's Rust code stands in `server/src/<part>/` (`operating` with `ranking/`,
  `auto/`, `qso/`), its browser code in `client/src/<part>/`, new code no part owns in
  `server/src/shared/`, a test file beside its module. Every module belongs to one part by its
  `@ImplementedIn`.
- Upstream WSJT-X (remote `upstream`) is read for reference only; nothing is pushed
  there. Its code is adapted only inside the ChangeScope, with its provenance and licence kept
  (README, "License and attribution").
- `unsafe` is allowed only in the crate `wstx-rust`, in `server/src/audio/windows.rs`,
  `server/src/modes/playback/windows.rs`, `server/src/radioControl/windows.rs` and
  `server/src/clock/windows_time.rs`; the library root denies it elsewhere and
  `server/src/main.rs` forbids it.
- The root Cargo workspace holds `server/` and `tools/test/rust/`; Cargo runs from the
  repository root; the `client/` files are embedded at compile time.
- Rust comes through rustup with the Visual Studio C++ Build Tools; the target is
  `x86_64-pc-windows-msvc`, with `rust-toolchain.toml`. clippy and build run with
  `--workspace --locked --all-targets --target x86_64-pc-windows-msvc`, fmt with `--all`, a test by its
  name; the release binary is
  `target/x86_64-pc-windows-msvc/release/wstx-rust.exe`. Browser tests run on Node 24 from the
  repository root.
- Each workspace builds in its own folder, outside every workspace: the environment gives it
  (`CARGO_TARGET_DIR`, `TEMP`, `TMP`, `CARGO_BUILD_JOBS`, `NODE_PATH`), and nobody sets it.
- How the reference product behaves is read in its source, WSJT-X in the release the SysmlModel names
  (`D:/Github/wsjtx`), and cited.
- A value of the SysmlModel stands in the code as a constant named after its feature
  (`firstRetryMs` is `FIRST_RETRY_MS`, in a module named after its element), and
  `tools/sysml.py` compares the two. A test uses the constant and writes no value of the
  SysmlModel again.

<!-- harness-forwarder-v1 sha256=836ba0184dfbd5884f23fe231cf72d27227aa7ae1809e656da5b20ba7b2bd3bc -->
