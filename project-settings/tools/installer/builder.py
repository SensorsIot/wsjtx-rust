"""The build of the released program from one commit, in a checkout of the tool's own.

Task: build the program of a commit
Used by: module

The checkout and what cargo built stay for the next build, also after one that was stopped.
"""
import os
import re
import subprocess
import tomllib
from dataclasses import dataclass
from pathlib import Path

from .outcome import Failed, NotNow
from .places import PROGRAM

FORM = re.compile(r"^const FORM_NUMBER: i64 = (\d+);", re.M)
GIT_LIMIT = 300         # seconds one git command gets


@dataclass(frozen=True)
class Built:
    program: Path
    libraries: tuple        # the paths of the DLLs the program needs beside it
    version: str            # as "Installed apps" names it
    form_number: int        # of the settings' files


class Builder:
    def __init__(self, repository, work, clock):
        self.repository, self.work, self.clock = Path(repository), Path(work), clock
        self.source, self.target = self.work / "source", self.work / "target"

    def build(self, commit, until):
        """The Built program of the commit. NotNow where it is not built before `until`."""
        self.work.mkdir(parents=True, exist_ok=True)
        self._check_out(commit)
        environment = {**_environment(), "WSJT_RUST_SOURCE_COMMIT": commit, "CARGO_TARGET_DIR": str(self.target)}
        log = self.work / "build.log"
        with log.open("wb") as out:
            build = subprocess.Popen(self.command(), cwd=self.source, env=environment, stdin=subprocess.DEVNULL,
                                     stdout=out, stderr=subprocess.STDOUT,
                                     creationflags=subprocess.BELOW_NORMAL_PRIORITY_CLASS | subprocess.CREATE_NO_WINDOW)
            try:
                ended = build.wait(timeout=max(0, until - self.clock.now()))
            except subprocess.TimeoutExpired:
                raise NotNow("the build does not end in its time; the next attempt goes on from what is built") from None
            finally:
                if build.poll() is None:
                    subprocess.run(["taskkill", "/T", "/F", "/PID", str(build.pid)], capture_output=True, check=False)
                    build.wait()
        if ended:
            lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
            error = next((line for line in lines if line.startswith("error")), f"cargo ended with {ended}")
            raise Failed(f"the build fails: {error} (the whole of it: build.log in the tool's work folder)")
        return self._built(commit)

    def command(self):
        return ["cargo", "build", "--release", "--locked", "-p", "wsjt-rust-shack", "--bin", "wsjt-rust"]

    def _built(self, commit):
        found = FORM.search((self.source / "crates/settings/src/kept_form.rs").read_text(encoding="utf-8"))
        if not found:
            raise Failed("the form number of the settings' files is not found in the commit")
        with (self.source / "crates/shack/Cargo.toml").open("rb") as file:
            version = tomllib.load(file)["package"]["version"]
        if not isinstance(version, str):        # `version.workspace = true`
            with (self.source / "Cargo.toml").open("rb") as file:
                version = tomllib.load(file)["workspace"]["package"]["version"]
        release = self.target / "release"
        return Built(release / PROGRAM, tuple(sorted(release.glob("*.dll"))), f"{version}+{commit[:12]}", int(found[1]))

    def _check_out(self, commit):
        """Make the checkout exactly the commit's files."""
        if not (self.source / ".git").exists():
            # A clone that was cut off stands under the other name and is made anew.
            waiting = self.work / f"source-{os.getpid()}"
            self._git("clone", "--quiet", "--shared", "--no-checkout", str(self.repository), str(waiting))
            waiting.rename(self.source)
        (self.source / ".git" / "index.lock").unlink(missing_ok=True)      # of a checkout that was cut off
        self._git("-C", str(self.source), "checkout", "--quiet", "--force", "--detach", commit)
        self._git("-C", str(self.source), "clean", "-ffdxq")

    def _git(self, *arguments):
        try:
            done = subprocess.run(["git", "-c", "core.hooksPath=/dev/null", *arguments], env=_environment(),
                                  stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
                                  creationflags=subprocess.CREATE_NO_WINDOW, timeout=GIT_LIMIT, check=False)
        except (OSError, subprocess.TimeoutExpired) as e:
            raise Failed(f"git does not answer: {type(e).__name__}") from e
        if done.returncode:
            raise Failed("the commit cannot be checked out: " + " ".join(done.stderr.split())[-300:])


def _environment():
    """The environment without what git and cargo would take over from the caller."""
    return {name: value for name, value in os.environ.items()
            if not name.upper().startswith("GIT_") and name.upper() not in ("CARGO_TARGET_DIR", "RUSTFLAGS",
                                                                            "WSJT_RUST_SOURCE_COMMIT")}
