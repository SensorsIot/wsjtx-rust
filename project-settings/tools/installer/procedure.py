"""The install of a version, its startup command, the one way back, and an install that was cut off.

Task: install a version on this PC and prove it
Used by: module

An install is recorded as unfinished before its first change and as finished after its last. Whatever
fails in between leads to the way back; what is cut off is settled by the next run from the record.
"""
from . import adif, former_files, kept_files, limits, program_files
from .former_station import SWITCH_OFF, TASK, FormerStation
from .outcome import Failed, NotNow, NotProven, Unreachable, Unreadable
from .places import PROGRAM
from .program_link import IMPORTED, NotGiven, ProgramLink, site_of
from .record import BEGUN, COPIED, REPLACING, RESTORED, STARTED, Record, write_whole
from .windows import is_installed

START_MENU = "it does not start by itself after a restart of the PC: start it by the Start menu entry wsjt-rust"
ANOTHER_RUNS = "a wsjt-rust runs that is not the installed one"


class Installer:
    def __init__(self, places, windows, builder, clock, say):
        """`say` takes the lines of the run; the report on this PC has more than they may tell."""
        self.places, self.windows, self.builder, self.clock, self._print = places, windows, builder, clock, say
        self.former = FormerStation(places.former, windows, clock)
        self.record, self.report = Record(places.record), []
        self.left = []          # the former values without a counterpart, in words
        self.began = clock.now()

    # The two commands

    def install(self, commit):
        """Install the commit. It ends without an error only when the commit is installed and answers."""
        if self.record.install:
            self._settle()
        if self._is_installed(commit):
            return
        # The build ends early enough for everything after it.
        built = self.builder.build(commit, self.began + limits.TOTAL - limits.AFTER_CLOSING - limits.QUESTIONS)
        previous = self.places.version()
        if previous is None:
            self._first(commit, built)
        else:
            self._next(commit, built, previous)

    def startup(self, commit):
        """Start the installed program where none runs, and prove that it is this commit's. It ends none."""
        if self.record.install:
            raise Failed("an install or its way back is not finished; the install command settles it")
        version = self.places.version()
        if version is None or version["commit"] != commit:
            raise Failed("this commit is not installed")
        if not self._running() and self._others():
            raise Failed(ANOTHER_RUNS)
        self._run_installed(commit)

    def runs_now(self):
        """Which station runs, for the end of a report."""
        version = self.places.version()
        if self._running():
            return f"wsjt-rust {version['version'] if version else ''} runs"
        if self._others():
            return ANOTHER_RUNS
        return "the former station runs" if self.former.process() else "no station runs"

    # What runs

    def _running(self):
        """The processes of the installed program."""
        return [p for p in self.windows.processes(PROGRAM) if is_installed(p, self.places)]

    def _others(self):
        return [p for p in self.windows.processes(PROGRAM) if not is_installed(p, self.places)]

    def _link(self):
        return ProgramLink(site_of(self.places.data))

    def _reasons(self):
        """Why no program of this product may be closed now."""
        if self._others():
            return [ANOTHER_RUNS]
        if not self._running():
            return []
        try:
            return self._link().reasons_to_wait()
        except (Unreachable, Unreadable) as e:
            return [f"the state of the running program cannot be read: {e}"]

    def _station_reasons(self):
        if self.former.process() is None:
            return []
        try:
            return self.former.reasons_to_wait()
        except (Unreachable, Unreadable) as e:
            return [f"{e}; you may end the former station yourself"]

    @staticmethod
    def _wait_for(reasons):
        if reasons:
            raise NotNow("not now: " + "; ".join(reasons))

    def _need_time(self):
        if self.began + limits.TOTAL - self.clock.now() < limits.AFTER_CLOSING:
            raise NotNow("not now: too little time is left for the steps after the closing and for the way back")

    def _ended(self, until):
        """Whether the installed program has ended before `until`."""
        while self._running():
            if self.clock.now() >= until:
                return False
            self.clock.sleep(limits.PAUSE)
        return True

    # A version that is installed

    def _is_installed(self, commit):
        """Whether the commit was installed before; then it runs and answers now."""
        version = self.places.version()
        if version is None or version["commit"] != commit:
            return False
        if self._running():
            try:
                named = self._link().source_commit()
                self._link().read("shack_closing")
            except (Unreachable, Unreadable) as e:
                raise NotNow(f"not now: the installed program does not answer: {e}") from e
            if named != commit:
                raise Failed("the running program names another commit than the installed one")
        else:
            self._wait_for([ANOTHER_RUNS] if self._others() else [])
            self._run_installed(commit)
        self.say("the commit is installed and answers")
        return True

    def _run_installed(self, commit):
        try:
            if not self._running():
                self._start()
            self._prove(commit, self.record.unusable_before)
        except NotProven as e:
            raise Failed(str(e)) from e

    def _start(self):
        """Start the installed program, and remember its process as one this tool started."""
        self.windows.start_program(self.places)
        if self.record.install:
            own = [[p.pid, p.created] for p in self._running()]
            self.record.note(own=self.record.install["own"] + own, answered=False)

    def _answered(self):
        if self.record.install and not self.record.install["answered"]:
            self.record.note(answered=True)

    def _prove(self, commit, unusable_before, receiving=False):
        """The startup proof; with `receiving` also that every station only receives. NotProven where it fails or does
        not pass in its time."""
        began, link = self.clock.now(), self._link()
        while True:
            if not self._running():
                raise NotProven("the program ended by itself after its start")
            try:
                named = link.source_commit()
                self._answered()
                if named != commit:
                    raise NotProven("the program that answers names another commit")
                log = link.read("log_file_read")
                if log == "read_error":
                    raise NotProven("the program cannot read its log")
                lost = sorted(set(link.read("unusable_saved")) - set(unusable_before))
                if lost:
                    raise NotProven(f"the program cannot use what it could before: {', '.join(lost)}")
                missing = "its log is not read yet" if log is None else None
                if receiving and not missing:
                    active = link.reasons_to_wait()
                    if active:
                        raise NotProven(f"the program does not only receive: {'; '.join(active)}")
                    if not link.stations() and self.clock.now() < began + limits.STATION:
                        missing = "no station is there yet"
                if not missing:
                    return
            except (Unreachable, Unreadable) as e:
                missing = str(e)
            if self.clock.now() >= began + limits.START:
                raise NotProven(f"the program does not pass its startup proof in its time: {missing}")
            self.clock.sleep(limits.PAUSE)

    # The two kinds of install

    def _next(self, commit, built, previous):
        """Replace an installed version."""
        self._wait_for(self._reasons())
        self._need_time()
        unusable = self.record.unusable_before
        if running := self._running():
            try:
                unusable = self._link().read("unusable_saved")
            except (Unreachable, Unreadable) as e:
                raise NotNow(f"not now: the state of the running program cannot be read: {e}") from e
        self._wait_for(self._reasons())         # once more, directly before the closing
        self.record.begin(commit, self.clock.stamp(), previous, unusable, takes_over=False, station=False)
        if running:
            self._link().close()
            if not self._ended(self.clock.now() + limits.CLOSE):
                self.record.close()
                raise NotNow("not now: the installed program does not end in its time; nothing is replaced")
        self._replace(built)

    def _first(self, commit, built):
        """Install the first version, and take over what the former station has."""
        self._wait_for(self._reasons())
        there = self.former.is_there()
        kept = kept_files.kept_in(self.places.data)
        takes_over = there and not self.record.taken_over and not kept
        self._list_found(there, kept)
        if takes_over and not self.former.profile.is_dir():
            raise Failed("the profile of the former station is not at its place; nothing is changed")
        task, runs = (self.former.task(), self.former.process()) if there else (None, None)
        if runs and task is None:
            raise Failed(f"the former station runs without its scheduled task {TASK}, so this tool could not start it"
                         " again; nothing is changed")
        if there:
            self._wait_for(self._station_reasons())
        self._need_time()
        station = task is not None and (task.enabled or runs is not None)
        self.record.begin(commit, self.clock.stamp(), None, self.record.unusable_before, takes_over, station)
        if station and not self.windows.switch_task(TASK, False):
            self.record.close()
            raise Failed("Windows refuses to switch the former station's scheduled task off, and nothing is changed."
                         f" Run this once as administrator: {SWITCH_OFF}")
        if there:
            try:
                self._end_station(station)
            except (Failed, OSError) as e:
                if self.record.install:
                    self._back(e, None)
                raise
        self._replace(built)

    def _list_found(self, there, kept):
        if not there:
            self.say("found: no former station; the program starts with its first values")
        elif kept:
            self.say(f"found: a former station, and files of the program in its dataDirectory ({', '.join(kept)});"
                     " nothing is taken over")
        elif self.record.taken_over:
            self.say("found: a former station that was taken over before; nothing is taken over")
        else:
            names = sorted(p.name for p in self.former.profile.glob("*") if p.is_file())
            self.say(f"found: a former station with {', '.join(names)}")

    def _end_station(self, station):
        """End the former station, whose task is off; where that is not to be, its task goes on again."""
        reasons = self._station_reasons()
        if not reasons and not self.former.end(self.clock.now() + limits.CLOSE):
            reasons = ["the former station does not end in its time; nothing is replaced"]
        if reasons:
            if station and not self.windows.switch_task(TASK, True):
                self.record.close()
                raise Failed(f"the former station's scheduled task {TASK} is off, and Windows refuses to switch it on"
                             f" again ({'; '.join(reasons)})")
            self.record.close()
            self._wait_for(reasons)

    def _replace(self, built):
        """Everything after the closing. Whatever fails here leads to the way back."""
        install = self.record.install
        try:
            until = self.clock.now() + limits.FILES
            self.record.note(folders=kept_files.copy(self.places.data, self.places.own, self.places.copies))
            if install["previous"]:
                program_files.keep_previous(self.places)
            self.record.note(reached=COPIED)
            self.record.note(reached=REPLACING)
            if install["takes_over"]:
                tls = former_files.copy_tls(self.former.secrets, self.places.data)
                taken = former_files.read(self.former.profile, tls)
                former_files.write(taken, self.places.data, built.form_number)

            def last():
                self.windows.write_entries(self.places, built.version)
                if self.clock.now() >= until:
                    raise NotProven("the copies do not end in their time")
                self.record.note(reached=STARTED)
            program_files.place(self.places, built, install["commit"], last)
            self._start()
            self._prove(install["commit"], install["unusable_before"], receiving=True)
        except Exception as e:                  # whatever it is: the state before has to come back
            self._back(e, None)
        if install["takes_over"]:
            try:
                self._take_over(going_forward=False)
            except Exception as e:
                self._back(e, Failed)
        self._finish(f"version {built.version} is installed and answers, receiving only")

    def _finish(self, said, log_left=None):
        """Record the install as finished. `log_left`: why the former log is not fully taken over. The report of a
        take-over is written before, so that a cut leaves none without it."""
        install = self.record.install
        self.say(said)
        if not install["previous"]:
            self.say(f"wsjt-rust is installed; {START_MENU}")
            self.say("that other devices reach it is not proven, only that this PC does. Where the firewall holds them"
                     ' off, run this once as administrator: New-NetFirewallRule -DisplayName "wsjt-rust" -Direction'
                     f' Inbound -Action Allow -Profile Private -Program "{self.places.shown(self.places.program)}"')
        if install["takes_over"]:
            self.say(f"{len(self.left)} former values have no counterpart: see"
                     f" {self.places.shown(self.places.take_over)}")
            self.report += ["", "Without a counterpart in the program:", *(f"- {left}" for left in self.left)]
            self.report += ["", log_left] if log_left else []
            write_whole(self.places.take_over, self._lines())
        self.record.finish(self.clock.stamp(), former_log_left=log_left is not None)

    # The take-over

    def _take_over(self, going_forward):
        """Compare the values taken over and take the former log in. NotProven on a mismatch; going forward, only the
        log counts, as the operator may have changed a setting since."""
        until, link = self.clock.now() + limits.TAKE_OVER, self._link()
        taken = former_files.read(self.former.profile, former_files.has_tls(self.places.data))
        self.left = taken.left
        while True:
            try:
                differing = former_files.differing(taken, link)
                break
            except (NotGiven, Unreachable) as e:
                if self.clock.now() >= until:
                    raise NotProven(f"the values taken over cannot be read back: {e}") from e
                self.clock.sleep(limits.PAUSE)
        if differing and not going_forward:
            raise NotProven(f"the program has other values than were written: {', '.join(differing)}")
        if differing:
            self.say(f"changed since the install began: {', '.join(differing)}")
        self.say("taken over: " + ", ".join(sorted(taken.settings) + ["operating_strategies"] * bool(taken.strategies)))
        if taken.log:
            self._import(taken.log, link, until)
        try:
            place = link.read("cat_place")
        except NotGiven:
            place = None
        self.say(f"the program shows the radio at {place.get('serial_port')}, {place.get('serial_rate')} baud" if place
                 else "the program has not found the radio's place yet")

    def _import(self, log, link, until):
        data = log.read_bytes()
        count = len(adif.records(data))
        if not count:
            self.say("the former log holds no QSO")
            return
        status, answer = link.import_log(data, self.clock, until)
        if status != IMPORTED:
            code, fault = answer.get("code"), answer.get("fault") or {}
            at = f", at record {fault.get('record_index')}, field {fault.get('field')}" if fault else ""
            raise NotProven(f"log_import is refused: {code}{at}")
        if answer["added"] + answer["present"] != count:
            raise NotProven(f"of the {count} QSOs of the former log {answer['added']} are added and"
                            f" {answer['present']} were there")
        self.say(f"the former log has {count} QSOs: {answer['added']} are added, {answer['present']} were there")

    # The way back

    def _back(self, cause, busy):
        """Take the way back for the cause; it ends with an error also where the way back succeeds."""
        try:
            done = self._way_back(busy)
        except (Failed, NotNow) as e:
            raise type(e)(f"{_said(cause)}. {e}") from cause
        except OSError as e:
            raise Failed(f"{_said(cause)}. The way back stays unfinished: {e}") from cause
        raise Failed(f"{_said(cause)}. {done}") from cause

    def _way_back(self, busy):
        """Bring the state before the install back, from where the record says. What was done, in words. `busy`: the
        error to raise where the new version answers and has a reason to wait; None asks for none."""
        install = self.record.install
        if not install["way_back"]:
            self.record.note(way_back=BEGUN)
        said = []
        if install["way_back"] == BEGUN and install["reached"] in (REPLACING, STARTED):
            self._end_new(busy)
            aside = self._restore(install)
            if aside:
                said.append(f"What was written since stands in {self.places.shown(aside)}")
        if install["way_back"] == BEGUN:
            self.record.note(way_back=RESTORED)
        if install["lost_qsos"]:
            said.append(f"The logs there hold {install['lost_qsos']} QSOs that the present logs lack; log_import of"
                        " each log file there takes them in")
        said.insert(0, self._start_before(install))
        self.record.close()
        return ". ".join(said)

    def _end_new(self, busy):
        """End the new version. Force is only for a process this tool started and that never answered."""
        running = self._running()
        if not running:
            return
        unfinished = "the way back stays unfinished, and the next install command completes it"
        if self._never_answered():
            for process in running:
                self.windows.end_by_force(process)
        else:
            reasons = self._reasons() if busy else []
            if reasons:
                raise busy(f"not now: {'; '.join(reasons)}; {unfinished}")
            self._link().close()
        if not self._ended(self.clock.now() + limits.CLOSE):
            raise Failed(f"The new version does not end, so no other program is started; {unfinished}")

    def _never_answered(self):
        """Whether each running process is one this tool started and none has ever answered."""
        install = self.record.install
        try:
            if self._running():
                self._link().source_commit()
                self._answered()
        except Unreachable:
            pass
        return not install["answered"] and all([p.pid, p.created] in install["own"] for p in self._running())

    def _restore(self, install):
        """Make the operator's files and the program's as they were. The folder of what is set aside, None where
        nothing was."""
        program_files.remove(self.places)
        aside = self.places.set_aside(install["stamp"])
        found = kept_files.put_back(install["folders"], self.places.data, self.places.own, self.places.copies, aside)
        folder = kept_files.settings_folder(self.places.data)
        present = [folder / name for name in kept_files.kept_in(folder) if kept_files.is_log(name)]
        former_log = self.former.profile / "contacts.adi"
        if install["takes_over"] and former_log.is_file():
            present.append(former_log)
        logs = [path for path in found if kept_files.is_log(path.name)]
        self.record.note(lost_qsos=adif.lacking([path.read_bytes() for path in logs],
                                                [path.read_bytes() for path in present]))
        if install["previous"]:
            program_files.restore_previous(self.places)
            self.windows.write_entries(self.places, install["previous"]["version"])
        else:
            self.windows.remove_entries(self.places)
        return aside if found else None

    def _start_before(self, install):
        """Start what ran before the install, where it does not run by now."""
        if install["previous"]:
            commit = install["previous"]["commit"]
            try:
                if not self._running():
                    self.windows.start_program(self.places)
                self._answers(commit)
                return "The previous version is back and runs"
            except (Failed, NotProven) as e:
                return f"The previous version is back, but it does not run: {e}"
        if not install["station"]:
            return "Nothing is installed, as before"
        try:
            if self.former.start_again(self.clock.now() + limits.START):
                return "The former station is back and runs"
        except Failed:
            pass
        return f"The former station does not start again: switch its scheduled task {TASK} on and start it"

    def _answers(self, commit):
        """Wait until the program of the commit answers."""
        until, link = self.clock.now() + limits.START, self._link()
        while True:
            try:
                if link.source_commit() == commit:
                    return
                raise NotProven("it names another commit")
            except Unreachable as e:
                if self.clock.now() >= until or not self._running():
                    raise NotProven(str(e)) from e
            self.clock.sleep(limits.PAUSE)

    # An install that was cut off

    def _settle(self):
        """Settle the unfinished install of the record: back where the new version was never started or its way back
        has begun, else forward."""
        install = self.record.install
        started = install["reached"] == STARTED and (self._running() or self.places.program.is_file())
        if install["way_back"] or not started:
            self.say(f"an install was cut off. {self._way_back(NotNow)}")
            return
        if self._others() or not self._never_answered():
            self._wait_for(self._reasons())
        try:
            if not self._running():
                self._start()
            self._prove(install["commit"], install["unusable_before"], receiving=True)
        except (NotProven, Failed) as e:
            self._back(e, NotNow)
        left = None
        if install["takes_over"]:
            try:
                self._take_over(going_forward=True)
            except NotProven as e:
                left = (f"{e}. The new version goes on with your files as they are; the former log is not fully"
                        f" taken over: take {self.places.shown(self.former.profile / 'contacts.adi')} in with"
                        " log_import")
            except (Unreachable, Unreadable) as e:
                raise Failed(f"the take-over stays unfinished: {e}") from e
        self._finish("an install that was cut off is finished", left)
        if left:
            raise Failed(left)

    # The report

    def say(self, line):
        """A line of the run, and of the report on this PC."""
        self._print(line)
        self.report.append(line)

    def write_report(self):
        if self.report:
            write_whole(self.places.report, self._lines())

    def _lines(self):
        return ("\n".join(self.report) + "\n").encode("utf-8")


def _said(error):
    """The error for a report; one that this tool did not foresee by its kind too."""
    known = isinstance(error, (NotProven, Failed, Unreachable, Unreadable))
    return str(error) if known else f"{type(error).__name__}: {error}"
