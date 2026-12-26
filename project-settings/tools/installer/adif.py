"""The QSOs of an ADIF file, only as far as an install counts and compares them.

Task: count the QSOs of a log file and tell one from another
Used by: module
"""
import re

TAG = re.compile(rb"<([A-Za-z0-9_]+)(?::(\d+)(?::[^<>]*)?)?>")


def records(data):
    """The records of an ADIF file's bytes, each {NAME: bytes}. A value is as long as its tag says."""
    found, current, at = [], {}, 0
    while tag := TAG.search(data, at):
        at = tag.end()
        name = tag.group(1).upper().decode("ascii")
        if tag.group(2) is not None:
            length = int(tag.group(2))
            current[name] = data[at:at + length]
            at += length
        elif name == "EOH":
            current = {}
        elif name == "EOR":
            found.append(current)
            current = {}
    return found


def qso(record):
    """What tells one QSO from another: the station worked, the minute, the band and the mode. The own callsign is
    left out: a record may name none and gets one when the program divides its old log among the callsigns."""
    def of(name):
        return record.get(name, b"").strip().upper()
    return of("CALL"), of("QSO_DATE"), of("TIME_ON")[:4], of("BAND"), of("SUBMODE") or of("MODE")


def lacking(logs, others):
    """How many QSOs the files of `logs` hold, each counted once, that none of `others` holds. Both are lists of
    the files' bytes."""
    def held(files):
        return {qso(r) for data in files for r in records(data)}
    return len(held(logs) - held(others))
