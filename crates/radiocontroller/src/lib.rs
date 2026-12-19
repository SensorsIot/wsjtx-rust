//! WstxRadioController::RadioController.
//!
//! It runs on the radio thread, which it shares with the Transmit of every station and with
//! nothing else, so that a key and its release wait for no decoding and no ranking. It is made on
//! that thread and never leaves it, so none of its CodeSeams need be `Send`.
//!
//! - TransmitSeam stays on the radio thread.
//! - ReceiveSeam hands its items to the station's thread, ShackSeam, ShackUISeam and SettingsSeam
//!   theirs to the shack's. These items are `Send`, and so is what comes from those threads to the
//!   radio controller. Their fillers put an item in the other thread's queue and do not wait.
//! - SliceTwinTimeSeam reads the ShackTime, which several threads share.
//! - The fillers of the seams to the PC and to the radio keep their own threads behind the seam.
//! - The other threads read its values as the radio thread last published them.
//!
//! The radio thread takes a HaltTransmitter before everything else that waits for it.

#![forbid(unsafe_code)]

mod audio;
mod flex_radio;
mod hamlib;
mod limits;
mod part;
mod port;
mod seams;
mod serial_ports;
mod values;

pub use audio::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    AudioOutputStream, NativeBuffer, NativeFormat, SampleEncoding, WindowsAudio,
};
pub use flex_radio::{
    ConnectionState, Datagram, FlexRadioConnection, FlexRadioDatagrams, FlexRadioSeam, LinkFailed,
    OperatingSystemFlexRadio,
};
pub use hamlib::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, Meter, RegisteredRig,
    RigCapabilities, RigModel,
};
pub use limits::{
    capture_clock, capture_stream, input_limits, keying_limits, level_finding, level_monitor,
    link_times, output_limits, reopen_wait, session_life, slice_mode, split_rule, stream_intake,
    tx_level,
};
pub use part::{RadioController, RadioControllerSeams};
pub use port::{
    ChooseBand, HaltCause, HaltCauseSeen, HaltTransmitter, SetTxLevel, SetTxPower, SliceLostAnswer,
    SliceLostQuestion,
};
pub use seams::{
    ReceiveSeam, SettingsSeam, ShackSeam, ShackUISeam, SliceAudioValues, SliceTwinTimeSeam,
    TransmitSeam,
};
pub use serial_ports::{
    SerialPortEntry, SerialPortsSeam, SerialPortsUnreadable, WindowsSerialPorts,
};
pub use values::{
    ALCKnown, AudioCondition, AudioWarning, BandOffer, BandRefusal, FrequencyRange, LevelMode,
    LevelResult, LevelWarning, MeterReadings, RadioAbility, RadioControllerSettings, RadioMode,
    RadioNotReady, SessionEnd, Sideband, SliceTwinValues, StationValues, TransmitterTwinValues,
};

// The types of the built crates that stand for definitions of WstxRadioController.
pub use wstx_receive::AudioBlock;
pub use wstx_settings::{BandLevel, BandPower, HamlibRig, SplitOperation};
// The passed time and its filler are transmit's.
pub use wstx_transmit::{OperatingSystemPassedTime, PassedTimeMs, PassedTimeSeam};
