//! The journal: what the operator or an agent asked for, what the stations did, and why, and what
//! broke a station's signal, one line for each event ('CL-005-25').
//!
//! Its file is written on a thread of its own, so nobody waits for it. A line that cannot be written
//! is lost, and the next one is tried anew.

use std::fmt::Debug;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;

use wsjt_rust_auto::{
    AutoStart, AutoStartReason, DropReason, NextStationDropped, NextStationWaits, WaitReason,
};
use wsjt_rust_qso::{CQAnswered, LogHandover, Message, QSOEndCause, QSOFinished};
use wsjt_rust_radiocontroller::{AttenuatorRefusal, AudioBreakKind};
use wsjt_rust_settings::StationLetter;
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_transmit::{TransmitEndCause, TransmitEnded, TransmitStarted, TransmitterUse};
use wsjt_rust_ui::{ActAnswer, AnswerItem, StationAct};

use crate::station::{letter_name, ActDone, ActOutcome, StationHalt, StationHalted};

/// Shack::journal::keptDays.
const KEPT_DAYS: i64 = 7;

const FILE_NAME: &str = "journal.log";
/// The lines that stay, until they take the place of the file.
const NEW_FILE_NAME: &str = "journal.new";
const DAY_MS: i64 = 86_400_000;

/// One event, as it stands in the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JournalLine {
    pub at: CurrentTimeMs,
    /// The station of the event; none for one of the whole shack.
    pub station: Option<StationLetter>,
    pub text: String,
}

/// The way to the journal, from any thread.
#[derive(Clone)]
pub(crate) struct Journal(Sender<ToWriter>);

enum ToWriter {
    Line(JournalLine),
    /// The last line.
    End(JournalLine),
}

impl Journal {
    /// The journal in this folder, with the thread that writes it. Nothing is read or written before
    /// the first line comes.
    pub fn begin(folder: &Path) -> (Self, JoinHandle<()>) {
        let (to_writer, lines) = channel();
        let writer = Writer::new(folder);
        let thread = std::thread::Builder::new()
            .name("journal".to_owned())
            .spawn(move || writer.run(&lines))
            .expect("the PC starts the threads of the program");
        (Self(to_writer), thread)
    }

    pub fn write(&self, line: JournalLine) {
        // Without its thread the line is lost, as one that cannot be written.
        let _ = self.0.send(ToWriter::Line(line));
    }

    /// The last line; the thread ends once it has written it. It is left out where none came before:
    /// the program has then not begun its work.
    pub fn end(&self, line: JournalLine) {
        let _ = self.0.send(ToWriter::End(line));
    }
}

struct Writer {
    path: PathBuf,
    new_path: PathBuf,
    /// None before the first line and after a failure.
    file: Option<File>,
    /// The day since 1970 of the last look for lines that are too old.
    looked_on: Option<i64>,
}

impl Writer {
    fn new(folder: &Path) -> Self {
        Self {
            path: folder.join(FILE_NAME),
            new_path: folder.join(NEW_FILE_NAME),
            file: None,
            looked_on: None,
        }
    }

    fn run(mut self, lines: &Receiver<ToWriter>) {
        for to_write in lines {
            match to_write {
                ToWriter::Line(line) => self.write(&line),
                ToWriter::End(line) => {
                    if self.looked_on.is_some() {
                        self.write(&line);
                    }
                    return;
                }
            }
        }
    }

    fn write(&mut self, line: &JournalLine) {
        let day = line.at.0.div_euclid(DAY_MS);
        if self.looked_on != Some(day) {
            self.looked_on = Some(day);
            self.file = None;
            // Where it fails the older lines stay until the next day.
            let _ = self.drop_old_lines(line.at);
        }
        if self.append(&written(line)).is_err() {
            self.file = None;
        }
    }

    fn append(&mut self, text: &str) -> io::Result<()> {
        let file = match &mut self.file {
            Some(file) => file,
            None => self.file.insert(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)?,
            ),
        };
        file.write_all(text.as_bytes())
    }

    /// Drops the lines before the first one that is not older than keptDays.
    fn drop_old_lines(&self, now: CurrentTimeMs) -> io::Result<()> {
        let kept_from = utc(CurrentTimeMs(now.0 - KEPT_DAYS * DAY_MS));
        let kept_from = kept_from.as_bytes();
        let text = match fs::read(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            text => text?,
        };
        // Times of this form stand in the order of their texts.
        let is_kept =
            |line: &&[u8]| line.first().is_some_and(u8::is_ascii_digit) && *line >= kept_from;
        let old: usize = text
            .split_inclusive(|byte| *byte == b'\n')
            .take_while(|line| !is_kept(line))
            .map(<[u8]>::len)
            .sum();
        if old == 0 {
            return Ok(());
        }
        fs::write(&self.new_path, &text[old..])?;
        fs::rename(&self.new_path, &self.path)
    }
}

/// The line as it stands in the file: `<date> 14:03:05.120Z A <text>`, with `-` for the letter where
/// it is of no station.
fn written(line: &JournalLine) -> String {
    let station = line.station.map_or("-", letter_name);
    let text = line.text.replace(char::is_control, " ");
    format!("{} {station} {text}\n", utc(line.at))
}

fn utc(CurrentTimeMs(ms): CurrentTimeMs) -> String {
    // The days are counted from 1 March of the year 0, so that a leap day ends its year.
    let days = ms.div_euclid(DAY_MS) + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let from_march = (5 * day + 2) / 153;
    let day = day - (153 * from_march + 2) / 5 + 1;
    let month = (from_march + 2) % 12 + 1;
    let year = era * 400 + year + i64::from(month <= 2);
    let ms = ms.rem_euclid(DAY_MS);
    let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    let ms = ms % 1000;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

/// A reason in words, from the name its part gives it: `OtherStationTransmits` as "other station
/// transmits".
fn words(reason: impl Debug) -> String {
    let name = format!("{reason:?}");
    let mut words: Vec<String> = Vec::new();
    for letter in name.chars() {
        match words.last_mut() {
            Some(word) if !letter.is_ascii_uppercase() => word.push(letter),
            _ => words.push(letter.to_ascii_lowercase().to_string()),
        }
    }
    for word in &mut words {
        if matches!(word.as_str(), "qso" | "cq" | "swr") {
            word.make_ascii_uppercase();
        } else if word == "auto" {
            "Auto".clone_into(word);
        }
    }
    words.join(" ")
}

pub(crate) fn program_started(version: &str) -> String {
    format!("program started, version {version}")
}

pub(crate) fn program_ended(with_error: bool) -> String {
    let with_error = if with_error { " with an error" } else { "" };
    format!("program ended{with_error}")
}

pub(crate) const EMERGENCY_HALT_ASKED: &str = "asked: emergency halt";

/// The act as the journal names it; none where it is no act of the journal. `named`: the content of
/// the message, or the name of the contest, that the act names by a number or an id.
pub(crate) fn act(act: &StationAct, named: Option<&str>) -> Option<String> {
    let switched = |what: &str, on: bool| format!("{what} {}", if on { "on" } else { "off" });
    Some(match act {
        StationAct::StationChosen(_) => match named {
            Some(content) => format!("double-click on \"{content}\""),
            None => "double-click on a message that is gone".to_owned(),
        },
        StationAct::DropNextStation(_) => "cancel of the next station".to_owned(),
        StationAct::StartCq(_) => "CQ".to_owned(),
        StationAct::HaltQso(_) => "Halt QSO".to_owned(),
        StationAct::SetAuto(set_auto) => switched("Auto", set_auto.on),
        StationAct::SetTune(set_tune) => switched("Tune", set_tune.enabled),
        StationAct::FindLevel(_) => "Set level".to_owned(),
        StationAct::ChooseBand(choose) => match (&choose.band, choose.dial_frequency_hz) {
            (Some(band), _) => format!("band {band}"),
            (None, Some(dial_hz)) => format!("dial frequency {dial_hz} Hz"),
            (None, None) => return None,
        },
        StationAct::SetAttenuator(set) => switched("attenuator", set.on),
        StationAct::SetOperatingMode(set) => {
            let operating_mode = format!("{:?}", set.operating_mode);
            format!("operating mode {}", operating_mode.to_ascii_uppercase())
        }
        StationAct::SetOperatingStrategy(set) => format!("operating strategy \"{}\"", set.name),
        StationAct::SelectContest(select) => match (named, &select.contest_id) {
            (Some(name), _) => format!("contest \"{name}\""),
            (None, Some(_)) => "contest that is not there".to_owned(),
            (None, None) => "no contest".to_owned(),
        },
        _ => return None,
    })
}

/// What came of an act by the answer of its owner, with the reason of a refusal.
pub(crate) fn outcome_of(answer: &ActAnswer) -> (ActOutcome, Option<String>) {
    let item = match answer {
        ActAnswer::Given => return (ActOutcome::Taken, None),
        ActAnswer::NotFound => return (ActOutcome::Refused, Some("not found".to_owned())),
        ActAnswer::Item(item) => item,
    };
    let runs = |what_runs| format!("{} runs", words(what_runs));
    let reason = match item.as_ref() {
        AnswerItem::StartRefused(refused) => words(refused.reason),
        AnswerItem::OperatingModeRefused(refused) => runs(refused.what_runs),
        AnswerItem::StrategySelectionRefused(refused) => runs(refused.what_runs),
        AnswerItem::SettingsRefused(refused) => match refused.what_runs {
            Some(what_runs) => format!("{}, {}", words(refused.reason), runs(what_runs)),
            None => words(refused.reason),
        },
        // Its detail can name a path.
        AnswerItem::SettingsFailed(failed) => words(failed.reason),
        _ => return (ActOutcome::Taken, None),
    };
    (ActOutcome::Refused, Some(reason))
}

/// The reason why the slice twin refuses an act.
pub(crate) fn slice_twin_refusal(refusal: impl Debug) -> String {
    words(refusal)
}

/// The end of a request for the attenuator that was taken and could not be carried out.
pub(crate) fn attenuator_not_switched(refusal: AttenuatorRefusal) -> String {
    format!("attenuator not switched: {}", words(refusal))
}

pub(crate) fn act_done(act_done: &ActDone) -> String {
    let came = match act_done.outcome {
        ActOutcome::Taken => "taken",
        ActOutcome::Refused => "refused",
        ActOutcome::HeldBack => "held back, Auto is on",
        ActOutcome::DroppedAtHalt => "dropped at a halt",
    };
    let act = &act_done.act;
    match &act_done.refusal_reason {
        Some(reason) => format!("asked: {act} - {came}, {reason}"),
        None => format!("asked: {act} - {came}"),
    }
}

pub(crate) fn station_halted(station_halted: StationHalted) -> String {
    let halt = match station_halted.station_halt {
        StationHalt::EmergencyHalt => "emergency halt",
        StationHalt::SliceGone => "slice gone",
        StationHalt::Shutdown => "shutdown",
    };
    match station_halted.halt_cause {
        Some(cause) => format!("station halted: {halt}, {}", words(cause)),
        None => format!("station halted: {halt}"),
    }
}

pub(crate) fn heard(content: &str) -> String {
    format!("heard: \"{content}\"")
}

pub(crate) fn auto_start(auto_start: &AutoStart) -> String {
    let what = match &auto_start.other_callsign {
        Some(callsign) => format!("Auto calls {callsign}"),
        None => "Auto calls CQ".to_owned(),
    };
    let why = match auto_start.start_reason {
        AutoStartReason::ChosenByOperator => "chosen by the operator",
        AutoStartReason::CallsStation => "he calls the station",
        AutoStartReason::AnswersCq => "he answers the CQ",
        AutoStartReason::TopLine => "top line",
        AutoStartReason::NothingToCall => "nothing to call",
    };
    match auto_start.start_refusal {
        Some(refusal) => format!("{what}: {why} - refused, {}", words(refusal)),
        None if auto_start.answers_repeat => {
            format!("{what}: {why} - answers his repeat, the QSO is logged")
        }
        None => format!("{what}: {why}"),
    }
}

pub(crate) fn cq_answered(cq_answered: &CQAnswered) -> String {
    let callsign = &cq_answered.other_callsign;
    match cq_answered.start_refusal {
        Some(refusal) => {
            let refusal = words(refusal);
            format!("{callsign} not called: he answers the CQ - refused, {refusal}")
        }
        None if cq_answered.answers_repeat => format!(
            "the program calls {callsign}: he answers the CQ - answers his repeat, the QSO is logged"
        ),
        None => format!("the program calls {callsign}: he answers the CQ"),
    }
}

pub(crate) fn wait_reason(wait_reason: Option<WaitReason>) -> String {
    match wait_reason {
        Some(reason) => format!("Auto waits: {}", words(reason)),
        None => "Auto waits no longer".to_owned(),
    }
}

pub(crate) fn next_station_waits(waits: &NextStationWaits) -> String {
    let callsign = &waits.callsign;
    match (&waits.qso_with, waits.wait_reason) {
        (Some(other), _) => {
            format!("next station {callsign} waits: for the end of the QSO with {other}")
        }
        (None, Some(reason)) => format!("next station {callsign} waits: {}", words(reason)),
        (None, None) => format!("next station {callsign} waits: for the next list"),
    }
}

pub(crate) fn next_station_dropped(dropped: &NextStationDropped) -> String {
    let callsign = &dropped.callsign;
    let why = match dropped.drop_reason {
        // He is no next station: the double-click changed nothing.
        DropReason::WorkedAlready => {
            return format!("{callsign} not called anew: the QSO with him is in progress");
        }
        DropReason::DroppedByOperator => "the operator dropped him",
        DropReason::OtherChosen => "the operator chose another",
        DropReason::AutoOff => "Auto is off",
    };
    format!("next station {callsign} not called: {why}")
}

pub(crate) fn qso_finished(finished: &QSOFinished) -> String {
    let what = match &finished.other_callsign {
        Some(callsign) => format!("QSO with {callsign} ended"),
        None => "CQ ended".to_owned(),
    };
    let cause = match finished.end_cause {
        QSOEndCause::HaltQsoGiven => "halted".to_owned(),
        QSOEndCause::NewStart => "another start took its place".to_owned(),
        QSOEndCause::CqAnswered => "a station answers it".to_owned(),
        cause => words(cause),
    };
    let leave_reason = finished
        .leave_reason
        .map(|reason| format!(", {}", words(reason)));
    let leave_reason = leave_reason.unwrap_or_default();
    let handover = match finished.log_handover {
        Some(LogHandover::HandedOver) => " - handed to the shack log",
        Some(LogHandover::LoggedAlready) => " - not handed to the shack log, logged already",
        Some(LogHandover::NotCompleted) => " - not handed to the shack log, not completed",
        None => "",
    };
    format!("{what}: {cause}{leave_reason}{handover}")
}

fn use_name(transmitter_use: TransmitterUse) -> &'static str {
    match transmitter_use {
        TransmitterUse::ForMessage => "message",
        TransmitterUse::ForTune => "Tune",
        TransmitterUse::ForLevelFinding => "Set level",
    }
}

pub(crate) fn transmit_started(started: TransmitStarted) -> String {
    format!("transmitter on: {}", use_name(started.transmitter_use))
}

pub(crate) fn sent_message(message: &Message) -> String {
    format!("sent: \"{}\"", message.content)
}

pub(crate) fn audio_break(kind: AudioBreakKind) -> String {
    let found = match kind {
        AudioBreakKind::InProgram => "in the program",
        AudioBreakKind::ReportedByWindows => "reported by Windows",
    };
    format!("signal broken: {found}")
}

pub(crate) fn transmit_ended(ended: TransmitEnded) -> String {
    let what = use_name(ended.transmitter_use);
    let own = ended.refusal.map(words);
    let reason = own.or(ended.transmitter_refusal.map(words));
    let cause = match ended.end_cause {
        TransmitEndCause::SwitchedOff => "switched off by the operator".to_owned(),
        TransmitEndCause::SliceNotLive => "not taken, slice not live".to_owned(),
        cause => words(cause),
    };
    match reason {
        Some(reason) => format!("transmission ended: {what} - {cause}, {reason}"),
        None => format!("transmission ended: {what} - {cause}"),
    }
}
