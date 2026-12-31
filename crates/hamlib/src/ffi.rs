//! Hamlib 4.7.2 for Windows x64 as its `rig.h` declares it, and the shim over its `struct rig_caps`.
//! `long` has 32 bits there.

use std::ffi::{c_char, c_int, c_long, c_void};

pub(crate) const VFO_CURR: u32 = 1 << 29;
pub(crate) const VFO_A: u32 = 1;
pub(crate) const VFO_B: u32 = 1 << 1;
pub(crate) const MODE_USB: u64 = 1 << 2;
pub(crate) const MODE_LSB: u64 = 1 << 3;
pub(crate) const MODE_PKTLSB: u64 = 1 << 10;
pub(crate) const MODE_PKTUSB: u64 = 1 << 11;
pub(crate) const PASSBAND_NOCHANGE: c_long = -1;
pub(crate) const PTT_OFF: c_int = 0;
pub(crate) const PTT_ON: c_int = 1;
pub(crate) const PTT_ON_MIC: c_int = 2;
pub(crate) const PTT_ON_DATA: c_int = 3;
pub(crate) const FUNC_VOX: u64 = 1 << 3;
pub(crate) const LEVEL_PREAMP: u64 = 1;
pub(crate) const LEVEL_ATT: u64 = 1 << 1;
pub(crate) const LEVEL_RFPOWER: u64 = 1 << 12;
pub(crate) const LEVEL_SWR: u64 = 1 << 28;
pub(crate) const LEVEL_ALC: u64 = 1 << 29;
pub(crate) const LEVEL_RFPOWER_METER: u64 = 1 << 32;

/// enum rig_port_e.
pub(crate) const PORT_NONE: u64 = 0;
pub(crate) const PORT_SERIAL: u64 = 1;
/// enum ptt_type_t.
pub(crate) const PTT_TYPE_RIG: u64 = 1;
pub(crate) const PTT_TYPE_RIG_MICDATA: u64 = 5;

/// enum rig_caps_int_e and rig_caps_cptr_e.
pub(crate) const CAPS_PORT_TYPE: c_int = 2;
pub(crate) const CAPS_PTT_TYPE: c_int = 3;
pub(crate) const CAPS_MANUFACTURER: c_int = 1;
pub(crate) const CAPS_MODEL_NAME: c_int = 2;

/// enum rig_function_e.
pub(crate) const FUNCTION_GET_FREQ: c_int = 5;
pub(crate) const FUNCTION_GET_MODE: c_int = 7;
pub(crate) const FUNCTION_SET_PTT: c_int = 10;
pub(crate) const FUNCTION_GET_PTT: c_int = 11;
pub(crate) const FUNCTION_SET_SPLIT_FREQ: c_int = 17;
pub(crate) const FUNCTION_GET_SPLIT_FREQ: c_int = 18;
pub(crate) const FUNCTION_SET_SPLIT_VFO: c_int = 22;
pub(crate) const FUNCTION_GET_SPLIT_VFO: c_int = 23;

/// enum rig_ptrx_t.
pub(crate) const PTRX_RIGPORT: c_int = 1;
/// enum hamlib_cache_t.
pub(crate) const CACHE_ALL: c_int = 0;
/// RIG_CONF_END.
pub(crate) const CONF_END: c_long = 0;
/// enum rig_debug_level_e.
pub(crate) const DEBUG_NONE: c_int = 0;

/// enum rig_errcode_e; a function returns it negative.
pub(crate) mod errors {
    pub(crate) const EINVAL: i32 = 1;
    pub(crate) const ECONF: i32 = 2;
    pub(crate) const ENIMPL: i32 = 4;
    pub(crate) const ETIMEOUT: i32 = 5;
    pub(crate) const EIO: i32 = 6;
    pub(crate) const ERJCTED: i32 = 9;
    pub(crate) const ETRUNC: i32 = 10;
    pub(crate) const ENAVAIL: i32 = 11;
    pub(crate) const ENTARGET: i32 = 12;
    pub(crate) const EVFO: i32 = 16;
    pub(crate) const EDOM: i32 = 17;
    pub(crate) const EDEPRECATED: i32 = 18;
    pub(crate) const ELIMIT: i32 = 21;
    pub(crate) const EACCESS: i32 = 22;
}

/// RIG, only ever behind a pointer.
#[repr(C)]
pub(crate) struct Rig {
    _private: [u8; 0],
}

/// struct rig_caps, only ever behind a pointer.
#[repr(C)]
pub(crate) struct RigCaps {
    _private: [u8; 0],
}

/// The member `b` of value_t, which gives the union its size.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Bytes {
    pub(crate) l: c_int,
    pub(crate) d: *mut u8,
}

/// value_t.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) union Value {
    pub(crate) i: c_int,
    pub(crate) f: f32,
    pub(crate) b: Bytes,
}

#[link(name = "libhamlib-4", kind = "raw-dylib")]
extern "C" {
    pub(crate) fn rig_set_debug(level: c_int);
    pub(crate) fn rig_load_all_backends() -> c_int;
    pub(crate) fn rig_list_foreach_model(
        each: extern "C" fn(u32, *mut c_void) -> c_int,
        data: *mut c_void,
    ) -> c_int;
    pub(crate) fn rig_get_caps(model: u32) -> *const RigCaps;
    pub(crate) fn rig_get_caps_int(model: u32, what: c_int) -> u64;
    pub(crate) fn rig_get_caps_cptr(model: u32, what: c_int) -> *const c_char;
    pub(crate) fn rig_get_function_ptr(model: u32, function: c_int) -> *mut c_void;
    pub(crate) fn rig_init(model: u32) -> *mut Rig;
    pub(crate) fn rig_open(rig: *mut Rig) -> c_int;
    pub(crate) fn rig_close(rig: *mut Rig) -> c_int;
    pub(crate) fn rig_cleanup(rig: *mut Rig) -> c_int;
    pub(crate) fn rig_token_lookup(rig: *mut Rig, name: *const c_char) -> c_long;
    pub(crate) fn rig_set_conf(rig: *mut Rig, token: c_long, value: *const c_char) -> c_int;
    pub(crate) fn rig_set_cache_timeout_ms(rig: *mut Rig, which: c_int, ms: c_int) -> c_int;
    pub(crate) fn rig_data_pointer(rig: *mut Rig, which: c_int) -> *mut c_void;
    pub(crate) fn rig_flush(port: *mut c_void) -> c_int;
    pub(crate) fn rig_get_freq(rig: *mut Rig, vfo: u32, f: *mut f64) -> c_int;
    pub(crate) fn rig_set_freq(rig: *mut Rig, vfo: u32, f: f64) -> c_int;
    pub(crate) fn rig_get_mode(
        rig: *mut Rig,
        vfo: u32,
        mode: *mut u64,
        width: *mut c_long,
    ) -> c_int;
    pub(crate) fn rig_set_mode(rig: *mut Rig, vfo: u32, mode: u64, width: c_long) -> c_int;
    pub(crate) fn rig_get_split_vfo(
        rig: *mut Rig,
        vfo: u32,
        split: *mut c_int,
        tx_vfo: *mut u32,
    ) -> c_int;
    pub(crate) fn rig_set_split_vfo(rig: *mut Rig, vfo: u32, split: c_int, tx_vfo: u32) -> c_int;
    pub(crate) fn rig_get_split_freq(rig: *mut Rig, vfo: u32, f: *mut f64) -> c_int;
    pub(crate) fn rig_set_split_freq(rig: *mut Rig, vfo: u32, f: f64) -> c_int;
    pub(crate) fn rig_set_split_mode(rig: *mut Rig, vfo: u32, mode: u64, width: c_long) -> c_int;
    pub(crate) fn rig_get_ptt(rig: *mut Rig, vfo: u32, ptt: *mut c_int) -> c_int;
    pub(crate) fn rig_set_ptt(rig: *mut Rig, vfo: u32, ptt: c_int) -> c_int;
    pub(crate) fn rig_get_func(rig: *mut Rig, vfo: u32, func: u64, on: *mut c_int) -> c_int;
    pub(crate) fn rig_set_func(rig: *mut Rig, vfo: u32, func: u64, on: c_int) -> c_int;
    pub(crate) fn rig_get_level(rig: *mut Rig, vfo: u32, level: u64, value: *mut Value) -> c_int;
    pub(crate) fn rig_set_level(rig: *mut Rig, vfo: u32, level: u64, value: Value) -> c_int;
    pub(crate) fn rig_has_get_level(rig: *mut Rig, level: u64) -> u64;
    pub(crate) fn rig_has_set_level(rig: *mut Rig, level: u64) -> u64;
    pub(crate) fn rig_has_get_func(rig: *mut Rig, func: u64) -> u64;
}

extern "C" {
    pub(crate) fn wsjt_rust_caps_timeout(caps: *const RigCaps) -> c_int;
    pub(crate) fn wsjt_rust_caps_rate_min(caps: *const RigCaps) -> c_int;
    pub(crate) fn wsjt_rust_caps_rate_max(caps: *const RigCaps) -> c_int;
    pub(crate) fn wsjt_rust_caps_preamp(caps: *const RigCaps, i: c_int) -> c_int;
    pub(crate) fn wsjt_rust_caps_attenuator(caps: *const RigCaps, i: c_int) -> c_int;
    pub(crate) fn wsjt_rust_caps_range(
        caps: *const RigCaps,
        list: c_int,
        i: c_int,
        low: *mut f64,
        high: *mut f64,
        modes: *mut u64,
    ) -> c_int;
    pub(crate) fn wsjt_rust_caps_filter_modes(caps: *const RigCaps) -> u64;
}
