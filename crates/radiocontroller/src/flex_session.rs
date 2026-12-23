//! The CodeSeam to a FlexRadio in the items of CatPort and AudioPacketPort: CatLink and
//! SliceAudioLink of a FlexRadio.
//!
//! The filler owns the FlexRadioAPI: the discovery, the control connection, the GUIClient, the DAX
//! channels and streams, and the status that confirms a command. The part decides everything else:
//! when it searches and tries, which slices are the shack's, which are opened and closed, what each
//! is tuned to and when a slice is live.
//!
//! An attempt goes by the steps of 'CL-013-02'. The filler makes steps 1 to 6 and gives
//! `SessionOpened`. Then the part gives the commands for step 7 (`OpenSlice`), steps 8 to 10
//! (`OpenAudioStreams`) and step 11 (`ReadSlice`, `TuneSlice`), and the session is ready.
//!
//! The seam carries no VOX, output power, split or meters, and no audio of the transmitter: how a
//! transmission reaches a FlexRadio is not stated ('CL-013-09').

use wsjt_rust_settings::RadioChoice;
use wsjt_rust_shacktime::TimeOfDayMs;

use crate::audio::AudioPacket;
use crate::flex_radio::FlexRadioSeam;
use crate::values::{FrequencyRange, RadioAbility, RadioMode};

/// Where a FlexRadio is looked for ('CL-013-02', step 1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlexPlace {
    /// SettingsPort::flexRadioAddress.
    pub flex_radio_address: Option<String>,
    /// SettingsPort::flexDiscoveryAddress.
    pub flex_discovery_address: Option<String>,
}

/// What an attempt sets the session up from ('CL-013-02').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlexSetup {
    /// Where the radio is looked for.
    pub place: FlexPlace,
    /// SettingsPort::flexRegisterPort.
    pub flex_register_port: Option<i64>,
    /// SettingsPort::guiClient.
    pub gui_client: Option<String>,
    /// The letters of the shack's slices from before the attempt. Those the radio still has are
    /// the shack's again; every other slice it has is another client's.
    pub slices_before: Vec<char>,
}

/// One command of the radio controller. A letter is the radio's, which can lie beyond the stations'.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlexCommand {
    /// CatPort::openSlice. `SliceOpened` gives the letter before the command's end.
    OpenSlice,
    /// CatPort::closeSlice, of a slice of the shack. `SliceGone` comes before the command's end.
    CloseSlice(char),
    /// Steps 8 to 10 of 'CL-013-02' for each slice of the shack without a stream. `AudioStream`
    /// comes for each before the command's end.
    OpenAudioStreams,
    /// The dial frequency and the RadioMode of the slice, asked now. Both come as reports before
    /// the command's end.
    ReadSlice(char),
    /// CatSlicePort::dialFrequencySet and radioModeSet. The part gives it only where `ReadSlice`
    /// showed a difference ('CL-044-09'). The end confirms it by the radio's own status of the
    /// slice ('CL-013-07').
    TuneSlice {
        /// The slice.
        letter: char,
        /// The dial frequency, in Hz; none leaves it as it is.
        dial_frequency_hz: Option<f64>,
        /// The RadioMode.
        radio_mode: RadioMode,
    },
    /// CatPort::transmitterSliceSet. `TransmitterSlice` comes before the command's end.
    MoveTransmitter(char),
    /// CatPort::key. The end says that the radio took it, not that it transmits.
    Key,
    /// CatPort::release. The end says that the radio took it, not that it is released.
    Release,
    /// Whether the radio transmits, asked now. `Transmitting` comes before the command's end.
    ReadTransmitting,
}

/// How a command failed whose session goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlexCommandFailure {
    /// The radio refused it.
    Rejected,
    /// No status showed what was asked within sessionLife::stepSeconds.
    ReadbackMismatch,
    /// The radio did not answer it within sessionLife::stepSeconds.
    Timeout,
}

/// WsjtRustRadioController::SessionEnd.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionEnd {
    /// discoveryUnavailable.
    DiscoveryUnavailable,
    /// radioNotFound.
    RadioNotFound,
    /// severalRadios.
    SeveralRadios,
    /// capacityClients.
    CapacityClients,
    /// transportLost.
    TransportLost,
    /// incompatibleAPI.
    IncompatibleApi,
    /// radioRefused.
    RadioRefused,
    /// timeout.
    Timeout,
    /// protocolError.
    ProtocolError,
    /// resourceLost.
    ResourceLost,
}

/// What the radio and its session report. A value of a slice or of the transmitter comes as the
/// answer to its reading, and also by itself when the radio reports a change.
#[derive(Debug, Clone, PartialEq)]
pub enum FlexReport {
    /// The search has ended and found this radio, by the model its announcement or its info gives.
    RadioFound(RadioChoice),
    /// The radio has this slice, the shack's or another client's. In an attempt it comes for every
    /// slice of the radio before `SessionOpened`.
    SliceThere(char),
    /// The slice opened by `OpenSlice`, by the letter the radio gave it.
    SliceOpened(char),
    /// This slice, the shack's or another client's, is closed on the radio.
    SliceGone(char),
    /// Steps 1 to 6 of the attempt are done, and the session takes commands.
    SessionOpened {
        /// CatPort::abilities. FlexSession never names keyOverLink as long as 'CL-009-12' does not
        /// state how a FlexRadio is keyed.
        abilities: Vec<RadioAbility>,
        /// CatPort::dialRange.
        dial_range: Option<FrequencyRange>,
        /// CatPort::txRanges.
        tx_ranges: Vec<FrequencyRange>,
    },
    /// Whether the slice of the shack has its DAX receive stream; false where no DAX channel was
    /// free for it.
    AudioStream {
        /// The slice.
        letter: char,
        /// The stream is there.
        there: bool,
    },
    /// CatSlicePort::dialFrequencyReported.
    DialFrequency {
        /// The slice.
        letter: char,
        /// The dial frequency, in Hz.
        dial_frequency_hz: f64,
    },
    /// CatSlicePort::radioModeReported.
    RadioMode {
        /// The slice.
        letter: char,
        /// The RadioMode; sliceMode::SLICE_MODE is USB with data.
        radio_mode: RadioMode,
    },
    /// CatPort::transmitterSliceReported.
    TransmitterSlice(Option<char>),
    /// CatPort::transmitting.
    Transmitting(bool),
    /// The command begun has ended.
    CommandEnded(Result<(), FlexCommandFailure>),
    /// The search found no radio, or the attempt or the session has ended by itself, with the
    /// command in work, which gets no end of its own. The control connection is closed.
    Ended(SessionEnd),
    /// What `close` ended is closed.
    Closed,
}

/// One FlexRadio. One search, attempt or session is in work at a time, and no operation waits.
pub trait FlexSessionSeam {
    /// Searches for the radio. It ends with `RadioFound` or `Ended`, opens no slice and leaves
    /// nothing open.
    fn begin_search(&mut self, place: FlexPlace);
    /// Begins an attempt. It ends with `SessionOpened` or `Ended`.
    fn begin_attempt(&mut self, setup: FlexSetup);
    /// Begins a command in the session. The radio controller begins one only when the one before
    /// has ended.
    fn begin_command(&mut self, command: FlexCommand);
    /// Closes the search, the attempt or the session with whatever is in work in it. `Closed` is
    /// then the next report; those not taken before are dropped.
    fn close(&mut self);
    /// What was reported since the last call, in order.
    fn reports(&mut self) -> Vec<FlexReport>;
    /// The AudioPackets of the slice's stream since the last call, in the form 'CL-013-06' gives:
    /// streamIntake::CHANNELS channels at streamIntake::RATE_HZ. `now` is the time of day of the
    /// call, from which their arrival times are counted back.
    fn audio_packets(&mut self, letter: char, now: TimeOfDayMs) -> Vec<AudioPacket>;
}

/// The filler of FlexSessionSeam over the network. It waits for a named source of the FlexRadio's
/// wire format; until then it finds no FlexRadio, in a search and in an attempt alike.
pub struct FlexSession {
    reports: Vec<FlexReport>,
}

impl FlexSession {
    /// It opens no socket before the first search or attempt begins.
    pub fn new(flex_radio: Box<dyn FlexRadioSeam>) -> Self {
        let _ = flex_radio;
        FlexSession {
            reports: Vec::new(),
        }
    }
}

impl FlexSessionSeam for FlexSession {
    fn begin_search(&mut self, _place: FlexPlace) {
        self.reports
            .push(FlexReport::Ended(SessionEnd::RadioNotFound));
    }

    fn begin_attempt(&mut self, _setup: FlexSetup) {
        self.reports
            .push(FlexReport::Ended(SessionEnd::RadioNotFound));
    }

    fn begin_command(&mut self, _command: FlexCommand) {
        // Without a session there is none to take it; the end of the attempt has been reported.
    }

    fn close(&mut self) {
        self.reports = vec![FlexReport::Closed];
    }

    fn reports(&mut self) -> Vec<FlexReport> {
        std::mem::take(&mut self.reports)
    }

    fn audio_packets(&mut self, _letter: char, _now: TimeOfDayMs) -> Vec<AudioPacket> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
