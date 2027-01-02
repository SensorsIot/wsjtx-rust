//! The CodeSeams of RadioController to its neighbours: the out items of its ports and the values
//! its twins bind at theirs, and the time of day.
//!
//! The radio controller runs on the radio thread (the crate's doc). No seam reads a value of an
//! OwnStation, of the settings or of the shack: each change comes to the radio controller with its
//! value, in the order of the changes. The filler of a seam calls no operation of RadioController
//! while RadioController calls it, and it does not wait: an item is handed on after the call.

use wsjt_rust_receive::AudioBlock;
use wsjt_rust_settings::{SaveShack, StationLetter};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::{AudioEnded, AudioStarted, TransmitterRefused};

use crate::hamlib::{ExchangeFailure, HamlibExchange, Meter};
use crate::port::{AudioBreak, HaltCauseSeen};
use crate::values::{RadioMode, Sideband};

/// The ends of TransmitterTwin::transmitterSlicePort and transmissionAudioPort at the transmit of
/// the OwnStation `letter`.
pub trait TransmitSeam {
    /// A change of TransmitterSlicePort::approved or shiftHz, with both values. An approval taken
    /// back comes as `transmitter_refused` alone.
    fn approval_changed(&mut self, letter: StationLetter, approved: bool, shift_hz: i64);
    fn transmitter_refused(
        &mut self,
        letter: StationLetter,
        transmitter_refused: TransmitterRefused,
    );
    fn audio_started(&mut self, letter: StationLetter, audio_started: AudioStarted);
    fn audio_ended(&mut self, letter: StationLetter, audio_ended: AudioEnded);
}

/// The out attributes of SliceAudioPort, all of one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SliceAudioValues {
    pub slice_live: bool,
    pub audio_ready: bool,
    /// actualDialFrequency.
    pub actual_dial_frequency_hz: Option<f64>,
}

/// The ends of SliceTwin::sliceAudioPort at the receive of the OwnStation `letter`.
pub trait ReceiveSeam {
    /// A change of the attributes of SliceAudioPort. It comes in order with the audio blocks, so
    /// that a block is of the DialFrequency given before it.
    fn slice_audio_changed(&mut self, letter: StationLetter, values: SliceAudioValues);
    fn audio_block(&mut self, letter: StationLetter, audio_block: AudioBlock);
}

/// RadioController::radioHaltPort (RadioHaltPort), its out item.
pub trait ShackSeam {
    fn halt_cause_seen(&mut self, halt_cause_seen: HaltCauseSeen);
}

/// TransmitterTwin::journalPort (AudioJournalPort).
pub trait AudioJournalSeam {
    /// Each break comes as soon as the radio controller knows of it.
    fn audio_break(&mut self, audio_break: AudioBreak);
}

/// RadioController::settingsPort (~WsjtRustSettings::SettingsPort), its request. The radio
/// controller takes no answer: what the settings take comes with RadioController::settings_changed.
pub trait SettingsSeam {
    fn save_shack(&mut self, save_shack: SaveShack);
}

/// One line of the RadioLinkLog: a CAT exchange that failed ('CL-008-21').
#[derive(Debug, Clone, PartialEq)]
pub struct RadioLinkLine {
    /// SliceTwinTimePort::timeOfDayMs when it had failed.
    pub at: TimeOfDayMs,
    /// What was asked.
    pub asked: HamlibExchange,
    /// How it ended; never Unavailable, which is no failure.
    pub ended: ExchangeFailure,
}

impl RadioLinkLine {
    /// The line as it stands in the file, without its line feed: the time of day in UTC, what was
    /// asked and how it ended, as `<date> 14:03:05.120Z reading the dial frequency: timeout`.
    pub fn text(&self) -> String {
        let ended = match self.ended {
            ExchangeFailure::Rejected => "rejected",
            ExchangeFailure::Protocol => "protocol",
            ExchangeFailure::Timeout => "timeout",
            ExchangeFailure::PortFailed => "port failed",
            ExchangeFailure::Unavailable => "unavailable",
        };
        format!("{} {}: {ended}", utc(self.at), asked(&self.asked))
    }
}

fn utc(TimeOfDayMs(ms): TimeOfDayMs) -> String {
    const DAY_MS: i64 = 86_400_000;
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

fn asked(exchange: &HamlibExchange) -> String {
    let switch = |on: &bool| if *on { "on" } else { "off" };
    let radio_mode = |mode: &RadioMode, passband_hz: &Option<i64>| {
        let sideband = match mode.sideband {
            Some(Sideband::Lsb) => "LSB",
            Some(Sideband::Usb) => "USB",
            None => "another mode",
        };
        let data = if mode.data { " with data" } else { "" };
        let width = passband_hz.map_or("no width".to_owned(), |hz| format!("width {hz} Hz"));
        format!("{sideband}{data}, {width}")
    };
    match exchange {
        HamlibExchange::Open {
            serial_port,
            serial_rate,
            ..
        } => format!("opening {serial_port} at {serial_rate} baud"),
        HamlibExchange::Close => "closing the serial port".to_owned(),
        HamlibExchange::ReadFrequency => "reading the dial frequency".to_owned(),
        HamlibExchange::SetFrequency(hz) => format!("setting the dial frequency to {hz} Hz"),
        HamlibExchange::ReadRadioMode => "reading the mode".to_owned(),
        HamlibExchange::SetRadioMode { mode, passband_hz } => {
            format!("setting the mode to {}", radio_mode(mode, passband_hz))
        }
        HamlibExchange::ReadSplit => "reading split".to_owned(),
        HamlibExchange::SetSplit(on) => format!("setting split {}", switch(on)),
        HamlibExchange::ReadSecondVfo => "reading the second VFO's frequency".to_owned(),
        HamlibExchange::SetSecondVfo(hz) => {
            format!("setting the second VFO's frequency to {hz} Hz")
        }
        HamlibExchange::SetSecondVfoRadioMode { mode, passband_hz } => {
            let mode = radio_mode(mode, passband_hz);
            format!("setting the second VFO's mode to {mode}")
        }
        HamlibExchange::ReadTransmitting => "reading whether the radio transmits".to_owned(),
        HamlibExchange::Key { .. } => "key".to_owned(),
        HamlibExchange::Release => "release".to_owned(),
        HamlibExchange::ReadVox => "reading VOX".to_owned(),
        HamlibExchange::SetVox(on) => format!("setting VOX {}", switch(on)),
        HamlibExchange::ReadOutputPower => "reading the output power".to_owned(),
        HamlibExchange::SetOutputPower(level) => {
            format!("setting the output power to {:.0} %", level * 100.0)
        }
        HamlibExchange::ReadMeter(Meter::Alc) => "reading the ALC meter".to_owned(),
        HamlibExchange::ReadMeter(Meter::Po) => "reading the output power meter".to_owned(),
        HamlibExchange::ReadMeter(Meter::Swr) => "reading the SWR meter".to_owned(),
        HamlibExchange::ReadAttenuator => "reading the attenuator".to_owned(),
        HamlibExchange::SetAttenuator(0) => "setting the attenuator off".to_owned(),
        HamlibExchange::SetAttenuator(db) => format!("setting the attenuator to {db} dB"),
        HamlibExchange::ReadPreamp => "reading the preamp".to_owned(),
    }
}

/// The local CAT failure log ('CL-008-21').
pub trait RadioLinkLogSeam {
    /// Takes a line and returns at once; a line that cannot be written is lost.
    fn line(&mut self, line: RadioLinkLine);
}

/// SliceTwin::sliceTwinTimePort (~WsjtRustShackTime::SliceTwinTimePort).
pub trait SliceTwinTimeSeam {
    /// SliceTwinTimePort::timeOfDayMs, read now.
    fn time_of_day(&self) -> TimeOfDayMs;
}
