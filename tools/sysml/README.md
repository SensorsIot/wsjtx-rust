# Model tools

The contract of the model tools (`tools/sysml.py`, `tools/sysml/Validate.java`): the pinned
toolchain, the commands, the rules `TR-01` to `TR-29` they check and the tests `TV-nnn`
that prove them; TR-03 to TR-08 and TR-17 are not used. Each rule below is stated whole
here; the model has no other rule text. `TR` and `TV` are identities of the tool: no
`Proves:` tag names one, and each tool test names its `TV` in its docstring.

## Pinned local validation

The full tool is the official OMG SysML v2 Pilot **0.62.0**, release **2026-08**, with
its matching bundled standard model libraries. The portable Windows bootstrap uses
Eclipse Temurin JDK **21.0.12.1+1**, x64. Version pins, official URLs and SHA-256 values
are in `tools/sysml/toolchain.json`.

```powershell
python tools/sysml.py setup
```

Setup downloads/extracts under `%USERPROFILE%/.cache/wsjtx-rust/sysml-tools/` and verifies
official archive SHA-256 values first. JAR and aggregate model-library hashes derived
from the verified Pilot archive are checked before validation. No JDK/JAR is committed
or packaged in the station executable. No global PATH, registry, Maven installation or
Jupyter service is required. Windows x64 is the verified bootstrap target; an explicit
`WSTX_SYSML_JAVA` path can supply an existing Java 21+ on another platform.

Sources: [Pilot release](https://github.com/Systems-Modeling/SysML-v2-Pilot-Implementation/releases/tag/2026-08),
[Pilot kernel documentation](https://github.com/Systems-Modeling/SysML-v2-Pilot-Implementation/blob/2026-08/org.omg.sysml.jupyter.kernel/README.adoc)
and [Temurin archive guidance](https://adoptium.net/installation/archives/).

## Model authoring and validation

```powershell
python tools/sysml.py check
python tools/sysml.py traces
python tools/sysml.py tests <rev>
python tools/sysml.py check <rev>
python tools/sysml.py traces <rev>
python tools/sysml.py status
python tools/sysml.py markers
python tools/sysml.py oracle
python tools/sysml.py test-hooks
python -m unittest discover -s tools/sysml/tests -q
```

- `traces`: the authority (TR-01), the catalog (TR-10, TR-19, TR-20), the tags (TR-14),
  the code links (TR-13), model and code (TR-16), the model names read by tests and code
  (TR-27) and the history in comments, names and test strings (TR-22). No Java. It is the
  check a code change selects. A pass ends with `Canonical source/model trace checks passed:
  <n> identities; <f> files read for history, <e> comment exceptions used; ...`.
- `check`: everything `traces` checks, then the Pilot validation of every model file
  (TR-02), the architecture oracle (TR-09), the identity history (TR-15) and the rules of
  the model text (TR-11, TR-18, TR-25, TR-26; in the marks form also TR-28 and TR-29).
  Every rule fault of a run is printed, one line
  each, sorted by rule, file or path and line, as `<message>: <key>:<line>`; then
  `SysML check failed: <n> faults`, exit 2. No rule's fault stops the others: in `check` a
  Pilot refusal is the fault `Semantic validation failed` after the Pilot's lines, and the
  oracle's first difference the fault `Architecture integrity: <difference>`; after a Pilot
  refusal the oracle is not compared. A pass ends with `Model rules passed: <n>
  model files.`
- `tests <rev>`, `check <rev>`, `traces <rev>`: the code proof at the commit `<rev>` names
  (TR-23): its test inventory, its model check and its trace listing; they read that
  revision only and write nothing.
- `status`: each FR's BuildStatus with the states of what it requires (TR-12); no Java,
  writes nothing.
- `markers [<Kind> ...]`: the markers of the model's marks package (TR-20).
- `fingerprints`: one hash per model file by key, after the catalog; writes nothing.
- `oracle`: writes `tools/sysml/architecture-oracle.json` from the resolved inventory
  (TR-09); no other command writes it.
- `paths <list>`: rewrites the code paths of a rename list in the model files (TR-20); no
  other command writes a model file.
- `equivalence <base> [<head>]`, `equivalence --marked`, `identities <base> [<head>]`:
  compare two revisions of the model (TR-21); they read the repository only.
- `validate <files>`: the Pilot on the files given, in that order (TR-02).
- `test-hooks [--lines]`: the product files that hold a test item, a test switch or a hook
  (TR-24); the TestSuite `product-knows-no-test` compares it with the exception list (TV-253). It reads the working tree and
  writes nothing.

A command that cannot run exits 2 with `SysML check failed: <message>`.

## The rules

- **TR-01 Authority.** The model files below `docs/sysml/` are the one functional
  authority: there is at least one (`No functional authority: no model file below <dir>`),
  and `docs/WSTX Rust FSD.md` does not exist (`Two functional authorities: the SysML model
  and an active FSD`). No model file names the FSD as a source (`Canonical model retains a
  retired FSD dependency: <key>`) or links a missing file (`Dangling model documentation
  link: <key>: <target>`). The model is read in the form of the marks package it declares
  at the top level of a file: the marks form for `WstxMarks`, the notes form for
  `WstxModelNotes`, `WstxModelBindings` or `WstxCaseLevel`. Each command that reads the
  model refuses both (`Two model forms: the model declares WstxMarks and <packages>`) and
  neither (`No model form: the model declares no package WstxMarks, WstxModelNotes,
  WstxModelBindings or WstxCaseLevel`), exit 2.
- **TR-02 Validation.** The pinned Pilot parses, resolves and validates the model files as
  one graph, in key order. A syntax error, an unresolved name or a
  missing Java, JAR (hash) or library fails; there is no lightweight fallback. The Pilot run
  allows 600 s; each run prints `validator: <s> s (limit 600 s)` to stderr, and a run past
  the limit fails with `SysML check failed: validator timed out after 600 s`, exit 2, never
  as a model fault.
- **TR-09 Architecture oracle.** `check` compares the resolved inventory with
  `tools/sysml/architecture-oracle.json` exactly: parts, references, ports with their items,
  connections and bindings. An item typed by its own type and by that of a feature it
  subsets lists both, joined by `,`. The inventory starts at the root: the one
  package-level part usage, in the marks form the one concrete part definition (no
  connection definition) that no part usage types. Its fixed rules (one root, the oracle's;
  no view-made part) hold whatever the file lists (`expected one physical deployment`, in
  the marks form `expected one root part definition, found <n>[: <definitions>]`, and for
  one root that is not the oracle's `root part definition <found> is not the oracle's root
  <root>`); a missing
  or malformed file is
  refused. Only `oracle` writes
  the file, after the Pilot validation and the fixed rules; it prints one line per change.
  The issue that changes the architecture lists the parts and connections it adds or
  removes, and the change lines are compared with that list.
- **TR-10 Catalog.** Every `requirement <'<FR|CL>'> '<title>' {` and `verification
  <'<TC>'> '<title>' {` is read, the title on the same or the next line; another form with
  an identity (a `def`, a typed declaration, a quoted name) is refused (`Unreadable
  canonical declaration: <ID>: <key>`), so are a wrong kind (`Wrong canonical identity kind:
  <ID>`) and a duplicate identity. A requirement (FR or clause) states one `@BuildStatus {
  build = ImplementationStatus::<target|partial|implemented>; }`, in the marks form
  `@BuildStatus { build = BuildProgress::<planned|partlyBuilt|built>; }` (`Missing or invalid
  declared model state: <ID>`), and at most one `@ImplementedIn { module = "<path>[;
  <path>]"; }`, each path an existing file below a source root, `client/`, `crates/`,
  `server/` or `tests/` (`Binding outside declared source inputs: <key>: <path>; update HOW
  input coverage before admitting a new root`); a case states neither (`VerificationCase
  states a BuildStatus or a code link: <TC>`) and `verify`s declared requirements only
  (`Undefined or absent verification target: <TC>`). A requirement's entry holds what it
  `require`s and `assume`s and the cases that verify it, and the line of its declaration. A
  value joined by `+` is one value.
- **TR-11 Requirements and cases.** Every requirement and case names its subject (`<ID>
  names no subject`) and has a title (`<ID> has no title`); a case `verify`s in its
  objective (`<TC> verifies nothing in its objective`); an implemented requirement, in the
  marks form a built one, has a case (`<ID> is implemented and has no case`, `<ID> is built
  and has no case`).
- **TR-12 FR status.** An FR states its BuildStatus as every requirement does. `status`
  prints `<FR> <state>: requires <n>, <i> implemented, <p> partial, <t> target` per FR, the
  counts being the states of the requirements it `require`s, then `<n> FRs: <i> implemented,
  <p> partial, <t> target`; in the marks form `built`, `partial` and `planned` in that order.
- **TR-13 Code links.** `@ImplementedIn` stands on a part definition or a requirement only,
  in the marks form also on a connection definition (`code link on <kind> <name>`). A
  requirement's code is its own `@ImplementedIn`, else that of its subject's definition (a
  part definition, in the marks form also a connection definition) or one of its
  supertypes; in the marks form, where they have none, that of the nearest part definitions
  above the subject's definition: those that hold a part usage typed by it, directly or
  inside part usages (a `ref` usage does not count), then the ones above those. Two links
  so found (a definition and its supertype, two part definitions at one level) are refused
  (`<ID> inherits two code links: <names>`), and so is a delivered (partial, implemented or
  built) clause without a code link (`<CL> is delivered and has no code link`). An FR's
  code is that of the requirements it requires.
- **TR-14 Tags.** A tag is `// Proves: TC-ddd-ddd`, each case with or without its kind
  (`-P`, `-E`, `-N`), several joined by `, `, on a test (`#[test]`, `#[tokio::test]`,
  `test(`); anything else is `Invalid Proves tag: <path>:<line>`. It names declared cases
  only (`Proves tag names an undeclared case: <TC>: <path>:<line>`). The tests that prove a
  case are those whose tag names it and, a JavaScript test, whose title names it, each as
  `<file>::<test>` (`<test>` the Rust function name or the JavaScript title), read in the
  `.rs`, `.js` and `.cjs` files below the source roots.
- **TR-15 Identity history.** The main branch is `main`, its history that of
  `git merge-base HEAD main`. An identity whose declaration that history added and which
  the merge base does not declare is not declared again: `Identity declared again: <ID>,
  removed on main by <commit>: <key>:<line>`, whatever its text, `<commit>` the abbreviated
  commit of that history that last removed a declaration of it. Without a repository, `main` or git: `Identity history
  unavailable: <reason>`, exit 2.
- **TR-16 Model and code.** Compared are each attribute value below a definition, each
  enumeration literal outside `shared/`, the feature names of the wire files
  (`web/StationLink.sysml`, `supervisor/StationCommands.sysml`, `mcp/McpEndpoint.sysml`,
  `mcp/McpTools.sysml`, `mcp/McpAgents.sysml`, `profile/ProfileDocument.sysml`) and of the
  control interfaces `WstxStationLink::WireNames` names, the `'type'` values and each
  `WSTX_*` variable the model names; the FRs' file, a file that declares an FR, is not
  compared. The marks form has no wire files and no `WireNames`: no feature name is
  compared. The code of an element
  is its part folder's modules (the folder's part definitions', in the marks form also
  connection definitions', and requirements'
  `@ImplementedIn`), for a folder without code every module; the modules are every `*.rs`
  below `server/src/`, every existing `*.rs` an `@ImplementedIn` names and every `*.js` below
  `client/`, but the test modules TR-24 leaves out. An element is looked up in its
  code (V1): its constant (`D::F` an associated constant of a type `D` its code declares,
  a unit struct included, or in JavaScript a key of `const D = Object.freeze({...})`, else `d::F` in `mod
  d`, else the module constant `F`; `F` the feature in upper snake case, `d` the owner in
  snake case), its name as an identifier or a word of a string literal in the model's, the
  snake_case or the UpperCamelCase form (a command field by its key), its variable as a
  string literal. The snake_case form is the one `WstxStationLink::WireNames` states: each
  capital letter begins a word, digits stay with the word before them, a run of capitals is
  one word whose last capital begins the next word when a small letter follows;
  `treat73AsCQ`, `onePlusPer3000Km` and `onePlusPer500KmUp` are written as WireNames lists
  them. The forms are tried in that order; at the first form that has a candidate, two
  candidates, or a module `F` that another compared value of that name also has in its code,
  leave the tool no constant to pick: no fault, a note `note: Name twice in one code: <name>:
  <key>:<line>` on stderr. A constant found unequal is `Model and code differ: <element>:
  model <value>, code <value>` (constant arithmetic evaluated, `Duration` read in the name's
  unit, a Real compared at the model's decimals, an enumeration value as its wire name), with
  its key and line. An element its code does not hold is not compared, and neither is one
  that states, itself or on its definition, `@BuildStatus` target or partial (in the marks
  form planned or partial): a known difference of the code from the model.
  Constant arithmetic takes `_` separators, Rust type suffixes and `as` casts,
  `Duration::from_secs` and `from_millis`, and other constants of the same module.
- **TR-18 Writing rules.** No line over 100 characters (`line of <n> characters`); no `//`
  comment and no plain `/* */` (`comment //`, `comment /*`): a `doc` and a named `comment
  <word> /* */`, which holds a term of the product, are no comment; no text holds an issue
  pointer or a word that tells a history (`formerly`, `replaces`, `replaced by`, `no
  longer`, `previously`, `used to`: `history in a text: <text>`), as the modelling skill's
  `model_text.py` reads them; a date can be a fact and is not refused. An underscore stands
  only in a quoted name (`name with an underscore: <name>`), and a definition is in
  UpperCamelCase (`definition not in UpperCamelCase: <name>`); a joined value meets where
  one literal ends in a space or `;` or where the next begins with one, never inside a word
  or a path (`joined value split inside a word`).
- **TR-19 Case level.** A case states `@CaseLevel { level = <1..4>; }` (with or without its
  package, `WstxCaseLevel` or `WstxMarks`) exactly once; a
  verification definition may state one. Anything else, or `@CaseLevel` on another element,
  is `Invalid case level: <identity>` (`Invalid case level: <name>: <key>` for an element
  without identity).
- **TR-20 Values read, markers, paths, status.** A contract test reads a model value by its
  qualified name through the one reader of its language: a Rust module `model_values`, a
  JavaScript module `model-values.cjs`. The repository holds no reader and no contract test;
  where one reads, a missing, duplicate or unreadable value fails. `markers` lists
  `<key>:<line>: <Kind>[ about <targets>]: <text>` per marker of the kinds, then the counts.
  The kinds are the `metadata def`s of the file whose package is `WstxModelNotes`, in the
  marks form `WstxMarks` but BuildStatus, ImplementedIn and CaseLevel; another kind is
  refused (`Unknown marker kind: <Kind>`). `paths` rewrites the paths of `@ImplementedIn` (a joined value read as
  one text), relative links and whole paths in text, and refuses a malformed list, missing
  moved files or a path that stays missing.
- **TR-21 Equivalence and identities.** `equivalence` exports each side with the Pilot and
  compares every named element by meaning; a citation of the model in the tracked files
  that resolved on the base and not on the head is a difference, except a name citation of
  a fixture reader below `tools/sysml/tests/` of its own fixture package. A name written in a
  comment, in Markdown or in product code resolves as the Pilot resolves it (imports, aliases
  and re-exports followed). In the string literals of test and tool code (as TR-22 reads
  them) a name is a lookup citation and resolves on a side only where that side declares the
  element under that qualified name: a whole qualified name in a string, and a composed name,
  each string literal that is a name or a relative qualified name (not starting with a top
  package) joined to each lookup prefix of the file. A lookup prefix is a qualified name
  ending in `::` whose first segment is a top package, followed by a `${` or `{` placeholder
  (`{{` is none) or by the end of its string. A composed name is cited at the literal's line
  only when the base declares it. A file whose strings cannot be read adds no lookup
  citation. Exit 0 equivalent, 1 differences, 2 cannot compare. `identities` lists each FR, CL and TC identity of two
  revisions as unchanged, moved, changed, added or removed.
- **TR-22 History in comments.** `traces` reads every tracked `.rs`, `.js`, `.cjs`, `.mjs`,
  `.css`, `.html`, `.py`, `.ps1`, `.java`, `.sysml`, `.toml`, `.yml` and `.md` file below
  `server/` (not `server/third-party/`), `client/`, `crates/`, `tests/`, `tools/` and `fixtures/`, the
  workflows of `.github/workflows/` that are no `harness_paths` of
  `harness/project/config.yaml`, and `README.md`, `Cargo.toml`, `server/Cargo.toml` and
  `rust-toolchain.toml`. A comment (line, block and doc comments, Python comments and
  docstrings, PowerShell `#` and `<# #>`, CSS and HTML comments, TOML and YAML `#`) and
  Markdown prose hold no issue pointer, date or change story (`history in a comment: issue
  pointer <text>`, `history in a comment: date <text>`, `history in a comment: change story
  <text>`). The string literals of test and tool code (below `tests/`, `server/tests/`,
  `tools/`, `fixtures/` and `crates/*/tests/`, the `*_tests.rs` and `*_test.rs` files below
  `server/` and `crates/`, and the `tests.rs` files below `crates/`: Rust
  strings and raw strings, JavaScript quoted and template strings, Python strings, PowerShell
  strings and here-strings), Markdown code spans and fenced code blocks, and the names of Rust
  and Python test functions hold no issue pointer (`issue pointer in a string: <text>`,
  `issue pointer in Markdown code: <text>`, `issue pointer in a test name: <name>`). An issue
  pointer is `#` and digits, not right after `&` or `#` and not followed by a letter or
  digit; `<repo>#N` and `<owner>/<repo>#N`, a name of letters, digits, `.`, `_` and `-`;
  `issue`, `cr` or `pr` in any letter case, then at most one of ` `, `-`, `_` and `#`, then
  digits, neither right after nor followed by a letter or digit; `review`, a space and six or
  more digits. Of two forms that match one text, the longer is the fault. A date is
  `YYYY-MM-DD`. A change story is, in any letter case, `formerly`, `previously`, `no longer`,
  `any more`, `anymore`, `as before`, `used to`, `originally`, `retired`, `legacy`, `was
  changed`, `were changed`, `red on the parent`, `review finding`, `finding N`, `round N`,
  `operator grill`, `operator decision`, `coordinator decision`, `coordinator's decision`,
  `live defect` or `live finding`. A test name holds no `issue`, `cr` or `pr` joined to a
  number directly or by `_`. Not read: the text of a URL and of a Markdown link target,
  JavaScript regular-expression literals (one token each, quotes inside included), the other
  strings, data files and `server/third-party/`. `tools/sysml/comment-exceptions.json` is a
  JSON array of `{"path": ..., "text": ..., "kind": ...}`, kind `D1` (an epoch or calendar
  constant the code computes with), `D2` (a version of an external specification or data
  source), `D3` (a date of the test's own data), `M` (a model term), `S` (a data string
  holding a pointer form) or `I` (a pointer whose rule depends on an open issue's state); an
  entry exempts every occurrence of its exact text in its own file. Refused at the line of the
  entry's opening brace: an entry that exempts nothing (`comment exception unused: <path>
  <text>`) and a malformed entry (`comment exception malformed: <reason>`), at line 1 a list
  that is no JSON array; refused by path, a file that is not UTF-8 (`source not UTF-8`), and
  at its line a text its reader cannot read (`source not readable: <reason>`).
- **TR-23 Code proof listings.** The three commands of the code proof read one revision:
  - `tests <rev>` prints one line per product test of the commit `<rev>` names, sorted,
    and exits 0; a test that occurs twice is printed twice, and no line holds a path. A
    Rust line is `rust <function name>`, for every function under `#[test]` or
    `#[tokio::test…]` (`#[ignore]` included) in every `.rs` file below the source roots. A Node line is `node <title>`, for every call of `test`, `it`,
    `test.skip`, `test.only`, `test.todo` or `.test` (a subtest) whose first argument is a
    string or template literal, in the files named `*.test.js`, `*.test.cjs` or
    `*.test.mjs` below those roots; a quoted title is its value with its escapes resolved,
    a template title is written as between the backticks, `${…}` unexpanded and a line
    break written `\n`. A `.test(` call whose first argument is no literal is a RegExp test
    and not listed. A Python line is `python <Class>.<name>` for a `def test_…` or `async
    def test_…` directly in a class body and `python <name>` for one at module level, in
    the tracked `test_*.py` files outside `tools/sysml/` and outside the `harness_paths`
    of that revision's `harness/project/config.yaml`. Comments, strings and JavaScript
    regular-expression literals are not read.
  - `check <rev>` runs every check of `check` on the revision's files: the revision's
    model, sources, `tools/sysml/architecture-oracle.json` and
    `tools/sysml/comment-exceptions.json`, the identity history (TR-15) against `git
    merge-base <rev> main`, and for TR-22 the revision's tracked files and its
    `harness_paths`. Its output and exit codes are those of `check`. Only the running
    tool's own code and the toolchain cache are not taken from the revision.
  - `traces <rev>` runs every check of `traces` on the revision's files, as `check <rev>`
    reads them. When they pass it prints the trace listing and exits 0: one line per
    identity, FR then CL then TC, each in identity order, with no path and no model file
    key. `<FR|CL> <state> requires <ID,… or -> assumes <ID,… or -> cases <TC,… or -> link
    <L>`, `<L>` being `own <file names>` (the sorted, comma-joined file names of the
    requirement's own `@ImplementedIn` modules), `part <name>` (the part or connection
    definition its code comes from, TR-13) or `none`, `<state>` in the words of the form;
    `TC-nnn-nnn level <n> verifies <ID,…> tests <T>`, `<T>` the sorted, `; `-joined
    inventory lines of the tests that prove the case (TR-14) or `-`. On a fault it prints
    the fault lines and exits 2, with no listing.
  - They read the revision with git into a temporary folder that is gone when the command
    ends, never a working-tree file, staged or untracked, and write nothing into the
    repository: no checkout, no index change. Without a revision, `check` and `traces`
    read the working tree as above; `tests` without a revision is refused.
  - Refused with exit 2, `SysML check failed: <message>` and nothing on stdout: an unknown
    revision (`unknown revision: <rev>`), a Node `test(` or `it(` whose title is no
    literal (`unreadable test name: <path>:<line>`), and a source its reader cannot read
    (`source not readable: <path>:<line>: <reason>`).
- **TR-24 The product knows no test (testing standard, Test tools; Rust pack, Ports are
  traits).** `test-hooks` lists the product files that hold a test item, a test switch or a
  hook:
  - It reads the working tree: the tracked files (`git ls-files`) present on disk, and the
    model files below `docs/sysml/`. It writes nothing and runs no Java, no Pilot and no
    network access. The product files are the tracked code modules (every `*.rs` below
    `server/src/` and every one an `@ImplementedIn` of the model names, but `*_tests.rs`,
    `tests.rs` and a module declared only under
    `#[cfg(test)]` or from a test file, and every `*.js` below `client/`), except
    any file named `*_test.rs`.
  - It prints each product file holding at least one form below: one path per line,
    relative and `/`-separated, sorted, each path once, and exits 0 with or without paths.
    With `--lines` it prints one line per form found, `<path>:<line>: <form>: <text>`,
    sorted by path and line, `<line>` the first line of the form, and exits 0. `<form>` is
    one of `cfg test`, `test file declared`, `debug_assertions`, `doc(hidden)`,
    `environment`, `CommonJS export`, `process.env`, `unread global`, `unread member`;
    `<text>` is the attribute, call or name found.
  - Comments (line, block and doc comments), strings, raw strings, template strings and
    JavaScript regular-expression literals are not read, with the readers of TR-22. An
    attribute is read whole across line breaks; CRLF and LF read alike.
  - Test predicates (Rust). A cfg predicate is the predicate of `#[cfg(…)]`, `#![cfg(…)]`
    or `cfg!(…)`, or the first argument of `#[cfg_attr(…)]`; it names `test` when the word
    `test` stands in it. Listed (`cfg test`): every predicate naming `test`, except the
    attributes of a test-file declaration: `cfg(not(test))`, `cfg(any(windows, test))`, an
    inline `#[cfg(test)] mod tests { … }`, and `#[cfg(test)]` on a field, function,
    statement, `use` or `impl`. A test-file declaration is a `mod <name>;` item, of any
    visibility and without a body, one of whose outer attributes is `#[cfg(test)]` or
    `#[cfg(all(…))]` with `test` as a direct argument, and which resolves to a file named
    `tests.rs`, `*_tests.rs` or `*_test.rs`: by `#[path = "…"]` relative to the declaring
    file's folder, otherwise as `rust_modules` finds it. Every outer attribute of that item
    belongs to the declaration and is not listed (`#[path]`, a second
    `#[cfg(not(debug_assertions))]`, `cfg(all(test, not(debug_assertions)))`). A `mod
    <name>;` with a test predicate that resolves to a file not named as a test file is
    listed (`cfg test`); a `mod <name>;` that resolves to a test file without a test
    predicate among its attributes is listed (`test file declared`).
  - Build-profile branches (Rust). Listed (`debug_assertions`): every predicate in which the
    word `debug_assertions` stands, except the attributes of a test-file declaration. Not
    listed: `debug_assert!`, `debug_assert_eq!` and `debug_assert_ne!`.
  - Hidden items (Rust). Listed (`doc(hidden)`): every `doc` attribute holding `hidden`,
    whatever the item's visibility.
  - Environment reads (Rust). A read is a call of `env::var`, `env::var_os`, `env::vars` or
    `env::vars_os`, whatever path stands before `env::`; the macro `env!` or `option_env!`;
    or a `use` that imports one of those four functions from `std::env`. Each is listed
    (`environment`) unless its first argument is a string literal naming a product
    variable: a name that stands as a whole word in the text of a model file below
    `docs/sysml/`, or, for `env!` and `option_env!` only, a name that begins with
    `CARGO_PKG_`. Always listed: `vars`, `vars_os`, a name that is not a literal, and the
    `use`.
  - Client modules (`*.js` below `client/`). Listed (`CommonJS export`): `module.exports`,
    an assignment to `exports.<name>`, and `typeof module` or `typeof exports`. Listed
    (`process.env`): every `process.env`. Listed (`unread global`): an assignment
    `window.<name> =` or `globalThis.<name> =` when no client file holds `window.<name>` or
    `globalThis.<name>` other than as the target of an assignment; an `=` that is part of
    `==`, `===` or `=>` is no assignment. Listed (`unread member`): when the value assigned
    is an object literal, directly or as the argument of `Object.freeze(`, each of its
    members (shorthand or key) that no client file reads as `<global>.<member>` or
    `<global>?.<member>` after `window.` or `globalThis.`. A read in a test, a tool or a
    file outside `client/` does not count; a read through another variable (`const c =
    window.x; c.load()`) is not recognised, so the member stays listed.
  - The exception list `tools/sysml/product-knows-no-test.txt`: comment lines (`#`), each
    giving the reason of an exception, and one path per line, each with a comment naming its
    forms. Its paths are exactly what `test-hooks` prints (TV-253, the TestSuite
    `product-knows-no-test`). TR-22 does not read `.txt` files, so a reason is not refused
    as history.
  - Refused with exit 2, `SysML check failed: <message>` and nothing on stdout: a product
    file that is not UTF-8 (`source not readable: <path>:1: source not UTF-8`), a source
    its reader cannot read (`source not readable: <path>:<line>: <reason>`), no git work
    tree, or git failing.
  - Limits: the command finds forms, not intent. Not found: a function only tests call; a
    visibility widened for tests; a custom `--cfg` or a Cargo feature; a client switch read
    from storage or the URL.

- **TR-25 Links between requirements.** Each `require` and `assume` of a requirement names
  a declared requirement (`<ID> <require|assume> <target>: names no requirement`) and binds
  its subject and each of its `in ref`s by `in :>> <name> = ...` (`unbound <names>`);
  neither stands in a DesignGoal nor names one, but for the `require` of a need (an FR), which
  may name a DesignGoal (`a DesignGoal`); no `require` runs in a
  circle (`require in a circle: <ID> requires ... requires <ID>`). The links are read as the
  modelling skill's `model_links.py` reads them. In the marks form a link without any `in
  :>>` stands where the required requirement has no `in ref` and its subject's type (the
  definition it resolves to) is the requirer's subject's type; any other link binds.

- **TR-26 Dead definitions.** A definition that no other element of the model names is
  dead (`definition named nowhere: <name>`). Its name counts wherever it stands in the model
  text but its own declaration, docs included; a definition that specializes another (`:>`,
  `specializes`) is named through its supertype; a `metadata def` waits for its first use.

- **TR-27 Model names read.** Each model name a code or test file of the source roots
  that names a reader of TR-20 reads resolves by the
  readers' rules: the one model file whose package is the first segment, then each segment
  declared once in the body before it (`model name the readers cannot resolve: <name>
  (<reason>)`, the reason in the readers' words). A name is a string literal that is a whole
  qualified name. A literal `Package::Element::` that a placeholder of a parameter of its
  enclosing helper ends (a Rust `{feature}`, a JavaScript `${name}`) is a prefix, joined to
  each literal a call of the helper passes in that parameter, a literal compared with `==`
  or `!=` left out; a helper its own file never calls is looked for in the other files of its
  language. A name built at run time (a call passing no literal, a placeholder inside a name,
  a helper nobody calls) is a note on stderr, `model name built at run time: <text>`.

- **TR-28 ConnectionCarriers (marks form).** The root is TR-09's: the one concrete part
  definition that no part usage types. A ConnectionCarrier is a connection definition that
  declares an `end port` redefining nothing, or one that specializes a ConnectionCarrier and
  redefines none of its ends (a kind of it, as CAT of RadioControlCarrier). A connection's own
  definition specializes its ConnectionCarrier and redefines its ends (`:>>` or `redefines`
  on an `end`). Each connection the root owns is typed by a connection definition
  (`connection of the root typed by no connection definition: <name>`) that is no
  ConnectionCarrier (`connection of the root typed by a ConnectionCarrier: <name> :
  <definition>`) and that specializes exactly one: of the definitions its head names after
  `:>` or `specializes`, exactly one is a ConnectionCarrier (`connection of the root typed by
  a connection definition that specializes no ConnectionCarrier: <name> : <definition>`,
  `connection of the root typed by a connection definition that specializes <n>
  ConnectionCarriers: <name> : <definition> (<carriers>)`). A ConnectionCarrier is specialized
  by as many definitions as use it. A carrier type is a ConnectionCarrier or a connection
  definition that specializes one. A connection below the root, as inside one program, is
  typed by no carrier type (`carrier below the root: <name> : <definition>`), and no part,
  item or port is typed by one (`<part|item|port> typed by a carrier type: <name> :
  <type>`). Without one root the rule finds nothing; TR-09 refuses it.

- **TR-29 Ontology (marks form).** `docs/sysml/ontology.yaml`, written by hand, exists
  (`ontology missing`), is YAML (`ontology not readable: <reason>`) and a mapping of terms
  (`ontology is no mapping`), each key once in the text (`term stated twice: <term>`), each
  entry a mapping (`entry is no mapping: <term>`) of the fields group, is, for, limits, not,
  specializes, has, replaces, also and source only (`unknown field: <term>: <field>`), each
  once (`field stated twice: <term>: <field>`). `group` is thing, value or act (`group is
  not thing, value or act: <term>: <group>`); `group` and `is` are present (`entry without
  group: <term>`, `entry without is: <term>`). group, is, for, limits, also and source are
  strings (`field is no string: <term>: <field>`); not, specializes, has and replaces are
  lists of strings (`field is no list of strings: <term>: <field>`). Each member of `not`,
  `has` and `specializes` names another key (`names no term: <term>: <field>: <member>`,
  `names its own entry: <term>: <field>`); `specializes` and `has` run in no circle
  (`<field> in a circle: <term> <field> ... <field> <term>`). A fault stands at the line of
  its key or field.

## Meaning and limits of semantic validation

`tools/sysml/Validate.java` calls the pinned Pilot's `SysMLInteractive` API, including its
parser, name resolution and Xtext semantic validator, on all model files as one graph.
With `--inventory` it also lists the resolved deployment from the one package-level part
usage, with `--inventory-definition` from the one concrete part definition that no part
usage types (TR-09), and the inputs of the rules
(`PART`, `REF`, `PORT`, `ITEM`, `EDGE`, `CONN`, `ELEM` with each definition's features and
doc, `IITEM`, `PITEM`, `OUTSIDE`, `MEMBER`, `SUBJECT`, `WHERE`). Successful validation is no
execution of modelled behaviour and no proof that the code meets the model.

## Tests

Each test of `tools/sysml/tests/` names its `TV` and rule in its docstring. The suites that
run them are those of `harness/project/suites/`.

<!-- TV table -->

| TV | Rule | Test | What it shows |
|---|---|---|---|
| TV-003 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_oracle_then_check_accepts_the_finished_form | `oracle` writes the fixture's parts, ports and connections; `check`'s comparison then passes with the fixture's counts; `oracle` again leaves the file. |
| TV-004 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_other_about_text_is_accepted | the oracle's free `about` text does not take part in the comparison. |
| TV-005 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_each_oracle_entry_removed_is_refused | each entry of the written oracle, removed alone, is refused. |
| TV-006 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_removed_connection_is_refused | a connection the oracle lists, removed from the model, is refused. |
| TV-007 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_wrong_port_type_is_refused | a port typed otherwise than the oracle lists is refused: the conjugate turns its items' directions, another definition is another port definition. |
| TV-008 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_wrong_item_type_is_refused | an item of another type than the oracle's contract is refused. |
| TV-009 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_unlisted_part_port_and_connection_are_refused | a part, a port or a connection the oracle does not list is refused. |
| TV-010 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_fixed_rules_hold_whatever_the_oracle_lists | a second deployment and a view that adds a part are refused, by `check` and by `oracle`, which then leaves the file as it was. |
| TV-011 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_missing_inventory_is_refused | a validator output without the resolved inventory is refused. |
| TV-012 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_missing_or_malformed_oracle_file_is_refused | the comparison refuses a missing or malformed oracle file whole. |
| TV-013 | TR-09 | `test_architecture_oracle.py` OracleCommandTests.test_oracle_then_check_round_trip | `oracle` writes the deployment and prints each addition; the comparison passes; `oracle` again leaves the file; an added connection is refused until `oracle` lists it. |
| TV-014 | TR-09 | `test_architecture_oracle.py` OracleCommandTests.test_each_edit_prints_its_change_line | one edit at a time, each followed by `oracle`: exactly the line written before the run. |
| TV-015 | TR-09 | `test_architecture_oracle.py` OracleCommandTests.test_refused_model_leaves_the_file | a model the fixed rules or the Pilot refuse leaves the oracle file as it was, absent or present; no other command creates or changes it. |
| TV-016 | TR-09 | `test_architecture_oracle.py` OracleCommandTests.test_fixed_rules_on_the_deployment | the inventory starts at the one package-level part usage; the fixed rules refuse none, two, or a view that adds a part. |
| TV-017 | TR-09 | `test_architecture_oracle.py` OracleCommandTests.test_outside_port_joined_to_a_function | an outside thing's port joined to a function passes; unjoined, `oracle` prints the removed connection and the comparison refuses the port. |
| TV-035 | TR-01 | `test_canonical_authority.py` AuthorityTests.test_model_files_and_no_fsd_make_sysml_the_authority | a model file below `docs/sysml` and no FSD make the model the authority. |
| TV-036 | TR-01 | `test_canonical_authority.py` AuthorityTests.test_each_fault_of_the_authority_is_refused | no model folder, a folder without model file, and an FSD beside the model are each refused with their message. |
| TV-037 | TR-01 | `test_canonical_authority.py` AuthorityTests.test_model_file_naming_the_fsd_is_refused | a model file that names the FSD as a source is refused with its key. |
| TV-038 | TR-11 | `test_clauses_and_cases.py` ClauseTests.test_requirements_and_cases_of_the_form_are_accepted | requirements and cases with subject and title, cases verifying in their objective, and a target requirement without case are accepted. |
| TV-040 | TR-11 | `test_clauses_and_cases.py` ClauseTests.test_each_fault_of_a_requirement_or_case_is_refused | a requirement or case without subject, a requirement without title, a case verifying outside its objective and an implemented requirement without case are each refused with their line. |
| TV-041 | TR-13 | `test_code_links.py` CodeLinkTests.test_clause_inherits_its_part_link | a clause without its own code link inherits its part definition's; an FR whose subject has no part link needs none. |
| TV-042 | TR-13 | `test_code_links.py` CodeLinkTests.test_own_link_wins | a requirement's own code link wins over its part's. |
| TV-043 | TR-13 | `test_code_links.py` CodeLinkTests.test_each_fault_of_a_code_link_is_refused | a link on an action definition, two inherited candidates and a delivered clause without link are refused with their lines. |
| TV-050 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e2_doc_character | E2: doc character. |
| TV-051 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e3_dropped_element | E3: dropped element. |
| TV-052 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e4_changed_target | E4: changed target. |
| TV-053 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e5_value_multiplicity_rename | E5: value multiplicity rename. |
| TV-054 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e6_reference_resolving_to_another_element | E6: reference resolving to another element. |
| TV-055 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e7_move_listed_and_equivalent | E7: move listed and equivalent. |
| TV-056 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e8_citations_outside_the_model | E8: citations outside the model. |
| TV-057 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e15d_fixture_reader_exempts_only_its_declared_package | E15 d: a fixture reader's citations of its own package are exempt, of another package not. |
| TV-058 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e15e_other_files_keep_p6 | E15 e: a file outside tools/sysml/tests/, or one declaring no package, keeps P6. |
| TV-059 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e9_cannot_compare | E9: cannot compare. |
| TV-060 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12_each_mutation_is_named | E12: each mutation is named. |
| TV-061 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12o_values_swapped_between_same_named_owners | E12 o: values swapped between same named owners. |
| TV-062 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12s_same_named_owners_pair_by_their_members | E12 s: same named owners pair by their members. |
| TV-063 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12p_member_moved_between_same_named_owners | E12 p: member moved between same named owners. |
| TV-064 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12q_expose_is_compared | E12 q: expose is compared. |
| TV-065 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e12r_comment_outside_any_package | E12 r: comment outside any package. |
| TV-066 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e13_equal_same_named_elements_pair_in_their_package | E13: equal same named elements pair in their package. |
| TV-067 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_e14_changed_element_leaves_its_equal_namesake_paired | E14: changed element leaves its equal namesake paired. |
| TV-068 | TR-21 | `test_equivalence.py` IdentityTests.test_e10a_one_identity_of_each_status | E10 a: one identity of each status. |
| TV-069 | TR-21 | `test_equivalence.py` IdentityTests.test_e15_link_following_a_moved_file | E15: link following a moved file. |
| TV-070 | TR-21 | `test_equivalence.py` IdentityTests.test_e15_guard_link_retargeted_to_another_file | E15: guard link retargeted to another file. |
| TV-071 | TR-21 | `test_equivalence.py` IdentityTests.test_e10b_real_revisions_list_the_union | E10 b: real revisions list the union. |
| TV-072 | TR-21 | `test_equivalence.py` RealHistoryTests.test_e1_divided_requirements_are_equivalent | E1: divided requirements are equivalent. |
| TV-073 | TR-21 | `test_equivalence.py` ReaderRecognitionTests.test_r_real_readers_of_this_repository | R-real: the architecture tests' fixture trees are fixture readers of the packages they declare. |
| TV-074 | TR-21 | `test_equivalence.py` MarkedCommitTests.test_e11_marked_commits_against_their_first_parent | E11: marked commits against their first parent. |
| TV-078 | TR-12 | `test_fr_status.py` StatusTests.test_each_fr_and_each_state_is_counted | two FRs of two states, one requiring a target and an implemented requirement, are each listed and counted. |
| TV-079 | TR-12 | `test_fr_status.py` StatusTests.test_requiring_an_undeclared_requirement_still_prints | an FR that requires an undeclared requirement (a TR-25 fault) is listed with that requirement in no state. |
| TV-080 | TR-12 | `test_fr_status.py` StatusTests.test_status_lines_name_each_fr_with_its_counts | status prints each FR's BuildStatus with the states of what it requires, an assumed requirement not counted, then the counts of the FRs. |
| TV-081 | TR-12 | `test_fr_status.py` StatusTests.test_fr_without_its_status_is_refused | an FR that states no BuildStatus is refused. |
| TV-082 | TR-15 | `test_identity_history.py` IdentityHistoryTest.test_kept_and_new_identities_are_accepted | a kept identity with changed text and a new identity are accepted. |
| TV-083 | TR-15 | `test_identity_history.py` IdentityHistoryTest.test_used_identity_declared_again_is_refused | an identity of an earlier commit that the merge base does not declare is refused when declared again, with other text and with its old text; the fault names the commit of the main branch that removed it. |
| TV-084 | TR-15 | `test_identity_history.py` NoMainBranchTest.test_history_without_main_is_unavailable | a repository without a `main` branch gives no identity history. |
| TV-089 | TR-20 | `test_markers.py` MarkerListingTests.test_markers_lists_every_marker_by_key_and_line_with_counts_by_kind | every marker of a WstxModelNotes kind is listed by key and line, then the counts by kind; a binding, a doc and a string are not markers. |
| TV-090 | TR-20 | `test_markers.py` MarkerListingTests.test_markers_lists_a_joined_value_as_one_text | a marker value of literals joined by `+` is listed as one text. |
| TV-091 | TR-20 | `test_markers.py` MarkerListingTests.test_markers_refuses_a_kind_that_is_not_a_wstxmodelnotes_kind | a kind that no WstxModelNotes `metadata def` declares is refused and nothing is listed. |
| TV-092 | TR-20 | `test_markers.py` MarkerListingTests.test_markers_without_a_wstxmodelnotes_file_lists_none | without a file of package WstxModelNotes there is no kind and no marker. |
| TV-093 | TR-01 | `test_markers.py` MarkerListingTests.test_markers_needs_the_model_as_the_one_authority | `markers` refuses a model beside an active FSD, and a model folder without a model file, and writes nothing. |
| TV-094 | TR-10 | `test_catalog.py` CatalogTests.test_forms_are_read_into_the_catalog | the FR with its require and assume, the clauses with their states and own link, and the cases with their targets and levels are read; a title may hold an escaped quote and stand on the next line. |
| TV-095 | TR-10 | `test_catalog.py` CatalogTests.test_duplicate_identity_is_refused | an identity declared twice is refused. |
| TV-096 | TR-10 | `test_catalog.py` CatalogTests.test_wrong_kind_is_refused | a clause declared as a verification and a case declared as a requirement are refused. |
| TV-097 | TR-10 | `test_catalog.py` CatalogTests.test_unreadable_form_is_refused | a definition, a typed declaration and a quoted name with an identity are refused. |
| TV-098 | TR-10 | `test_catalog.py` CatalogTests.test_case_without_a_declared_requirement_to_verify_is_refused | a case that verifies an undeclared requirement, a case, or nothing is refused. |
| TV-102 | TR-20 | `test_catalog.py` StatedTests.test_states_and_bindings_are_read_once_each | a state with package names and a code link of joined literals naming two modules are read. |
| TV-103 | TR-20 | `test_catalog.py` StatedTests.test_each_fault_of_a_state_or_binding_is_refused | a missing, unknown, repeated or unread BuildStatus, a repeated, unread or missing code link, and a case that states either are refused. |
| TV-104 | TR-20 | `test_paths.py` PathRewriteTests.test_file_renames_rewrite_every_form_and_nothing_else | file renames rewrite @ImplementedIn, relative links and whole paths in text, and nothing that is not a whole path; a model file without a renamed path is not written; a second run is refused. |
| TV-105 | TR-20 | `test_paths.py` PathRewriteTests.test_folder_rename_rewrites_paths_below_it_only | a folder rename rewrites the paths below the folder, not the folder named alone nor a name that only begins like it. |
| TV-106 | TR-20 | `test_paths.py` PathRewriteTests.test_each_literal_of_a_joined_value_is_rewritten | the paths of every literal of a value joined by `+` are rewritten and checked. |
| TV-107 | TR-20 | `test_paths.py` PathRewriteTests.test_a_joined_value_is_one_path | a joined value is one value: a path that ends at `::` in one literal, or that is split inside by `+`, is read and rewritten as one path. |
| TV-108 | TR-20 | `test_paths.py` PathRewriteTests.test_unchecked_strings_are_rewritten_but_not_checked | a binding the catalog does not check is rewritten but refuses nothing. |
| TV-109 | TR-20 | `test_paths.py` PathRewriteTests.test_refusals_write_nothing | a malformed list, a missing moved file or a path that stays missing is refused with its faults and nothing is written. |
| TV-110 | TR-20 | `test_paths.py` PathRewriteTests.test_real_model_rewrites_a_moved_client_file_and_traces_keep_their_verdict | on the real model of the last revision whose model names code (`CODE_REVISION`), every path of a moved client file is rewritten, nothing outside the model is written, and `traces` gives the verdict it gave before the move; the repository is not written. |
| TV-111 | TR-12 | `test_real_model_catalog.py` RealModelStatusTests.test_status_on_this_tree_prints_each_fr_of_the_catalog_with_its_status | `status` on this tree prints each FR of the catalog with its declared BuildStatus and the states of the requirements it requires, then the counts, in the words of the model's form. |
| TV-112 | TR-10 | `test_real_model_catalog.py` RealModelPackageTests.test_this_tree_is_accepted | the catalog accepts this tree and finds an FR; in the notes form the FRs' file holds the package WstxRequirements and every FR. |
| TV-113 | TR-09 | `test_real_model_structure.py` RealModelStructureTests.test_check_on_this_tree_passes_every_model_rule | `check` on this tree prints the architecture line and then the model rules' line for every model file. |
| TV-114 | TR-09 | `test_reference_target.py` ReferenceTargetTests.test_nested_and_absolute_forms_give_equal_reference_rows | a reference written from the root and one written from its enclosing usage give equal REF rows, rooted at the deployment. |
| TV-115 | TR-02 | `test_sysml.py` ValidatorTests.test_actual_pilot_rejects_files_that_stitch_invalid_syntax | files that only stitch into valid syntax are refused, each named. |
| TV-116 | TR-02 | `test_sysml.py` ValidatorTests.test_actual_pilot_resolves_complete_graph_and_keeps_file_diagnostics | file order hides neither a valid reference nor its diagnostic. |
| TV-117 | TR-02 | `test_sysml.py` ValidatorTests.test_actual_pilot_accepts_valid_and_rejects_syntax_and_reference | the Pilot accepts a valid model and refuses a syntax error and an unresolved name. |
| TV-118 | TR-02 | `test_sysml.py` ValidatorTests.test_missing_tool_never_reports_semantic_pass | a missing Java or JAR never reports a semantic pass. |
| TV-119 | TR-02 | `test_sysml.py` ValidatorTests.test_empty_or_corrupt_cached_library_is_refused | an empty or corrupt cached library is refused. |
| TV-120 | TR-14 | `test_tags.py` TagTests.test_tags_of_one_and_two_cases_are_accepted | a tag of one case and a tag of two cases joined by a comma, with or without their kinds, are accepted. |
| TV-121 | TR-14 | `test_tags.py` TagTests.test_each_tag_outside_the_form_is_refused | a tag naming an FR, a clause, shorthand, an issue number, added text, an unknown kind or two kinds, and a tag on no test are refused with its line. |
| TV-122 | TR-14 | `test_tags.py` TagTests.test_tag_naming_an_undeclared_case_is_refused | a tag naming a case the model does not declare is refused with its line. |
| TV-123 | TR-19 | `test_catalog.py` LevelTests.test_levels_of_a_case_are_read | each level 1 to 4 of a case is read, with or without package names; a verification definition may state one. |
| TV-124 | TR-19 | `test_catalog.py` LevelTests.test_each_fault_of_a_level_is_refused | a case without level or with two, a level outside 1 to 4 or of another form, and a level on a requirement or a part definition are refused. |
| TV-144 | TR-16 | `test_values.py` ValuesTest.test_every_way_of_verifying_is_accepted | constants with expressions, `200.`, a rounded Real and `from_millis`; `A::F`, `B::F` and `a::F`, `b::F` in one module; a module `F`; a JavaScript `D.F`; a literal, wire name with a run of capitals and a special wire name, variable and command field found: all accepted. |
| TV-145 | TR-16 | `test_values.py` ValuesTest.test_unequal_constant_is_refused | a constant unequal to its model value is refused. |
| TV-146 | TR-16 | `test_values.py` ValuesTest.test_element_its_code_does_not_hold_is_not_compared | a constant, literal, wire name or variable its code does not hold is not compared and gives no fault. |
| TV-149 | TR-16 | `test_values.py` ValuesTest.test_name_twice_is_a_note | a value with two candidates, or whose only module `F` stands where another value of that name has its code, gives a note line and no fault. |
| TV-150 | TR-16 | `test_values.py` ValuesTest.test_constant_outside_its_code_is_not_compared | an unequal `D::F` or `d::F` outside its code, `D::F` on a type `D` its code does not declare and `F` in a `mod` named after no owner are not compared and give no fault. |
| TV-151 | TR-18 | `test_writing_rules.py` WritingRulesTest.test_accepted | a doc, a named comment, a date, a quoted name with an underscore, values joined between words or at `; ` and a line of 100 characters are accepted. |
| TV-152 | TR-18 | `test_writing_rules.py` WritingRulesTest.test_negatives | each way to break the writing rules is refused with its one fault line. |
| TV-155 | TR-18 | `test_writing_rules.py` WritingRulesTest.test_real_model_writing | the real model `docs/sysml` meets the writing rules. |
| TV-163 | TR-22 | `test_comments.py` CommentRuleTest.test_this_repository | `traces` on this repository passes and every exception entry is used. |
| TV-164 | TR-22 | `test_comments.py` CommentRuleTest.test_accepted | one fixture per syntax with present-tense comments, tags, identities, a licence header, a WSJT-X reference, a URL, `#[test]`, a raw string, a regular expression, a CSS colour, callsigns, a timed test name, strings of product code, a third-party file, a harness workflow and one exception entry of each kind gives no fault. |
| TV-165 | TR-22 | `test_comments.py` CommentRuleTest.test_pointer_in_each_comment_syntax | `#N` in a comment of each syntax is refused at its line. |
| TV-166 | TR-22 | `test_comments.py` CommentRuleTest.test_each_pointer_form_in_a_comment | each further pointer form in a comment, in letter-case variants, is refused with its text; `PR #N` and `Issue #N` with the text `#N`. |
| TV-167 | TR-22 | `test_comments.py` CommentRuleTest.test_pointer_in_a_test_or_tool_string | a pointer in each string syntax and at each place of test and tool code, and in a Markdown code span and fenced block, is refused. |
| TV-168 | TR-22 | `test_comments.py` CommentRuleTest.test_pointer_in_a_test_name | a Rust or Python test function whose name joins issue, cr or pr to a number is refused with its name. |
| TV-169 | TR-22 | `test_comments.py` CommentRuleTest.test_date_in_a_comment | a date in a comment of each reader, and a date with its time, is refused. |
| TV-170 | TR-22 | `test_comments.py` CommentRuleTest.test_change_story_in_a_comment_and_in_prose | each word and phrase of the change-story list, in lower, upper and mixed case, at line start and mid-line, is refused in a comment and in Markdown prose. |
| TV-171 | TR-22 | `test_comments.py` CommentRuleTest.test_pointer_after_a_url | a pointer after a URL on the same line is refused; the URL's digits are not. |
| TV-172 | TR-22 | `test_comments.py` CommentRuleTest.test_exception_holds_only_its_file_and_text | a listed date in another file, and a second trigger on the listed line, are refused. |
| TV-173 | TR-22 | `test_comments.py` CommentRuleTest.test_unused_exception | an exception entry that matches nothing is refused at its line. |
| TV-174 | TR-22 | `test_comments.py` CommentRuleTest.test_malformed_exception | an entry without path or text or with a kind outside D1, D2, D3, M, S, I, and a list that is no JSON array, are refused. |
| TV-175 | TR-22 | `test_comments.py` CommentRuleTest.test_source_not_utf8 | a read file that is not UTF-8 is refused by its path; so is a text its reader cannot read. |
| TV-176 | TR-22 | `test_comments.py` CommentRuleTest.test_each_place_read | `#N` in a comment is refused at each place read. |
| TV-177 | TR-23 | `test_code_proof.py` InventoryTests.test_tv177_rust_lines | `#[test]`, both `#[tokio::test(...)]` forms, an ignored test, a `pub async fn` test and two `parses` in two modules give exactly their lines; a test attribute in a comment, a string or a raw string, a plain fn and a file outside the roots give none. |
| TV-178 | TR-23 | `test_code_proof.py` InventoryTests.test_tv178_node_lines | each call form gives its title, a template as written; a two-line template is written with `\n`; comments, strings, regular expressions, `describe`, a file not named `*.test.*` and a file outside the roots give none. |
| TV-179 | TR-23 | `test_code_proof.py` InventoryTests.test_tv179_unreadable_node_title | a `test(` or `it(` whose title is a variable is refused with its line and prints nothing; `x.test(name)` is no test and not refused. |
| TV-180 | TR-23 | `test_code_proof.py` InventoryTests.test_tv180_python_lines | module-level and class-body tests give their lines, a nested def and a helper none; the model tool's tests, a harness path, a file not named `test_*.py` and an untracked file give none. |
| TV-181 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv181_working_tree_is_not_read; `test_revision_check.py` RevisionCheckTests.test_tv181_check_does_not_read_the_working_tree | after a test is added and one removed, a clause's state edited and an untracked test and model file added, `tests` and `traces` at the revision print what they printed; the status, the stash list and the temporary folder are unchanged. |
| TV-182 | TR-23 | `test_code_proof.py` InventoryTests.test_tv182_move_keeps_the_inventory | moving a Rust, a Node and a Python test to other files keeps the inventory; a rename drops the base line, a removal leaves a base line out, a duplicate adds one. |
| TV-183 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv183_trace_listing | two FRs (one requiring, one requiring and assuming), three clauses (own link, link through a part definition, none) and three cases (a Rust test with a kinded tag, two Node tests named by tag and by title, none) print exactly their eight lines; a test that names no case prints none. |
| TV-184 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv184_move_keeps_the_listing | a linked module moved with the model's paths updated, a file of proving tests and a proving test moved: the listing is the same. |
| TV-185 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv185_each_change_differs | each change of a trace (state, verified clause, test name, a `Proves:` tag, own link file, part link, a requirement an FR requires, require or assume, case level), its own commit, leaves a base line out. |
| TV-186 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv186_trace_faults_at_a_revision | a TR-13 or TR-14 fault at the revision prints its fault line and no listing, while the working tree passes; a clean revision passes while the working tree holds the fault. |
| TV-187 | TR-23 | `test_revision_check.py` RevisionCheckTests.test_tv187_model_check_at_a_revision | a clean revision passes while the working tree has a writing-rule fault; the revision with that fault fails while the working tree is clean; an identity `main` dropped and the revision declares again is refused, accepted at a revision before the drop. |
| TV-188 | TR-23 | `test_code_proof.py` TraceListingTests.test_tv188_refusals | an unknown revision is refused by each form and `tests` without one; a raw string without its end is a source `tests` cannot read. |
| TV-189 | TR-23 | `test_code_proof.py` ThisRepositoryTests.test_tv189_this_repository; `test_revision_check.py` RevisionCheckTests.test_tv189_check_head | `tests HEAD` lists one `rust` line per test attribute of the source roots and `node` lines of every `tests/*.test.cjs`, none for a product without tests; `traces HEAD` lists every FR, CL and TC of the catalog; `tests` passes at HEAD^. |
| TV-190 | TR-23 | `test_code_proof.py` ThisRepositoryTests.test_tv190_traces_without_a_revision | `traces` without a revision prints its summary line on this repository. |
| TV-191 | TR-02 | `test_sysml.py` ValidatorRunTests.test_limit_is_600_seconds | the Pilot run is started with a time limit of 600 s. |
| TV-192 | TR-02 | `test_sysml.py` ValidatorRunTests.test_command_line_and_pass_unchanged | the Pilot's command line is unchanged, and stdout and the exit code are the process's pass. |
| TV-193 | TR-02 | `test_sysml.py` ValidatorRunTests.test_duration_line_after_a_pass | after a pass, stderr holds exactly one duration line whose value is the run's duration; stdout holds none. |
| TV-194 | TR-02 | `test_sysml.py` ValidatorRunTests.test_duration_line_after_a_validation_error | after a validation error the duration line is printed once, the error line on stdout, and the exit code is 1. |
| TV-195 | TR-02 | `test_sysml.py` ValidatorRunTests.test_duration_line_without_the_completion_marker | a pass without the completion marker prints the duration line, then the missing marker, and exits 2. |
| TV-196 | TR-02 | `test_sysml.py` ValidatorRunTests.test_no_duration_line_when_the_validator_does_not_start | a missing tool and a missing model file print no duration line and exit 2 with their message. |
| TV-197 | TR-02 | `test_sysml.py` ValidatorRunTests.test_timeout_is_no_model_fault | a run past the limit prints the duration line, then `validator timed out after 600 s` as the last line, exits 2 and reports no model fault. |
| TV-198 | TR-02 | `test_sysml.py` ValidatorRunTests.test_timeout_names_the_limit_in_force | a lowered limit is the limit the duration line and the timeout message name. |
| TV-199 | TR-02 | `test_sysml.py` ValidatorRunTests.test_timeout_in_oracle_keeps_the_oracle_file | `oracle` with the Pilot run timing out exits 2 with the timeout message and leaves the oracle file byte for byte. |
| TV-200 | TR-02 | `test_sysml.py` ValidatorRunTests.test_export_run_unchanged | the Pilot export keeps its 900 s limit and its 1 GB heap and prints no duration line. |
| TV-201 | TR-02 | `test_real_model_structure.py` RealModelStructureTests.test_check_on_this_tree_prints_one_validator_duration | `check` on this tree passes and prints exactly one validator duration line with the limit 600 s, on stderr only. |
| TV-202 | TR-02 | `test_sysml.py` ValidatorRunTests.test_traces_prints_no_duration_line | `traces` starts no Pilot and prints no duration line. |
| TV-203 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_l1_javascript_template_prefix | L1: a JavaScript template prefix joined to a literal cites the moved element. |
| TV-204 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_l2_rust_format_prefix | L2: a Rust format prefix joined to a literal, below server/tests/ and in a *_tests.rs module. |
| TV-205 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_l3_python_prefix_and_joined_string | L3: a Python f-string prefix and a prefix ending its string, each joined to a literal. |
| TV-206 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_l4_deeper_prefix_and_relative_name | L4: a deeper prefix and a relative qualified name give the composed line. |
| TV-207 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_l5_declared_not_imported | L5: a lookup name is judged by declaration, a comment by resolution. |
| TV-208 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n1_updated_reader | N1: readers rewritten to the new package cite nothing stale. |
| TV-209 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n2_nothing_declared | N2: a joined name declared on neither side is no citation. |
| TV-210 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n3_not_a_prefix | N3: other text after `::`, a comment and an escaped brace are no prefix. |
| TV-211 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n4_not_test_or_tool_code | N4: the strings of product code hold no lookup prefix. |
| TV-212 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n5_fixture_reader | N5: a lookup of a fixture reader's own package is exempt, of another package not. |
| TV-213 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_n6_whole_name_not_joined | N6: a literal that is a whole qualified name is not joined to a prefix. |
| TV-214 | TR-21 | `test_equivalence.py` ReaderRecognitionTests.test_head_against_itself_has_no_stale_citation | HEAD against itself reads its citations once and has no stale citation. |
| TV-245 | TR-24 | `test_product_knows_no_test.py` AcceptedTests.test_tv245_accepted_forms | test-file declarations, forms in comments and strings, product variables, debug_assert!, forms in test, tool and fixture files and read client globals print nothing, with and without --lines, exit 0. |
| TV-246 | TR-24 | `test_product_knows_no_test.py` TestPredicateTests.test_tv246_test_predicates | each test predicate added to a passing product file lists exactly that file; a test file declared without a test predicate is `test file declared`. |
| TV-247 | TR-24 | `test_product_knows_no_test.py` BuildProfileTests.test_tv247_build_profile_branches | each predicate naming debug_assertions is listed alone. |
| TV-248 | TR-24 | `test_product_knows_no_test.py` HiddenItemTests.test_tv248_hidden_items | a doc attribute holding hidden is listed, public or private. |
| TV-249 | TR-24 | `test_product_knows_no_test.py` EnvironmentTests.test_tv249_environment_reads | each read of a variable the model does not name, each vars read, a name that is no literal and the use of an environment function is listed alone; the reads of WSTX_UNNAMED pass once the model names it. |
| TV-250 | TR-24 | `test_product_knows_no_test.py` ClientTests.test_tv250_client_modules | CommonJS exports, process.env, a global no client file reads and an object member no client file reads through its global are each listed alone. |
| TV-251 | TR-24 | `test_product_knows_no_test.py` OutputTests.test_tv251_paths_and_lines; `test_product_knows_no_test.py` OutputTests.test_tv251_files_not_read | one sorted path per file, one line per form at its first line, exit 0 with and without findings. |
| TV-252 | TR-24 | `test_product_knows_no_test.py` RefusalTests.test_tv252_refusals | a product file in Latin-1, a raw string without its end and a folder with no git work tree exit 2 with their message and an empty stdout. |
| TV-253 | TR-24 | `test_product_knows_no_test.py` ThisRepositoryTests.test_tv253_this_repository_matches_its_exception_list | test-hooks on this repository prints exactly the paths of tools/sysml/product-knows-no-test.txt. |
| TV-254 | TR-01 | `test_canonical_authority.py` AuthorityTests.test_dangling_documentation_link_is_refused | a Markdown link of a model file to a missing file is refused; one to an existing file or a web page stands. |
| TV-255 | TR-14 | `test_tags.py` TagTests.test_tags_give_the_tests_of_each_case | a Rust test proves the cases of its tag, by its function name; a JavaScript test those of its tag and of its title, by its title. |
| TV-256 | TR-09 | `test_architecture_integrity.py` ArchitectureIntegrityTests.test_item_with_two_types | a command typed by its own item and, through `commands`, by StationCommand stands in the oracle with both types joined by `,` and the comparison passes; a type list with an empty or unqualified name, a space or another shape is refused whole. |
| TV-257 | TR-16 | `test_values.py` ValuesTest.test_wire_name_in_the_snake_form | a wire name is found in the form `WstxStationLink::WireNames` writes: a run of capitals is one word, its last capital begins the next word where a small letter follows, digits stay with the word before them, and the special names keep their own form; the general rule's other forms are not taken. |
| TV-258 | TR-25 | `test_links.py` LinkTests.test_links_of_the_form_are_accepted | a require and an assume that bind the subject of a declared requirement are accepted; an assume may close a circle; a need may require a DesignGoal. |
| TV-259 | TR-25 | `test_links.py` LinkTests.test_each_fault_of_a_link_is_refused | a link to an undeclared requirement, a link that leaves the subject or an `in ref` unbound, a link from a DesignGoal, a link to one but for a need's `require`, and a circle of `require` are each refused with their line; a need may require a DesignGoal. |
| TV-260 | TR-25 | `test_links.py` LinkTests.test_real_model_links | the links of the real model `docs/sysml` meet the rule in the model's form. |
| TV-261 | TR-26 | `test_named_definitions.py` DeadDefinitionTests.test_named_definitions_are_accepted | a definition named as a type or in a doc, the variants that specialize a supertype (`:>`, `specializes`) and an unused metadata definition are accepted. |
| TV-262 | TR-26 | `test_named_definitions.py` DeadDefinitionTests.test_each_dead_definition_is_refused | a definition named nowhere but in its own declaration, of each kind, and one whose only use is removed, are each refused with their line. |
| TV-263 | TR-26 | `test_named_definitions.py` DeadDefinitionTests.test_real_model_has_no_dead_definition | the real model `docs/sysml` holds no dead definition. |
| TV-264 | TR-16 | `test_values.py` ValuesTest.test_unbuilt_value_is_not_compared | an unequal value whose own element states `@BuildStatus` partial, or whose definition states it target, is a known difference and gives no fault. |
| TV-265 | TR-16 | `test_values.py` ValuesTest.test_built_or_unrelated_status_lets_no_difference_stand | an unequal value whose element states `@BuildStatus` implemented, or whose sibling element alone states partial, is refused. |
| TV-266 | TR-27 | `test_model_names.py` ModelNameTests.test_every_read_form_resolves | a whole literal, a Rust format prefix joined to each literal its helper is passed (an if/else included, a compared literal left out), a helper called only in another file, a JavaScript template prefix, a quoted segment and a redefined name all resolve; a file without a reader is not read. |
| TV-267 | TR-27 | `test_model_names.py` ModelNameTests.test_each_unresolved_name_is_listed_in_one_run | a missing package, a missing element, a missing feature joined through a Rust or a JavaScript helper or through a helper of another file, and a name declared twice are each refused with file and line; all of one run are listed at once. |
| TV-268 | TR-27 | `test_model_names.py` ModelNameTests.test_a_name_built_at_run_time_is_a_note | a helper passed a variable, a placeholder inside a name and a helper nobody calls are notes with file and line, not faults and not hidden. |
| TV-269 | TR-01 | `test_marks_form.py` FormTests.test_tv269_form_by_the_marks_package | a model that declares `WstxMarks` is read in the marks form; one that declares it and a notes package, or none, is refused by each command that reads the model, exit 2, with its reason. |
| TV-270 | TR-02 | `test_marks_form.py` FormTests.test_tv270_files_go_to_the_pilot_in_key_order | the model files go to the Pilot in key order; `needs/Requirements.sysml` is not put first. |
| TV-271 | TR-10, TR-19 | `test_marks_form.py` CatalogTests.test_tv271_marks_catalog_is_read | the BuildProgress of each requirement, with or without package names, the own code link, the links, and the cases with their targets and levels are read. |
| TV-272 | TR-10, TR-19 | `test_marks_form.py` CatalogTests.test_tv272_each_fault_of_a_marks_state_is_refused | a requirement without BuildStatus, with a state of the notes form or an unknown one, a case stating a BuildStatus or a code link, and a level outside 1 to 4 are refused. |
| TV-273 | TR-11 | `test_marks_form.py` ClauseAndStatusTests.test_tv273_built_requirement_needs_a_case | a built requirement without a case is refused; a partial or planned one without case is accepted. |
| TV-274 | TR-12 | `test_marks_form.py` ClauseAndStatusTests.test_tv274_status_counts_planned_partial_and_built | `status` prints each FR with the states of what it requires in the words of the marks form, then the counts. |
| TV-275 | TR-13 | `test_marks_form.py` CodeLinkTests.test_tv275_code_comes_from_the_requirement_its_subject_or_the_part_above | the own link wins; else the subject's part or connection definition's; else the nearest part definition's above through part usages, a `ref` usage not counting; a planned clause needs none. |
| TV-276 | TR-13 | `test_marks_form.py` CodeLinkTests.test_tv276_each_fault_of_a_marks_code_link_is_refused | a link on an attribute definition, two candidates of a definition and its supertype, two part definitions above at one level, and a delivered clause held only by a `ref` usage are refused. |
| TV-277 | TR-23 | `test_marks_form.py` CodeLinkTests.test_tv277_trace_listing_in_the_marks_form | the trace listing prints the BuildProgress words and the link `own`, `part` with a part or connection definition, or `none`. |
| TV-278 | TR-14 | `test_marks_form.py` CodeLinkTests.test_tv278_tags_against_the_marks_catalog | a tag naming a case of the marks model is accepted; one naming an undeclared case is refused with its line. |
| TV-279 | TR-16 | `test_marks_form.py` ValueTests.test_tv279_values_against_the_code_in_the_marks_form | an equal value is accepted, an unequal one refused; an element stating partial, or whose definition states planned, is a known difference; one stating built is not. |
| TV-280 | TR-20 | `test_marks_form.py` MarkerTests.test_tv280_markers_of_the_marks_package | `markers` lists the `WstxMarks` kinds but BuildStatus, ImplementedIn and CaseLevel; those three are refused as kinds. |
| TV-281 | TR-25 | `test_marks_form.py` LinkTests.test_tv281_unbound_link_of_one_subject_type_is_accepted | a `require` or `assume` without `in :>>` to a requirement of the requirer's subject type is accepted. |
| TV-282 | TR-25 | `test_marks_form.py` LinkTests.test_tv282_each_fault_of_a_marks_link_is_refused | an unbound link to another subject type or to a requirement with an `in ref`, a link naming no requirement, a link to a DesignGoal but for a need's `require`, and a circle of `require` are refused. |
| TV-283 | TR-28 | `test_marks_form.py` CarrierTests.test_tv283_carriers_of_the_form_are_accepted | the root's connections typed by their own definitions, each redefining the ends of its ConnectionCarrier, a direct specialization and one of an abstract ConnectionCarrier that two other definitions specialize too, are accepted, and so are a definition that specializes CAT, whose port ends are inherited, one written with `specializes` and a qualified name, one that also specializes a connection definition without port ends, and an inner connection without type. |
| TV-284 | TR-28 | `test_marks_form.py` CarrierTests.test_tv284_each_fault_of_a_carrier_is_refused | a root connection without type or typed by a part definition; one typed by a ConnectionCarrier directly (UDP, CAT) or by a definition that redefines no end of its carrier; one whose definition specializes no connection definition, only one without port ends, or two ConnectionCarriers; a connection inside the shack typed by a connection's own definition or by a ConnectionCarrier; and a part, an item and a port typed by a carrier type are each refused with their line. |
| TV-285 | TR-29 | `test_marks_form.py` OntologyTests.test_tv285_ontology_of_the_form_is_accepted | an ontology with every field, members naming other terms and a `replaces` naming a word is accepted. |
| TV-286 | TR-29 | `test_marks_form.py` OntologyTests.test_tv286_each_fault_of_the_ontology_is_refused | each fault of TR-29 is refused with its line. |
| TV-287 | TR-28, TR-29 | `test_marks_form.py` OntologyTests.test_tv287_check_adds_carriers_and_ontology_in_the_marks_form_only | `check`'s rules of the model text hold the carrier and ontology faults in the marks form and none in the notes form. |
| TV-288 | TR-09 | `test_a_marks_root.py` MarksRootTests.test_tv288_root_definition_oracle_and_comparison | the marks-form inventory starts at the one concrete part definition no part usage types; `oracle` writes it and the comparison passes; an abstract part definition and an unused connection definition are no root. |
| TV-289 | TR-09 | `test_a_marks_root.py` MarksRootTests.test_tv289_fixed_rules_on_the_root_definition | the fixed rules of the marks form refuse no root part definition and two, each naming the count and the definitions found, and a view that adds a part. |
| TV-290 | TR-02, TR-09, TR-14, TR-28 | `test_marks_form.py` OnePassTests.test_tv290_every_fault_of_a_run_in_one_pass | a tag naming an undeclared case stops neither `traces` nor `check`: each prints it beside the run's other faults (a code link; the oracle's difference or, after a Pilot refusal, `Semantic validation failed`; the faults of the model text) and exits 2 with the count of all. |
| TV-291 | TR-10 | `test_marks_form.py` CatalogTests.test_tv291_each_entry_at_its_declaration_line_after_a_comment_of_several_lines | a comment of several lines above the declarations leaves each entry at the line of its declaration. |
| TV-292 | TR-09 | `test_a_marks_root.py` MarksRootTests.test_tv292_one_root_that_is_not_the_oracles | in the marks form, one root part definition that is not the oracle's root is refused with both names, not as a count. |
| TV-293 | TR-10, TR-20 | `test_catalog.py` StatedTests.test_tv293_binding_below_each_source_root | a code link to a file below each source root, `crates/` included, is read; one to a file outside them is refused. |
| TV-294 | TR-14 | `test_tags.py` TagTests.test_tv294_tags_below_crates | below `crates/` a tag of the form gives the tests of its cases, a tag outside the form is refused with its line, and so is one naming an undeclared case. |
| TV-295 | TR-23 | `test_code_proof.py` InventoryTests.test_tv295_rust_lines_below_crates | a test attribute in a crate's source and in its `tests/` folder gives its line. |
| TV-296 | TR-27 | `test_model_names.py` ModelNameTests.test_tv296_names_below_crates | a model name a file below `crates/` reads resolves, and a missing one is refused with its file and line. |
| TV-297 | TR-21 | `test_equivalence.py` SyntheticEquivalenceTests.test_tv297_citations_below_crates | below `crates/` a Rust format prefix joined to a literal in a crate's `tests/` folder and in a *_tests.rs module, and a comment, each cite the moved element. |
| TV-298 | TR-16 | `test_values.py` ValuesTest.test_tv298_values_against_a_module_below_crates | a Rust module outside `server/src/` that a part definition's `@ImplementedIn` names is the part's code: its equal constants are accepted, an unequal one is refused. |
| TV-299 | TR-16 | `test_values.py` ValuesTest.test_tv299_constant_on_a_unit_struct | `D::F` on a unit struct `D` is compared: equal is accepted, unequal refused. |
| TV-300 | TR-24 | `test_product_knows_no_test.py` OutputTests.test_tv300_modules_below_crates | a module below `crates/` that an `@ImplementedIn` names is a product file: its form is listed and its Latin-1 source refused; a module below `crates/` that none names is not read. |
