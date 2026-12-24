"""How a run of the install tool ends.

Task: name the ends of a run
Used by: module
"""

DONE = 0       # the commit is installed and answers
FAILED = 1     # failed; the installed version may have been replaced and put back
NOT_NOW = 3    # `wait_exits` of config.yaml: the installed version is not replaced


class NotNow(Exception):
    """A reason to wait: the next attempt may find it gone."""


class Failed(Exception):
    """The run failed, for the reason in its text."""


class NotProven(Exception):
    """A program that was started does not pass its startup proof."""


class Unreachable(Exception):
    """Nothing answers there, or what answers is not the one expected."""


class Unreadable(Exception):
    """An answer that is not of the form expected."""
