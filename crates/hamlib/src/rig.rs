//! The calls of Hamlib: its rigs, and one open rig with its exchanges.

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::ptr;
use std::sync::OnceLock;

use wsjt_rust_radiocontroller::{
    ExchangeFailure, FrequencyRange, HamlibAnswer, HamlibExchange, Meter, RadioAbility, RadioMode,
    RegisteredRig, RigCapabilities, RigModel, Sideband,
};
use wsjt_rust_settings::HamlibRig;

use crate::exchange_end;
use crate::ffi;

/// Every rig Hamlib registers, in its order. Hamlib's list is one for the program, so it is read
/// once.
pub(crate) fn registered_rigs() -> &'static [RegisteredRig] {
    static RIGS: OnceLock<Vec<RegisteredRig>> = OnceLock::new();
    RIGS.get_or_init(|| {
        extern "C" fn each(model: u32, data: *mut c_void) -> c_int {
            // SAFETY: `data` is the Vec below, which lives and is used by nothing else while
            // rig_list_foreach_model runs.
            unsafe { (*data.cast::<Vec<u32>>()).push(model) };
            1
        }
        let mut models: Vec<u32> = Vec::new();
        // SAFETY: the OnceLock runs this once and alone, before any rig_init; `each` takes the
        // pointer as what it is.
        unsafe {
            ffi::rig_set_debug(ffi::DEBUG_NONE);
            ffi::rig_load_all_backends();
            ffi::rig_list_foreach_model(each, ptr::addr_of_mut!(models).cast());
        }
        models.into_iter().filter_map(registered_rig).collect()
    })
}

fn registered_rig(model: u32) -> Option<RegisteredRig> {
    // SAFETY: rig_get_caps gives null or the static capabilities of the model, which the shim
    // reads by Hamlib's own headers; the texts are static too.
    unsafe {
        let caps = ffi::rig_get_caps(model);
        if caps.is_null() {
            return None;
        }
        Some(RegisteredRig {
            model: RigModel(model),
            rig: HamlibRig {
                manufacturer: text(ffi::rig_get_caps_cptr(model, ffi::CAPS_MANUFACTURER)),
                model_name: text(ffi::rig_get_caps_cptr(model, ffi::CAPS_MODEL_NAME)),
                on_serial_port: port_type(model) == ffi::PORT_SERIAL,
            },
            lowest_serial_rate: i64::from(ffi::wsjt_rust_caps_rate_min(caps)),
            highest_serial_rate: i64::from(ffi::wsjt_rust_caps_rate_max(caps)),
            timeout_ms: i64::from(ffi::wsjt_rust_caps_timeout(caps)),
        })
    }
}

fn port_type(model: u32) -> u64 {
    // SAFETY: a look-up by number; an unknown model gives 0.
    unsafe { ffi::rig_get_caps_int(model, ffi::CAPS_PORT_TYPE) }
}

/// # Safety
///
/// `p` is null or a text that ends with a zero byte.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the caller's.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// One rig made by `rig_init`. It stays on the thread that made it.
pub(crate) struct OpenRig {
    pub(crate) rig: *mut ffi::Rig,
    model: u32,
    /// `rig_open` has succeeded.
    open: bool,
}

impl OpenRig {
    /// `rig_init` for the model; None where Hamlib does not make it.
    pub(crate) fn new(model: RigModel) -> Option<Self> {
        registered_rigs();
        // SAFETY: the backends are loaded; an unknown model gives null.
        let rig = unsafe { ffi::rig_init(model.0) };
        (!rig.is_null()).then_some(OpenRig {
            rig,
            model: model.0,
            open: false,
        })
    }

    /// Opens the port and gives what the rig can do.
    pub(crate) fn open(
        &mut self,
        exchange: &HamlibExchange,
        serial_port: &str,
        serial_rate: i64,
        answer_max_ms: i64,
    ) -> Result<RigCapabilities, ExchangeFailure> {
        let port_type = port_type(self.model);
        // Hamlib opens a name given even to a model that has no port.
        if port_type != ffi::PORT_NONE {
            self.configure(exchange, "rig_pathname", serial_port)?;
        }
        if port_type == ffi::PORT_SERIAL {
            self.configure(exchange, "serial_speed", &serial_rate.to_string())?;
        }
        for (name, value) in [
            ("retry", "0"),
            ("timeout_retry", "0"),
            ("auto_power_on", "0"),
            // With an interval Hamlib starts a thread of its own at the opening, which switches the
            // cache on again at a moment nobody knows. Set to 0 only after the opening, the thread
            // is there and `rig_close` does not wait for its end.
            ("poll_interval", "0"),
        ] {
            self.configure(exchange, name, value)?;
        }
        // Only some models exchange their VFOs, and only those know this name.
        if self.token("no_xchg") != ffi::CONF_END {
            self.configure(exchange, "no_xchg", "1")?;
        }
        self.bound(exchange, answer_max_ms)?;
        self.cache_off();
        // SAFETY: `rig` is from rig_init, not yet open, and used on this thread only.
        exchange_end(exchange, unsafe { ffi::rig_open(self.rig) })?;
        self.open = true;
        Ok(self.capabilities())
    }

    /// `rig_close` of an open rig. `rig_cleanup` follows when it is dropped.
    pub(crate) fn close(
        &mut self,
        exchange: &HamlibExchange,
        answer_max_ms: i64,
    ) -> Result<(), ExchangeFailure> {
        if !self.open {
            return Ok(());
        }
        // A bound Hamlib does not take leaves the one before: the port is closed all the same.
        let _ = self.bound(exchange, answer_max_ms);
        self.cache_off();
        self.open = false;
        // SAFETY: `rig` is from rig_init and open.
        exchange_end(exchange, unsafe { ffi::rig_close(self.rig) })
    }

    /// Every exchange but Open and Close.
    pub(crate) fn exchange(
        &self,
        exchange: &HamlibExchange,
        answer_max_ms: i64,
    ) -> Result<HamlibAnswer, ExchangeFailure> {
        if !self.open {
            return Err(ExchangeFailure::PortFailed);
        }
        self.can_read(exchange)?;
        self.bound(exchange, answer_max_ms)?;
        self.cache_off();
        self.drop_waiting_input();
        let end = |return_code| exchange_end(exchange, return_code);
        let done = |return_code| end(return_code).map(|()| HamlibAnswer::Done);
        let rig = self.rig;
        let vfo = ffi::VFO_CURR;
        // SAFETY: `rig` is from rig_init, open and used on this thread only; every pointer is to a
        // local of the type the function writes and lives through the call.
        unsafe {
            match *exchange {
                HamlibExchange::Open { .. } | HamlibExchange::Close => {
                    Err(ExchangeFailure::Protocol)
                }
                HamlibExchange::ReadFrequency => {
                    let mut f = f64::NAN;
                    end(ffi::rig_get_freq(rig, vfo, &mut f))?;
                    number(f).map(HamlibAnswer::Frequency)
                }
                HamlibExchange::SetFrequency(f) => done(ffi::rig_set_freq(rig, vfo, f)),
                HamlibExchange::ReadRadioMode => {
                    let (mut mode, mut width) = (0, 0);
                    end(ffi::rig_get_mode(rig, vfo, &mut mode, &mut width))?;
                    Ok(HamlibAnswer::RadioMode(radio_mode(mode)))
                }
                HamlibExchange::SetRadioMode { mode, passband_hz } => {
                    let mode = hamlib_mode(mode)?;
                    let width = passband_width(passband_hz)?;
                    done(ffi::rig_set_mode(rig, vfo, mode, width))
                }
                HamlibExchange::ReadSplit => {
                    let (mut split, mut tx_vfo) = (0, 0);
                    end(ffi::rig_get_split_vfo(rig, vfo, &mut split, &mut tx_vfo))?;
                    Ok(HamlibAnswer::Switch(split != 0))
                }
                HamlibExchange::SetSplit(on) => {
                    let tx_vfo = if on { ffi::VFO_B } else { ffi::VFO_A };
                    done(ffi::rig_set_split_vfo(rig, vfo, c_int::from(on), tx_vfo))
                }
                HamlibExchange::ReadSecondVfo => {
                    let mut f = f64::NAN;
                    end(ffi::rig_get_split_freq(rig, vfo, &mut f))?;
                    number(f).map(HamlibAnswer::Frequency)
                }
                HamlibExchange::SetSecondVfo(f) => done(ffi::rig_set_split_freq(rig, vfo, f)),
                HamlibExchange::SetSecondVfoRadioMode { mode, passband_hz } => {
                    let mode = hamlib_mode(mode)?;
                    let width = passband_width(passband_hz)?;
                    done(ffi::rig_set_split_mode(rig, vfo, mode, width))
                }
                HamlibExchange::ReadTransmitting => {
                    let mut ptt = -1;
                    end(ffi::rig_get_ptt(rig, vfo, &mut ptt))?;
                    transmitting(ptt).map(HamlibAnswer::Switch)
                }
                HamlibExchange::Key { data_input } => {
                    let ptt = if data_input {
                        ffi::PTT_ON_DATA
                    } else {
                        ffi::PTT_ON
                    };
                    done(ffi::rig_set_ptt(rig, vfo, ptt))
                }
                HamlibExchange::Release => done(ffi::rig_set_ptt(rig, vfo, ffi::PTT_OFF)),
                HamlibExchange::ReadVox => {
                    let mut on = 0;
                    end(ffi::rig_get_func(rig, vfo, ffi::FUNC_VOX, &mut on))?;
                    Ok(HamlibAnswer::Switch(on != 0))
                }
                HamlibExchange::SetVox(on) => {
                    done(ffi::rig_set_func(rig, vfo, ffi::FUNC_VOX, c_int::from(on)))
                }
                HamlibExchange::ReadOutputPower => self.read_level(exchange, ffi::LEVEL_RFPOWER),
                HamlibExchange::SetOutputPower(power) => {
                    let mut value = no_value();
                    value.f = power as f32;
                    done(ffi::rig_set_level(rig, vfo, ffi::LEVEL_RFPOWER, value))
                }
                HamlibExchange::ReadMeter(meter) => self.read_level(exchange, meter_level(meter)),
                HamlibExchange::ReadAttenuator => self
                    .read_db(exchange, ffi::LEVEL_ATT)
                    .map(|db| HamlibAnswer::Number(i64::from(db))),
                HamlibExchange::SetAttenuator(db) => {
                    let mut value = no_value();
                    value.i = c_int::try_from(db).map_err(|_| ExchangeFailure::Rejected)?;
                    done(ffi::rig_set_level(rig, vfo, ffi::LEVEL_ATT, value))
                }
                HamlibExchange::ReadPreamp => {
                    let db = self.read_db(exchange, ffi::LEVEL_PREAMP)?;
                    self.preamp_number(db).map(HamlibAnswer::Number)
                }
            }
        }
    }

    fn read_level(
        &self,
        exchange: &HamlibExchange,
        level: u64,
    ) -> Result<HamlibAnswer, ExchangeFailure> {
        let mut value = no_value();
        // SAFETY: `rig` is open and used on this thread only. Every level read here is one of
        // Hamlib's floating-point levels, so it writes `f`.
        let level = unsafe {
            let code = ffi::rig_get_level(self.rig, ffi::VFO_CURR, level, &mut value);
            exchange_end(exchange, code)?;
            value.f
        };
        // By its shortest decimal form, so that 0.35 of Hamlib's f32 is 0.35 here too.
        let level = level.to_string().parse().unwrap_or(f64::NAN);
        number(level).map(HamlibAnswer::Level)
    }

    /// One of Hamlib's levels in whole dB, 0 while what it is the level of is off.
    fn read_db(&self, exchange: &HamlibExchange, level: u64) -> Result<c_int, ExchangeFailure> {
        // A call that writes nothing must not pass for one that says off.
        let mut value = no_value();
        value.i = -1;
        // SAFETY: `rig` is open and used on this thread only. Every level read here is one of
        // Hamlib's integer levels, so it writes `i`.
        let db = unsafe {
            let code = ffi::rig_get_level(self.rig, ffi::VFO_CURR, level, &mut value);
            exchange_end(exchange, code)?;
            value.i
        };
        if db < 0 {
            return Err(ExchangeFailure::Protocol);
        }
        Ok(db)
    }

    /// The number at the radio of the preamp of so many dB: its place in the model's list, from 1.
    fn preamp_number(&self, db: c_int) -> Result<i64, ExchangeFailure> {
        if db == 0 {
            return Ok(0);
        }
        // SAFETY: a look-up by number; an unknown model gives null.
        let caps = unsafe { ffi::rig_get_caps(self.model) };
        if caps.is_null() {
            return Err(ExchangeFailure::Protocol);
        }
        // SAFETY: `caps` is the static capabilities of the model; the shim checks the index.
        let entry = |i| unsafe { ffi::wsjt_rust_caps_preamp(caps, i) };
        let place = (0..).map(entry).take_while(|entry| *entry != 0);
        (1..)
            .zip(place)
            .find_map(|(number, entry)| (entry == db).then_some(number))
            .ok_or(ExchangeFailure::Protocol)
    }

    /// Fails with Unavailable a reading the model has no function for: Hamlib would answer some of
    /// them with an assumed value.
    fn can_read(&self, exchange: &HamlibExchange) -> Result<(), ExchangeFailure> {
        let has = match exchange {
            HamlibExchange::ReadFrequency => self.has_function(ffi::FUNCTION_GET_FREQ),
            HamlibExchange::ReadRadioMode => self.has_function(ffi::FUNCTION_GET_MODE),
            HamlibExchange::ReadSplit => self.has_function(ffi::FUNCTION_GET_SPLIT_VFO),
            HamlibExchange::ReadSecondVfo => self.has_function(ffi::FUNCTION_GET_SPLIT_FREQ),
            HamlibExchange::ReadTransmitting => self.has_function(ffi::FUNCTION_GET_PTT),
            // SAFETY: `rig` is from rig_init; it is only looked up.
            HamlibExchange::ReadVox => unsafe {
                ffi::rig_has_get_func(self.rig, ffi::FUNC_VOX) != 0
            },
            HamlibExchange::ReadOutputPower => self.gives_level(ffi::LEVEL_RFPOWER),
            HamlibExchange::ReadMeter(meter) => self.gives_level(meter_level(*meter)),
            HamlibExchange::ReadAttenuator => self.gives_level(ffi::LEVEL_ATT),
            HamlibExchange::ReadPreamp => self.gives_level(ffi::LEVEL_PREAMP),
            _ => true,
        };
        if has {
            Ok(())
        } else {
            Err(ExchangeFailure::Unavailable)
        }
    }

    fn has_function(&self, function: c_int) -> bool {
        // SAFETY: a look-up by number; what it gives is compared and never called.
        unsafe { !ffi::rig_get_function_ptr(self.model, function).is_null() }
    }

    fn gives_level(&self, level: u64) -> bool {
        // SAFETY: `rig` is from rig_init; it is only looked up.
        unsafe { ffi::rig_has_get_level(self.rig, level) != 0 }
    }

    fn capabilities(&self) -> RigCapabilities {
        // SAFETY: look-ups in the open rig and in the static capabilities of its model.
        let (ptt_type, sets_power, caps) = unsafe {
            (
                ffi::rig_get_caps_int(self.model, ffi::CAPS_PTT_TYPE),
                ffi::rig_has_set_level(self.rig, ffi::LEVEL_RFPOWER) != 0,
                ffi::rig_get_caps(self.model),
            )
        };
        let keyed_by_cat = ptt_type == ffi::PTT_TYPE_RIG || ptt_type == ffi::PTT_TYPE_RIG_MICDATA;
        let abilities = [
            (
                RadioAbility::KeyOverLink,
                keyed_by_cat && self.has_function(ffi::FUNCTION_SET_PTT),
            ),
            (RadioAbility::SetPower, sets_power),
            (
                RadioAbility::Split,
                self.has_function(ffi::FUNCTION_SET_SPLIT_VFO)
                    && self.has_function(ffi::FUNCTION_SET_SPLIT_FREQ),
            ),
            (RadioAbility::ReadAlc, self.gives_level(ffi::LEVEL_ALC)),
        ]
        .into_iter()
        .filter_map(|(ability, has)| has.then_some(ability))
        .collect();

        let mut data_mode_in_ranges = false;
        let mut lists = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut filter_modes = 0;
        let mut smallest_attenuator_db = None;
        if !caps.is_null() {
            for (number, list) in (0..).zip(lists.iter_mut()) {
                for (range, modes) in ranges(caps, number) {
                    data_mode_in_ranges |= modes & ffi::MODE_PKTUSB != 0;
                    list.push(range);
                }
            }
            // SAFETY: `caps` is the static capabilities of the model.
            filter_modes = unsafe { ffi::wsjt_rust_caps_filter_modes(caps) };
            // SAFETY: as above; the shim checks the index.
            let entry = |i| unsafe { ffi::wsjt_rust_caps_attenuator(caps, i) };
            // Hamlib does not promise the order of the list.
            smallest_attenuator_db = (0..)
                .map(entry)
                .take_while(|db| *db != 0)
                .filter(|db| *db > 0)
                .min()
                .map(i64::from);
        }
        let [rx_1, tx_1, rx_2, tx_2] = lists;
        RigCapabilities {
            abilities,
            data_mode_in_ranges,
            data_mode_in_filters: filter_modes & ffi::MODE_PKTUSB != 0,
            rx_range_lists: [rx_1, rx_2],
            tx_range_lists: [tx_1, tx_2],
            ptt_mic_and_data: ptt_type == ffi::PTT_TYPE_RIG_MICDATA,
            smallest_attenuator_db,
        }
    }

    fn configure(
        &self,
        exchange: &HamlibExchange,
        name: &str,
        value: &str,
    ) -> Result<(), ExchangeFailure> {
        let Ok(value) = CString::new(value) else {
            return Err(ExchangeFailure::Rejected);
        };
        let token = self.token(name);
        // SAFETY: `rig` is from rig_init and used on this thread only; the text lives through the
        // call.
        exchange_end(exchange, unsafe {
            ffi::rig_set_conf(self.rig, token, value.as_ptr())
        })
    }

    /// Hamlib's number of a setting; CONF_END where the model has none of this name.
    fn token(&self, name: &str) -> c_long {
        let Ok(name) = CString::new(name) else {
            return ffi::CONF_END;
        };
        // SAFETY: `rig` is from rig_init; the text lives through the call.
        unsafe { ffi::rig_token_lookup(self.rig, name.as_ptr()) }
    }

    /// The longest wait for one answer of the radio. Hamlib takes it on an open rig too.
    fn bound(&self, exchange: &HamlibExchange, answer_max_ms: i64) -> Result<(), ExchangeFailure> {
        self.configure(exchange, "timeout", &answer_max_ms.max(1).to_string())
    }

    fn cache_off(&self) {
        // SAFETY: `rig` is from rig_init and used on this thread only.
        unsafe { ffi::rig_set_cache_timeout_ms(self.rig, ffi::CACHE_ALL, 0) };
    }

    /// An answer that came after its time must not be taken for the next one.
    fn drop_waiting_input(&self) {
        // SAFETY: `rig` is open; the pointer is null or the port of this rig.
        unsafe {
            let port = ffi::rig_data_pointer(self.rig, ffi::PTRX_RIGPORT);
            if !port.is_null() {
                ffi::rig_flush(port);
            }
        }
    }
}

impl Drop for OpenRig {
    fn drop(&mut self) {
        // SAFETY: `rig` is from rig_init and not used after this.
        unsafe {
            if self.open {
                ffi::rig_close(self.rig);
            }
            ffi::rig_cleanup(self.rig);
        }
    }
}

/// A value_t of zeros.
fn no_value() -> ffi::Value {
    ffi::Value {
        b: ffi::Bytes {
            l: 0,
            d: ptr::null_mut(),
        },
    }
}

/// The ranges of one list, each with its modes. `list` is numbered as the shim does it.
fn ranges(
    caps: *const ffi::RigCaps,
    list: c_int,
) -> impl Iterator<Item = (FrequencyRange, u64)> + 'static {
    (0..).map_while(move |i| {
        let (mut low, mut high, mut modes) = (0.0, 0.0, 0);
        // SAFETY: `caps` is the static capabilities of a registered model; the shim checks the
        // list and the index and writes to three locals.
        let there =
            unsafe { ffi::wsjt_rust_caps_range(caps, list, i, &mut low, &mut high, &mut modes) };
        (there != 0).then(|| {
            let range = FrequencyRange {
                low_hz: low.round() as i64,
                high_hz: high.round() as i64,
            };
            (range, modes)
        })
    })
}

fn number(value: f64) -> Result<f64, ExchangeFailure> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ExchangeFailure::Protocol)
    }
}

fn meter_level(meter: Meter) -> u64 {
    match meter {
        Meter::Alc => ffi::LEVEL_ALC,
        Meter::Po => ffi::LEVEL_RFPOWER_METER,
        Meter::Swr => ffi::LEVEL_SWR,
    }
}

pub(crate) fn transmitting(ptt: c_int) -> Result<bool, ExchangeFailure> {
    match ptt {
        ffi::PTT_OFF => Ok(false),
        ffi::PTT_ON | ffi::PTT_ON_MIC | ffi::PTT_ON_DATA => Ok(true),
        _ => Err(ExchangeFailure::Protocol),
    }
}

pub(crate) fn radio_mode(mode: u64) -> RadioMode {
    let sideband = match mode {
        ffi::MODE_USB | ffi::MODE_PKTUSB => Some(Sideband::Usb),
        ffi::MODE_LSB | ffi::MODE_PKTLSB => Some(Sideband::Lsb),
        _ => None,
    };
    RadioMode {
        sideband,
        data: mode == ffi::MODE_PKTUSB || mode == ffi::MODE_PKTLSB,
    }
}

fn hamlib_mode(mode: RadioMode) -> Result<u64, ExchangeFailure> {
    match (mode.sideband, mode.data) {
        (Some(Sideband::Usb), true) => Ok(ffi::MODE_PKTUSB),
        (Some(Sideband::Usb), false) => Ok(ffi::MODE_USB),
        (Some(Sideband::Lsb), true) => Ok(ffi::MODE_PKTLSB),
        (Some(Sideband::Lsb), false) => Ok(ffi::MODE_LSB),
        (None, _) => Err(ExchangeFailure::Rejected),
    }
}

/// Hamlib's `pbwidth_t` of a passband width in Hz; none is RIG_PASSBAND_NOCHANGE. A width that is
/// no positive `long` is no width Hamlib can take.
pub(crate) fn passband_width(passband_hz: Option<i64>) -> Result<c_long, ExchangeFailure> {
    match passband_hz {
        None => Ok(ffi::PASSBAND_NOCHANGE),
        Some(hz) => c_long::try_from(hz)
            .ok()
            .filter(|width| *width > 0)
            .ok_or(ExchangeFailure::Rejected),
    }
}
