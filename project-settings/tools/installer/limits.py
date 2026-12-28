"""The time each step of an install gets, in seconds.

Task: keep every install inside the harness's time limit
Used by: module

The harness ends the command after `timeout_minutes` of config.yaml and counts that as a failed
install. TOTAL ends before it. A program is closed only while AFTER_CLOSING is left, so that every
step after the closing and the whole way back end before TOTAL; the build gets the time before that.
"""

TOTAL = 43 * 60
# The ordered end of a program. Its uploads to LoTW may hold it for 45 s for each callsign log, so more than two
# that reach that limit exceed CLOSE: an install then ends with "not now", and a way back stays unfinished.
CLOSE = 120
FILES = 90           # the copies, and the change of the program's files
START = 180          # from the start of a program until it passes its proof
RESERVE = 300        # kept free besides the steps
WAY_BACK = CLOSE + FILES + START
AFTER_CLOSING = CLOSE + FILES + START + RESERVE + WAY_BACK
QUESTIONS = 60       # the questions between the build and the closing
STATION = 30         # a program without a station by then has no radio, and its proof goes on without one
SAVING = 5           # how long a settings file may be away or held while the program replaces it
PAUSE = 1            # between two questions to a program that is starting or ending
ANSWER = 10          # one answer of a program
