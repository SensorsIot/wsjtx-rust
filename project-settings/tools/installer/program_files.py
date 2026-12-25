"""The files of the installed version, and those of the version before it.

Task: put a version's files in the place of another's
Used by: module

The program file goes first and comes last: while its folder holds a mixture, there is nothing that
could be started. version.json names the files that stand beside it.
"""
import json
import os
import time
from pathlib import Path

from .kept_files import put
from .places import PROGRAM, SCRIPTS, VERSION, version_file
from .record import write_whole

WAITING = PROGRAM + ".new"      # the program file until the rest of its version stands
TRIES, PAUSE = 20, 0.5          # Windows holds a program file for a moment after its program ended


def _persist(act, *arguments):
    for left in range(TRIES - 1, -1, -1):
        try:
            return act(*arguments)
        except PermissionError:
            if not left:
                raise
            time.sleep(PAUSE)


def _remove(folder):
    """Remove the version in the folder, the program file first."""
    _persist((folder / PROGRAM).unlink, True)
    said = version_file(folder)
    for name in (WAITING, *(said["files"] if said else ()), VERSION):
        _persist((folder / Path(name).name).unlink, True)


def _copy(source, target):
    """Copy the version in `source` to `target`, the program file last."""
    _persist(put, source / VERSION, target / VERSION)
    for name in (*version_file(source)["files"], PROGRAM):
        _persist(put, source / Path(name).name, target / Path(name).name)


def keep_previous(places):
    """Keep a copy of the installed version."""
    _remove(places.previous)
    _copy(places.program_folder, places.previous)


def place(places, built, commit, before_program):
    """Put the version built in the place of the installed one. `before_program` is called when only the program file
    is missing."""
    folder = places.program_folder
    _remove(folder)
    others = [*built.libraries, *(Path(__file__).with_name(name) for name in SCRIPTS)]
    said = {"commit": commit, "version": built.version, "files": [path.name for path in others]}
    write_whole(folder / VERSION, json.dumps(said, indent=1).encode("utf-8"))
    for path in others:
        _persist(put, path, folder / path.name)
    _persist(put, built.program, folder / WAITING)
    before_program()
    _persist(os.replace, folder / WAITING, folder / PROGRAM)


def restore_previous(places):
    """Put the version before the installed one back in its place."""
    _remove(places.program_folder)
    _copy(places.previous, places.program_folder)


def remove(places):
    """Leave no version installed."""
    _remove(places.program_folder)
