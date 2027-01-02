//! WsjtRustRadioController::RadioController.
//!
//! It runs on the radio thread, which it shares with the Transmit of every OwnStation and with
//! nothing else, so that a key and its release wait for no decoding and no ranking. It is made on
//! that thread and never leaves it, so none of its CodeSeams need be `Send`.
//!
//! - TransmitSeam stays on the radio thread.
//! - ReceiveSeam hands its items to the OwnStation's thread, ShackSeam and SettingsSeam theirs to
//!   the shack's. These items are `Send`, and so is what comes from those threads to the radio
//!   controller. Their fillers put an item in the other thread's queue and do not wait.
//! - SliceTwinTimeSeam reads the ShackTime, which several threads share.
//! - The fillers of the seams to the PC and to the radio keep their own threads behind the seam.
//! - The other threads read its values as the radio thread last published them.
//!
//! The radio thread takes a HaltTransmitter before everything else that waits for it.

#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod audio;
mod bands;
mod core;
mod flex_radio;
mod flex_session;
mod hamlib;
mod input;
mod levels;
mod limits;
mod link;
mod output;
mod part;
mod port;
mod seams;
mod serial_ports;
mod slice_audio;
mod transmitter;
mod values;
mod windows_audio;
mod windows_serial_ports;

pub use audio::{
    audio_packet, AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam,
    AudioOutputState, AudioOutputStream, AudioPacket, NativeBuffer, NativeFormat, SampleEncoding,
    WindowsAudio,
};
pub use flex_radio::{
    ConnectionState, Datagram, FlexRadioConnection, FlexRadioDatagrams, FlexRadioSeam, LinkFailed,
    OperatingSystemFlexRadio,
};
pub use flex_session::{
    FlexCommand, FlexCommandFailure, FlexPlace, FlexReport, FlexSession, FlexSessionSeam,
    FlexSetup, SessionEnd,
};
pub use hamlib::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, Meter, RegisteredRig,
    RigCapabilities, RigModel,
};
pub use limits::{
    audio_drive, capture_clock, capture_stream, cat_link, keying_limits, level_finding,
    level_monitor, link_times, output_limits, radio_link_log, radio_mode_limits, reopen_wait,
    session_life, slice_mode, split_rule, stream_intake,
};
pub use part::{RadioController, RadioControllerSeams};
pub use port::{
    AudioBreak, AudioBreakKind, ChooseBand, HaltCause, HaltCauseSeen, HaltTransmitter,
    SetAttenuator, SetAudioDrive, SetTxPower, SliceLostAnswer,
};
pub use seams::{
    AudioJournalSeam, RadioLinkLine, RadioLinkLogSeam, ReceiveSeam, SettingsSeam, ShackSeam,
    SliceAudioValues, SliceTwinTimeSeam, TransmitSeam,
};
pub use serial_ports::{
    PcSerialPort, SerialPortEntry, SerialPortsSeam, SerialPortsUnreadable, WindowsSerialPorts,
};
pub use values::{
    AttenuatorRefusal, AudioCondition, BandOffer, BandRefusal, FrequencyRange, LevelMode,
    LevelResult, LevelWarning, MeterReadings, NamedAudioEndpoints, RadioAbility,
    RadioControllerSettings, RadioMode, RadioNotReady, Sideband, SliceTwinValues, StationValues,
    TransmitterTwinValues,
};

// The types of the built crates that stand for definitions of WsjtRustRadioController.
pub use wsjt_rust_receive::AudioBlock;
pub use wsjt_rust_settings::{BandLevel, BandPower, HamlibRig, SplitOperation};
// The passed time and its filler are transmit's.
pub use wsjt_rust_transmit::{OperatingSystemPassedTime, PassedTimeMs, PassedTimeSeam};
