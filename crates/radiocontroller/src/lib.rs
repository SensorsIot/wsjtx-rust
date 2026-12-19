//! WstxRadioController::RadioController.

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
    ExchangeFailure, HamlibAnswer, HamlibExchange, HamlibSeam, Meter, RegisteredRig,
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
