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
    pub rig: wsjt_rust_settings::HamlibRig,
    /// The lowest serial rate of the model, in baud: `serial_rate_min` of its `rig_caps`.
    pub lowest_serial_rate: i64,
    /// The highest serial rate of the model, in baud: `serial_rate_max` of its `rig_caps`.
    pub highest_serial_rate: i64,
    /// The time Hamlib gives the model for one answer: `timeout` of its `rig_caps`.
    pub timeout_ms: i64,
}

/// One exchange with the radio.
#[derive(Debug, Clone, PartialEq)]
pub enum HamlibExchange {
    /// `rig_init`, `rig_set_conf` and `rig_open`: the radio of `model` on `serial_port` at
    /// `serial_rate`; every other serial setting is Hamlib's for the model. `retry` and
    /// `timeout_retry` are 0, so that Hamlib repeats nothing, `no_xchg` is 1, and Hamlib does not
    /// switch the radio on.
    Open {
        /// The rig.
        model: RigModel,
        /// The name of the serial port, COMn.
        serial_port: String,
        /// The serial rate, in baud.
        serial_rate: i64,
    },
    /// `rig_close` and `rig_cleanup`. It follows every Open, also one that failed, with an
    /// `answer_max_ms` of at most keying_limits::CLOSING_RELEASE_MAX_MS. On return
    /// (`ready`) the port is closed, whatever its end ('CL-008-04').
    Close,
    /// `rig_get_freq` of the VFO in use.
    ReadFrequency,
    /// `rig_set_freq` of the VFO in use.
    SetFrequency(f64),
    /// `rig_get_mode`.
    ReadRadioMode,
    /// `rig_set_mode`, with the passband width `passband_hz` (passbandSet), or without one
    /// (RIG_PASSBAND_NOCHANGE): the radio keeps the width it has.
    SetRadioMode {
        /// The RadioMode.
        mode: RadioMode,
        /// The passband width in Hz; none for no width.
        passband_hz: Option<i64>,
    },
    /// `rig_get_split_vfo`.
    ReadSplit,
    /// `rig_set_split_vfo`, to send on the second VFO or not.
    SetSplit(bool),
    /// `rig_get_split_freq`.
    ReadSecondVfo,
    /// `rig_set_split_freq`.
    SetSecondVfo(f64),
    /// `rig_set_split_mode`, with a passband width or without one, as SetRadioMode.
    SetSecondVfoRadioMode {
        /// The RadioMode.
        mode: RadioMode,
        /// The passband width in Hz; none for no width.
        passband_hz: Option<i64>,
    },
    /// `rig_get_ptt`. An answer that is none of Hamlib's PTT constants fails with Protocol.
    ReadTransmitting,
    /// `rig_set_ptt`, on.
    Key {
        /// RIG_PTT_ON_DATA, the key of the data input, else RIG_PTT_ON. The part gives true exactly
        /// where `RigCapabilities::ptt_mic_and_data` is true ('CL-008-09').
        data_input: bool,
    },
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
    /// `rig_get_level` of RIG_LEVEL_ATT.
    ReadAttenuator,
    /// `rig_set_level` of RIG_LEVEL_ATT, in whole dB; 0 switches it off.
    SetAttenuator(i64),
    /// `rig_get_level` of RIG_LEVEL_PREAMP. Hamlib gives the preamp in dB; its number at the radio
    /// is the place of these dB in `preamp` of the model's `rig_caps`, from 1. Of dB that are not in
    /// that list the exchange fails with Protocol.
    ReadPreamp,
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

/// What a rig can do, as Hamlib's capabilities of the open rig say it, unjudged: the part makes
/// dataRadioMode and the ranges of them ('CL-044-15').
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigCapabilities {
    /// What the rig can do, without DataRadioMode.
    pub abilities: Vec<RadioAbility>,
    /// The modes of its ranges name the USB data mode.
    pub data_mode_in_ranges: bool,
    /// The modes of its filters name the USB data mode.
    pub data_mode_in_filters: bool,
    /// The ranges the rig receives in, as each of Hamlib's two lists names them.
    pub rx_range_lists: [Vec<FrequencyRange>; 2],
    /// The ranges the rig may transmit in, as each of Hamlib's two lists names them.
    pub tx_range_lists: [Vec<FrequencyRange>; 2],
    /// Its PTT type is RIG_PTT_RIG_MICDATA: Hamlib keys the microphone and the data input.
    pub ptt_mic_and_data: bool,
    /// The smallest value above 0 in `attenuator` of its `rig_caps`, in whole dB; none where that
    /// list is empty.
    pub smallest_attenuator_db: Option<i64>,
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
    /// Of ReadAttenuator, in whole dB, and of ReadPreamp, its number at the radio; 0 while it is
    /// off.
    Number(i64),
}

/// How an exchange failed, by Hamlib's return code ('CL-008-06').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExchangeFailure {
    /// The radio or Hamlib refused this command or value: RIG_ERJCTED, RIG_EINVAL, RIG_ELIMIT,
    /// RIG_EDOM, RIG_EVFO, RIG_ENTARGET, and for a reading RIG_ETRUNC. Every exchange but a
    /// reading and Open ends with Done at RIG_ETRUNC: it was carried out.
    Rejected,
    /// The radio's answer was not understood, and every code no other failure names: RIG_EPROTO,
    /// RIG_BUSERROR, RIG_EINTERNAL, for Open RIG_ETRUNC, and the rest.
    Protocol,
    /// One of the two times of the exchange has passed: RIG_ETIMEOUT, or `exchange_max_ms`.
    Timeout,
    /// The serial port failed or could not be opened: RIG_EIO, RIG_EACCESS, RIG_ECONF.
    PortFailed,
    /// Hamlib has no way to ask the model for this value or to set it, and nothing went to the
    /// radio: RIG_ENAVAIL, RIG_ENIMPL, RIG_EDEPRECATED, and a reading the model has no function
    /// for.
    Unavailable,
}

/// The two times of an exchange; both set when the exchange begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExchangeTimes {
    /// The longest wait for each single answer of the radio, given to Hamlib as its `timeout`: the
    /// model's own time (`RegisteredRig::timeout_ms`), at most `exchange_max_ms`. Where a search
    /// asks the kept place again, it is that time divided by port_search::KEPT_AGAIN_DIVISOR. For a
    /// Close, and for the release and the setting back of the dial before the close of a link, it is
    /// also at most keying_limits::CLOSING_RELEASE_MAX_MS.
    pub answer_max_ms: i64,
    /// The latest end of the whole exchange, counted from `begin`.
    pub exchange_max_ms: i64,
}

/// The linked Hamlib, one radio at a time: RadioController::catPort (~CatPort) of a radio through
/// CAT, and the rigs of RadioController::hamlibRigs. Its filler needs `unsafe` and stands in a crate
/// of its own.
///
/// What the filler owes beyond each operation:
///
/// - It sets Hamlib's cache to 0 before every call, and drops the input that waits (`rig_flush` on
///   the port of `rig_data_pointer(rig, RIG_PTRX_RIGPORT)`) before every command.
/// - It looks for the model's function before a reading: without one `rig_get_ptt` and
///   `rig_get_split_vfo` return RIG_OK with an assumed value.
/// - It takes a value only with RIG_OK: after a timeout `rig_get_freq` still writes the old one.
/// - It reads `rig_caps` through a C shim.
///
/// While Hamlib believes the PTT on, it drops a setting of the mode or of the split and returns
/// RIG_OK: Done does not say that the radio has it.
pub trait HamlibSeam {
    /// Every rig Hamlib registers, in its order. It opens nothing.
    fn rigs(&self) -> Vec<RegisteredRig>;
    /// Begins an exchange. The radio controller calls it only while `ready` is true, so that the
    /// times count from the moment the exchange goes out.
    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes);
    /// The end of the exchange begun, given once; none while it runs. Every exchange begun ends
    /// here, also one whose end changes nothing for the radio controller. At `exchange_max_ms` it
    /// is Timeout although Hamlib's call still runs; the call runs out and its result is dropped.
    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>>;
    /// No call of Hamlib runs, and the end of the last exchange has been given.
    fn ready(&self) -> bool;
}
