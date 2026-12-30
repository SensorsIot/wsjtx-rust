"""The install of a version, its startup command, the one way back, and an install that was cut off.

Task: install a version on this PC and prove it
Used by: module

An install is recorded as unfinished before its first change and as finished after its last. Whatever
fails in between leads to the way back; what is cut off is settled by the next run from the record.
"""
from . import adif, kept_files, limits, program_files
from .outcome import Failed, NotNow, NotProven, Unreachable, Unreadable
from .places import PROGRAM
from .program_link import NotGiven, ProgramLink, site_of
from .record import BEGUN, COPIED, REPLACING, RESTORED, STARTED, Record, write_whole
from .windows import is_installed

START_MENU = "it does not start by itself after a restart of the PC: start it by the Start menu entry wsjt-rust"
ANOTHER_RUNS = "a wsjt-rust runs that is not the installed one"


class Installer:
    def __init__(self, places, windows, builder, clock, say):
        """`say` takes the lines of the run; the report on this PC has more than they may tell."""
        self.places, self.windows, self.builder, self.clock, self._print = places, windows, builder, clock, say
        self.record, self.report = Record(places.record), []
        self.began = clock.now()

    # The two commands

    def install(self, commit):
        """Install the commit. It ends without an error only when the commit is installed and answers."""
        if self.record.install:
            self._settle()
        if self._is_installed(commit):
            return
        previous = self.places.version()
        if previous is not None:
            self._wait_for(self._reasons(auto_counts=False))     # nothing is built beside a station at work
        # The build ends early enough for everything after it.
        built = self.builder.build(commit, self.began + limits.TOTAL - limits.AFTER_CLOSING - limits.QUESTIONS)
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
        return "no station runs"

    # What runs

    def _running(self):
        """The processes of the installed program."""
        return [p for p in self.windows.processes(PROGRAM) if is_installed(p, self.places)]

    def _others(self):
        return [p for p in self.windows.processes(PROGRAM) if not is_installed(p, self.places)]

    def _link(self):
        return ProgramLink(site_of(self.places.data))

    def _reasons(self, auto_counts=True):
        """Why no program of this product may be closed now. `auto_counts`: whether Auto on is a reason."""
        if self._others():
            return [ANOTHER_RUNS]
        if not self._running():
            return []
        try:
            return self._link().reasons_to_wait(auto_counts)
        except (Unreachable, Unreadable) as e:
            return [f"the state of the running program cannot be read: {e}"]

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
        began = self.clock.now()
        while True:
            if not self._running():
                raise NotProven("the program ended by itself after its start")
            try:
                link = self._link()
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
        """Replace an installed version. Where Auto was on, it goes on again with the version that runs afterwards."""
        self._wait_for(self._reasons(auto_counts=False))
        self._need_time()
        unusable, auto = self.record.unusable_before, ([], None)
        if running := self._running():
            try:
                unusable, auto = self._link().read("unusable_saved"), self._link().with_auto()
            except (Unreachable, Unreadable) as e:
                raise NotNow(f"not now: the state of the running program cannot be read: {e}") from e
        self._wait_for(self._reasons(auto_counts=False))         # once more, directly before the closing
        self.record.begin(commit, self.clock.stamp(), previous, unusable)
        if running:
            self._link().close()
            if not self._ended(self.clock.now() + limits.CLOSE):
                self.record.close()
                raise NotNow("not now: the installed program does not end in its time; nothing is replaced")
        try:
            self._replace(built)
        except Failed:
            self._auto_again(previous["commit"], *auto)
            raise
        self._auto_again(commit, *auto)

    def _auto_again(self, commit, letters, contest):
        """Switch Auto on where it was on before the install, once the station receives. Whatever stands against it is
        said and is no failure of the install. An install that was cut off never does this: nobody knows how long ago
        that was."""
        until = self.clock.now() + limits.STATION
        for letter in letters:
            while True:
                try:
                    link = self._link()
                    if link.source_commit() != commit:
                        why = "another version runs"
                    elif link.with_auto()[1] != contest:
                        why = "the contest that was selected is not selected any more"
                    elif not link.station_receives(letter):
                        raise NotGiven("the station does not receive yet")
                    else:
                        why = None if link.switch_auto_on(letter) else "the program refuses it"
                    break
                except (Unreachable, Unreadable) as e:
                    why = str(e)
                if self.clock.now() >= until:
                    break
                self.clock.sleep(limits.PAUSE)
            self.say(f"station {letter} has Auto on again" if why is None
                     else f"station {letter} had Auto on; switch it on yourself: {why}")

    def _first(self, commit, built):
        """Install where no version is installed. Files of the program that stand there stay."""
        self._wait_for(self._reasons())
        kept = kept_files.kept_in(self.places.data)
        self.say(f"found: files of the program in its dataDirectory ({', '.join(kept)}); it starts with them" if kept
                 else "found: no file of the program; it starts with its first values")
        self._need_time()
        self.record.begin(commit, self.clock.stamp(), None, self.record.unusable_before)
        self._replace(built)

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
        self._finish(f"version {built.version} is installed and answers, receiving only")

    def _finish(self, said):
        """Record the install as finished."""
        self.say(said)
        if not self.record.install["previous"]:
            self.say(f"wsjt-rust is installed; {START_MENU}")
            self.say("that other devices reach it is not proven, only that this PC does. Where the firewall holds them"
                     ' off, run this once as administrator: New-NetFirewallRule -DisplayName "wsjt-rust" -Direction'
                     f' Inbound -Action Allow -Profile Private -Program "{self.places.shown(self.places.program)}"')
        self.record.finish()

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
        return "Nothing is installed, as before"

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
        self._finish("an install that was cut off is finished")

    # The report

    def say(self, line):
        """A line of the run, and of the report on this PC."""
        self._print(line)
        self.report.append(line)

    def write_report(self):
        if self.report:
            write_whole(self.places.report, ("\n".join(self.report) + "\n").encode("utf-8"))


def _said(error):
    """The error for a report; one that this tool did not foresee by its kind too."""
    known = isinstance(error, (NotProven, Failed, Unreachable, Unreadable))
    return str(error) if known else f"{type(error).__name__}: {error}"
