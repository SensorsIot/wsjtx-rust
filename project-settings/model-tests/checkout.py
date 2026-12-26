"""The model tool of the harness in use, set as this checkout's ProductSpecificHarness sets it, for the tests
of this checkout's own SysmlModel and history."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
TOOL = Path(os.environ["HARNESS_PATH"]) / "core/skills/sysml-authoring/scripts/sysml.py"


def load(name: str):
    """sysml.py loaded as the module `name`; it reads the ProductSpecificHarness of this checkout."""
    spec = importlib.util.spec_from_file_location(name, TOOL)
    tool = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tool)
    return tool


def run(*argv: str) -> tuple[int, list[str], str]:
    """(exit code, stdout lines, stderr with `\\n` line ends) of the tool as a process in this
    checkout."""
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    result = subprocess.run([sys.executable, str(TOOL), *argv], cwd=ROOT, capture_output=True, env=env, timeout=900)
    return (result.returncode, result.stdout.decode("utf-8", "replace").splitlines(),
            result.stderr.decode("utf-8", "replace").replace("\r\n", "\n"))
