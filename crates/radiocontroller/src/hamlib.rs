//! The CodeSeam to the linked Hamlib: CatLink of a radio through CAT.
//!
//! Each operation names the function of Hamlib's public C API its filler calls. An exchange holds
//! the thread that calls Hamlib for as long as the radio takes, so the filler calls Hamlib on a
//! thread of its own and no operation of the seam waits. The part decides everything else: the
//! order, the times, what is set again and what a failure means.

use crate::values::{FrequencyRange, RadioAbility, RadioMode};

/// Hamlib's number of a rig, `rig_model_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RigModel(pub u32);

/// One rig Hamlib registers, as `rig_load_all_backends` and `rig_list_foreach_model` give it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RegisteredRig {
    /// The number by which it is opened.
    pub model: RigModel,
    /// What RadioController::hamlibRigs says of it, from `rig_get_caps_cptr` and
    /// `rig_get_caps_int`.
    pub rig: wstx_settings::HamlibRig,
    /// The lowest serial rate of the model, in baud: `serial_rate_min` of its `rig_caps`.
    pub lowest_serial_rate: i64,
    /// The highest serial rate of the model, in baud: `serial_rate_max` of its `rig_caps`.
    pub highest_serial_rate: i64,
    /// The time Hamlib gives the model for an answer: `timeout` of its `rig_caps`.
    pub timeout_ms: i64,
}

/// One exchange with the radio.
#[derive(Debug, Clone, PartialEq)]
pub enum HamlibExchange {
    /// `rig_init`, `rig_set_conf` and `rig_open`: the radio of `model` on `serial_port` at
    /// `serial_rate`; every other serial setting is Hamlib's for the model. Hamlib repeats nothing
    /// by itself, keeps no value in a cache and does not switch the radio on.
    Open {
        /// The rig.
        model: RigModel,
        /// The name of the serial port, COMn.
        serial_port: String,
        /// The serial rate, in baud.
        serial_rate: i64,
    },
    /// `rig_close` and `rig_cleanup`.
    Close,
    /// `rig_get_freq` of the VFO in use.
    ReadFrequency,
    /// `rig_set_freq` of the VFO in use.
    SetFrequency(f64),
    /// `rig_get_mode`.
    ReadRadioMode,
    /// `rig_set_mode`, with the radio's own passband.
    SetRadioMode(RadioMode),
    /// `rig_get_split_vfo`.
    ReadSplit,
    /// `rig_set_split_vfo`, to send on the second VFO or not.
    SetSplit(bool),
    /// `rig_get_split_freq`.
    ReadSecondVfo,
    /// `rig_set_split_freq`.
    SetSecondVfo(f64),
    /// `rig_set_split_mode`, with the radio's own passband.
    SetSecondVfoRadioMode(RadioMode),
    /// `rig_get_ptt`.
    ReadTransmitting,
    /// `rig_set_ptt`, on, with the audio of the data input.
    Key,
    /// `rig_set_ptt`, off.
    Release,
    /// `rig_get_func` of RIG_FUNC_VOX.
    ReadVox,
    /// `rig_set_func` of RIG_FUNC_VOX.
    SetVox(bool),
    /// `rig_get_level` of RIG_LEVEL_RFPOWER, 0 to 1.
    ReadOutputPower,
    /// `rig_set_level` of RIG_LEVEL_RFPOWER, 0 to 1.
    SetOutputPower(f64),
    /// `rig_get_level` of the meter.
    ReadMeter(Meter),
}

/// A meter of the radio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meter {
    /// RIG_LEVEL_ALC.
    Alc,
    /// RIG_LEVEL_RFPOWER_METER.
    Po,
    /// RIG_LEVEL_SWR.
    Swr,
}

/// What a rig can do, as Hamlib's capabilities of the open rig say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigCapabilities {
    /// What the rig can do.
    pub abilities: Vec<RadioAbility>,
    /// The ranges the rig receives in.
    pub rx_ranges: Vec<FrequencyRange>,
    /// The ranges the rig may transmit in.
    pub tx_ranges: Vec<FrequencyRange>,
}

/// The answer of an exchange that succeeded.
#[derive(Debug, Clone, PartialEq)]
pub enum HamlibAnswer {
    /// Of Open.
    Opened(RigCapabilities),
    /// Of Close and of every exchange that sets a value, keys or releases.
    Done,
    /// Of ReadFrequency and ReadSecondVfo, in Hz.
    Frequency(f64),
    /// Of ReadRadioMode.
    RadioMode(RadioMode),
    /// Of ReadSplit, ReadTransmitting and ReadVox.
    Switch(bool),
    /// Of ReadOutputPower and ReadMeter, as Hamlib gives it: the ALC and the output power on the
    /// scale 0 to 1, the SWR as its ratio. The part scales and rounds it ('CL-008-17').
    Level(f64),
}

/// How an exchange failed, by Hamlib's return code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExchangeFailure {
    /// The radio or Hamlib refused it: RIG_ERJCTED, RIG_EINVAL, RIG_ENAVAIL and the like.
    Rejected,
    /// The radio's answer was not understood: RIG_EPROTO.
    Protocol,
    /// The radio did not answer in time: RIG_ETIMEOUT.
    Timeout,
    /// The serial port failed or could not be opened: RIG_EIO.
    PortFailed,
}

/// The linked Hamlib, one radio at a time. Its filler needs `unsafe` and stands in a crate of its
/// own.
pub trait HamlibSeam {
    /// Every rig Hamlib registers, in its order. It opens nothing.
    fn rigs(&self) -> Vec<RegisteredRig>;
    /// Begins an exchange. The radio controller begins one only when the one before has ended. The
    /// exchange ends at the latest `timeout_ms` after this call, with Timeout where the radio has
    /// not answered; nothing that arrives meanwhile extends it ('CL-008-06').
    fn begin(&mut self, exchange: HamlibExchange, timeout_ms: i64);
    /// The end of the exchange begun, given once; none while it runs. Every exchange begun ends
    /// here, also one whose end changes nothing for the radio controller.
    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>>;
}
