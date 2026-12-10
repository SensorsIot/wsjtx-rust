"""Deploy one commit of the MainBranch: build or reuse its station package, then run the package's own install.

usage (Git Bash; the script itself is read from the commit, never from a working folder):
  set -o pipefail; git -C D:/Github/wsjtx-rust show <commit>:tools/deploy/station-update/make_package.py | python - <commit> [--dry-run]

The commit C must be on GitHub master and must stand there by the ShipBay. The FactoryRecord says
so: `record.py show --kind shipped` of the repository's harness (harness/general), run in the
repository, prints one JSON event per commit the ShipBay put on the MainBranch. C is deployed when
(a) a shipped event names C; or (b) G, the shipped commit nearest below C (an ancestor of C with
the fewest commits from G to C), is followed only by harness paths of G: every path of `git diff
--no-renames --name-only G C` is the harness checkout (the one submodule path that .gitmodules at G
names and that is a gitlink in G's tree, none when there are none or several), harness/project, or
one of the `harness_paths` of harness/project/config.yaml at G. The package's gate receipt
gate-receipt-<ver>.log holds the shipped events of C, or of G in case (b), where gates.json adds
`gated_commit` (G); the build is always C's.

It refuses with exit 1 before any folder is created or removed: a commit not on GitHub master; a
FactoryRecord that cannot be read (record.py fails, or prints a line that is no shipped event); no
shipped commit at or below C; and a diff from G to C with paths that are no harness paths (the
first 10 named).

The package lives in
<git common dir>/harness-parallel/resources/station-update/packages/<ver>/{package/, deploy/,
manifest.json, gates.json, gate-receipt-<ver>.log}, never in a working tree. A leftover
build folder <BUILD_ROOT>/<ver> of a stopped run is removed first. When the package folder
holds the commit's package it is reused; when its manifest names another commit it is
refused; when it holds no package of any commit (a failed or stopped attempt) it is removed.
When it is absent, the commit is exported with `git archive` into a clean directory on C: and
built there with `cargo build --release --locked -p wstx-rust`; a build that fails removes
both folders and prints the last lines of cargo's output. COPYING and every file under
server/third-party are copied from the exported commit into package/. The deploy mechanism
files (every file under tools/deploy/station-update/ but deploy-pins.sha256, and MECHANISM_FILES)
are copied from the export into deploy/<their path>; the manifest lists their SHA-256. Then the package's own
station-update.ps1 runs with -Manifest (and -DryRun for --dry-run); the command exits with
its exit code.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile

import yaml

REPO = r"D:\Github\wsjtx-rust"
BUILD_ROOT = r"C:\wstx-build"
MECHANISM_DIR = "tools/deploy/station-update"
# The deploy pins stand in the mechanism folder and are no mechanism file: they cannot pin themselves.
PINS = MECHANISM_DIR + "/deploy-pins.sha256"
MECHANISM_FILES = ("tools/deploy/agent-client.ps1", "tools/deploy/station-probe.ps1", "tools/deploy/live-page-check.ps1",
                   "tools/deploy/station-process.ps1")
POWERSHELL = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), r"System32\WindowsPowerShell\v1.0\powershell.exe")
USAGE = "usage: make_package.py <commit> [--dry-run]"
# The FactoryRecord's program in the repository's harness checkout.
RECORD = ("harness", "general", "core", "tools", "record.py")
FULL_ID = re.compile(r"[0-9a-f]{40}")
# The project's part of the harness and its configuration, as gate.py names them.
CONFIG_DIR = "harness/project"
CONFIG_FILE = CONFIG_DIR + "/config.yaml"
LISTED = 10


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True).stdout.strip()


def common_dir(repo):
    return git(repo, "rev-parse", "--path-format=absolute", "--git-common-dir")


def packages_root(repo):
    """The shared packages folder of the repository, outside every working tree."""
    return os.path.join(common_dir(repo), "harness-parallel", "resources", "station-update", "packages")


def shipped(repo):
    """[(event, its line)] of the ShipBay's shipped events in the FactoryRecord, in order; exits
    with the reason when the FactoryRecord cannot be read."""
    r = subprocess.run([sys.executable, os.path.join(repo, *RECORD), "show", "--kind", "shipped"], cwd=repo,
                       capture_output=True, encoding="utf-8", errors="replace")
    if r.returncode != 0:
        why = (r.stderr.strip().splitlines() or r.stdout.strip().splitlines() or [f"exit {r.returncode}"])[-1]
        sys.exit(f"refused: the FactoryRecord cannot be read: {why}")
    found = []
    for line in r.stdout.splitlines():
        if not line.strip():
            continue
        try:
            event = json.loads(line)
        except ValueError:
            event = None
        if not (isinstance(event, dict) and isinstance(event.get("commit"), str) and FULL_ID.fullmatch(event["commit"])
                and isinstance(event.get("issue"), int) and not isinstance(event["issue"], bool)):
            sys.exit(f"refused: the FactoryRecord cannot be read: no shipped event: {line.strip()[:120]}")
        found.append((event, line.strip()))
    return found


def admitted(repo, commit, events):
    """(G, its shipped events): the commit itself when the ShipBay shipped it, else the shipped
    commit nearest below it; exits when there is none."""
    if any(e["commit"] == commit for e, _ in events):
        return commit, [(e, line) for e, line in events if e["commit"] == commit]
    nearest = None
    for g in dict.fromkeys(e["commit"] for e, _ in events):
        if subprocess.run(["git", "-C", repo, "merge-base", "--is-ancestor", g, commit], capture_output=True).returncode:
            continue
        n = int(git(repo, "rev-list", "--count", f"{g}..{commit}"))
        if nearest is None or n < nearest[1]:
            nearest = (g, n)
    if nearest is None:
        sys.exit(f"refused: the FactoryRecord shows no commit of the ShipBay at or below {commit[:9]}")
    return nearest[0], [(e, line) for e, line in events if e["commit"] == nearest[0]]


def issues(events):
    return ", ".join(dict.fromkeys(f"#{e['issue']}" for e, _ in events))


def declared_path(x):
    """A `harness_paths` entry as git writes paths, or None when it is no valid entry (gate.py
    declared_path)."""
    if not isinstance(x, str) or x != x.strip() or "\\" in x or x.startswith("/"):
        return None
    parts = x.rstrip("/").split("/")
    return None if not x.rstrip("/") or any(q in ("", ".", "..") for q in parts) else "/".join(parts)


def declared(repo, rev):
    """The `harness_paths` of the configuration at rev; an unreadable configuration or an
    invalid declaration declares none (gate.py declared and harness_paths)."""
    r = subprocess.run(["git", "-C", repo, "show", f"{rev}:{CONFIG_FILE}"], capture_output=True)
    try:
        config = (yaml.safe_load(r.stdout.decode("utf-8")) if r.returncode == 0 else None) or {}
    except (yaml.YAMLError, UnicodeError):
        return []
    extra = (config.get("harness_paths") or []) if isinstance(config, dict) else []
    paths = [declared_path(x) for x in extra] if isinstance(extra, list) else [None]
    return [] if None in paths else paths


def harness_checkout(repo, rev):
    """The harness checkout at rev: the one submodule path that .gitmodules at rev names and
    that is a gitlink in rev's tree, or None when there are none or several."""
    r = subprocess.run(["git", "-C", repo, "config", "-z", "--blob", f"{rev}:.gitmodules", "--get-regexp",
                        r"^submodule\..*\.path$"], capture_output=True, text=True)
    named = [entry.split("\n", 1)[1] for entry in r.stdout.split("\0") if "\n" in entry] if r.returncode == 0 else []
    links = []
    for path in dict.fromkeys(named):
        entry = git(repo, "ls-tree", rev, "--", path)
        if entry.startswith("160000 ") and entry.endswith("\t" + path):
            links.append(path)
    return links[0] if len(links) == 1 else None


def harness_paths(repo, rev):
    """The harness paths of rev, as gate.py classifies a push against its base rev."""
    own = harness_checkout(repo, rev)
    return ([own] if own else []) + [CONFIG_DIR, *declared(repo, rev)]


def is_harness_path(path, prefixes):
    return any(path == x or path.startswith(x + "/") for x in prefixes)


def export(repo, commit, dest):
    """Extract the commit's tree (git archive, so its bytes, not a working folder's) into dest."""
    os.makedirs(dest)
    archive = dest + ".tar"
    subprocess.run(["git", "-C", repo, "archive", "--format=tar", "-o", archive, commit], check=True)
    with tarfile.open(archive) as t:
        t.extractall(dest, filter="data")
    os.remove(archive)


def mechanism_paths(src):
    """Every mechanism file of the export: the station-update folder but PINS, and MECHANISM_FILES."""
    paths = []
    for root, _, names in os.walk(os.path.join(src, *MECHANISM_DIR.split("/"))):
        for name in names:
            paths.append(os.path.relpath(os.path.join(root, name), src).replace(os.sep, "/"))
    return sorted(p for p in paths if p != PINS) + list(MECHANISM_FILES)


def copy_mechanism(src, out):
    """Copy the mechanism files from the export to out/deploy/<path>; returns their manifest list."""
    files = []
    for path in mechanism_paths(src):
        source = os.path.join(src, *path.split("/"))
        if not os.path.isfile(source):
            sys.exit(f"the commit has no {path}: the package would carry no deploy mechanism")
        dest = os.path.join(out, "deploy", *path.split("/"))
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        shutil.copyfile(source, dest)
        files.append({"path": path, "sha256": sha256(dest)})
    return files


def manifest_commit(out):
    """The commit the folder's manifest names, or None when the folder holds no package of any
    commit: no manifest.json, or one that is not a JSON object with a string source_commit."""
    try:
        with open(os.path.join(out, "manifest.json"), encoding="utf-8") as f:
            manifest = json.load(f)
    except (OSError, ValueError):
        return None
    named = manifest.get("source_commit") if isinstance(manifest, dict) else None
    return named if isinstance(named, str) else None


def remove_leftover(path):
    """Remove what a failed or stopped run left at path, or refuse when it cannot be removed."""
    try:
        shutil.rmtree(path)
    except OSError as e:
        sys.exit(f"refused: the leftover {path} cannot be removed: {e}")
    print(f"removed the leftover {path}", flush=True)


def build(commit, ver, out, receipt_lines, gated=None):
    """Build the package of the commit into out from its git archive export. The gate receipt
    holds the shipped events `receipt_lines`; a commit that rests on the shipped commit `gated`
    carries it in gates.json."""
    src = os.path.join(BUILD_ROOT, ver, "src")
    target = os.path.join(BUILD_ROOT, ver, "target")
    export(REPO, commit, src)
    # The station reports this commit itself (x-wstx-source-commit on GET /).
    env = dict(os.environ, CARGO_TARGET_DIR=target, CARGO_BUILD_JOBS="2", WSTX_SOURCE_COMMIT=commit)
    result = subprocess.run(["cargo", "build", "--release", "--locked", "-p", "wstx-rust"], cwd=src, env=env,
                            capture_output=True, encoding="utf-8", errors="replace")
    log = result.stdout + result.stderr
    if result.returncode != 0:
        # The run's own output is the failure's evidence: the last 10 lines of cargo, then the
        # failure line last, all on stdout.
        sys.stdout.reconfigure(errors="replace")
        for line in log.splitlines()[-10:]:
            print(line)
        print(f"release build failed (cargo exit {result.returncode})", flush=True)
        sys.exit(1)
    os.makedirs(out)
    with open(os.path.join(out, "build.log"), "w", encoding="utf-8") as f:
        f.write(log)
    exe = os.path.join(target, "release", "wstx-rust.exe")

    package = os.path.join(out, "package")
    # The licence files come from the exported commit itself: COPYING and every file under
    # server/third-party (notices travel with the copies, e.g. cty/LICENSE for cty.dat).
    sources = [("wstx-rust.exe", exe), ("COPYING", os.path.join(src, "COPYING"))]
    third = os.path.join(src, "server", "third-party")
    for root, _, names in os.walk(third):
        for name in sorted(names):
            full = os.path.join(root, name)
            rel = os.path.relpath(full, third).replace(os.sep, "/")
            sources.append(("third-party/" + rel, full))
    if not any(path.startswith("third-party/") for path, _ in sources):
        sys.exit("server/third-party is missing or empty in the commit: the package would ship no notices")
    files = []
    for path, source in sources:
        dest = os.path.join(package, path)
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        shutil.copyfile(source, dest)
        files.append({"path": path, "sha256": sha256(dest)})
    exe_hash = sha256(os.path.join(package, "wstx-rust.exe"))
    deploy_files = copy_mechanism(src, out)

    receipt = os.path.join(out, f"gate-receipt-{ver}.log")
    with open(receipt, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(receipt_lines) + "\n")
    toolchain = subprocess.run(["rustc", "--version"], capture_output=True, text=True).stdout.strip()
    gates = {
        "source_commit": commit,
        "artifact_sha256": exe_hash,
        "status": "passed",
        "prepush_passed": True,
        "gate_receipt": {"path": receipt, "sha256": sha256(receipt)},
    }
    if gated:
        gates["gated_commit"] = gated
    gates |= {
        "production_build_command": "cargo build --release --locked -p wstx-rust (clean git archive export on C:, CARGO_BUILD_JOBS=2, WSTX_SOURCE_COMMIT=<commit>)",
        "toolchain": toolchain,
    }
    gates_path = os.path.join(out, "gates.json")
    with open(gates_path, "w", encoding="utf-8") as f:
        json.dump(gates, f, indent=2)
    manifest = {
        "source_commit": commit,
        "artifact_sha256": exe_hash,
        "package_files": files,
        "deploy_files": deploy_files,
        "gate_receipt_path": gates_path,
        "gate_receipt_sha256": sha256(gates_path),
    }
    with open(os.path.join(out, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
    shutil.rmtree(os.path.join(BUILD_ROOT, ver), ignore_errors=True)


def main(argv):
    if len(argv) not in (1, 2) or argv[0].startswith("-") or argv[1:] not in ([], ["--dry-run"]):
        sys.exit(USAGE)
    dry_run = len(argv) == 2
    commit = git(REPO, "rev-parse", argv[0] + "^{commit}")
    ver = commit[:9]
    if subprocess.run(["git", "-C", REPO, "fetch", "-q", "origin", "master"]).returncode != 0:
        sys.exit("refused: git fetch of GitHub master failed")
    if subprocess.run(["git", "-C", REPO, "merge-base", "--is-ancestor", commit, "FETCH_HEAD"]).returncode != 0:
        sys.exit(f"refused: {ver} is not on GitHub master")
    gated, events = admitted(REPO, commit, shipped(REPO))
    if gated != commit:
        prefixes = harness_paths(REPO, gated)
        diff = git(REPO, "diff", "--no-renames", "--name-only", "-z", gated, commit).split("\0")
        other = [path for path in diff if path and not is_harness_path(path, prefixes)]
        if other:
            more = f" and {len(other) - LISTED} more" if len(other) > LISTED else ""
            sys.exit(f"refused: {ver} rests on {gated[:9]}, but these paths are no harness paths: "
                     + ", ".join(other[:LISTED]) + more)
        print(f"rests on {gated[:9]}, shipped by the ShipBay ({issues(events)}): harness paths only since", flush=True)
    else:
        print(f"shipped by the ShipBay: {ver} ({issues(events)})", flush=True)

    out = os.path.normpath(os.path.join(packages_root(REPO), ver))
    build_dir = os.path.join(BUILD_ROOT, ver)
    if os.path.exists(build_dir):
        remove_leftover(build_dir)
    if os.path.exists(out) and manifest_commit(out) is None:
        remove_leftover(out)
    if not os.path.exists(out):
        try:
            build(commit, ver, out, [line for _, line in events], gated if gated != commit else None)
        except BaseException:
            # A build that ends without its manifest leaves neither folder behind.
            shutil.rmtree(out, ignore_errors=True)
            shutil.rmtree(build_dir, ignore_errors=True)
            raise
        print(f"package {ver}: built {out}", flush=True)
    elif manifest_commit(out) == commit:
        print(f"package {ver}: reused {out}", flush=True)
    else:
        sys.exit(f"refused: {out} exists and holds no package of {commit}")

    station_update = os.path.join(out, "deploy", "tools", "deploy", "station-update", "station-update.ps1")
    args = ["-Manifest", os.path.join(out, "manifest.json")] + (["-DryRun"] if dry_run else [])
    run = subprocess.run([POWERSHELL, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                          station_update, *args])
    sys.exit(run.returncode)


if __name__ == "__main__":
    main(sys.argv[1:])
