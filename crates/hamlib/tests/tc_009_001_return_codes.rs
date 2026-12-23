//! TC-009-001 at the binding to Hamlib: which end of an exchange each return code of Hamlib is
//! ('CL-008-06', and ExchangeFailure, which names the codes of each).

use wsjt_rust_hamlib::exchange_end;
use wsjt_rust_radiocontroller::radio_mode_limits::RADIO_PASSBAND_HZ;
use wsjt_rust_radiocontroller::ExchangeFailure::{
    self, PortFailed, Protocol, Rejected, Timeout, Unavailable,
};
use wsjt_rust_radiocontroller::{HamlibExchange, Meter, RadioMode, RigModel};

/// The numbers of `enum rig_errcode_e` of Hamlib's public header rig.h. A function gives them
/// negative.
const RIG_OK: i32 = 0;
const RIG_EINVAL: i32 = 1;
const RIG_ECONF: i32 = 2;
const RIG_ENOMEM: i32 = 3;
const RIG_ENIMPL: i32 = 4;
const RIG_ETIMEOUT: i32 = 5;
const RIG_EIO: i32 = 6;
const RIG_EINTERNAL: i32 = 7;
const RIG_EPROTO: i32 = 8;
const RIG_ERJCTED: i32 = 9;
const RIG_ETRUNC: i32 = 10;
const RIG_ENAVAIL: i32 = 11;
const RIG_ENTARGET: i32 = 12;
const RIG_BUSERROR: i32 = 13;
const RIG_BUSBUSY: i32 = 14;
const RIG_EARG: i32 = 15;
const RIG_EVFO: i32 = 16;
const RIG_EDOM: i32 = 17;
const RIG_EDEPRECATED: i32 = 18;
const RIG_ESECURITY: i32 = 19;
const RIG_EPOWER: i32 = 20;
const RIG_ELIMIT: i32 = 21;
const RIG_EACCESS: i32 = 22;

fn open() -> HamlibExchange {
    HamlibExchange::Open {
        model: RigModel(1),
        serial_port: "COM4".into(),
        serial_rate: 115_200,
    }
}

fn readings() -> Vec<HamlibExchange> {
    vec![
        HamlibExchange::ReadFrequency,
        HamlibExchange::ReadRadioMode,
        HamlibExchange::ReadSplit,
        HamlibExchange::ReadSecondVfo,
        HamlibExchange::ReadTransmitting,
        HamlibExchange::ReadVox,
        HamlibExchange::ReadOutputPower,
        HamlibExchange::ReadMeter(Meter::Alc),
        HamlibExchange::ReadMeter(Meter::Po),
        HamlibExchange::ReadMeter(Meter::Swr),
    ]
}

/// Every exchange but a reading and Open.
fn commands() -> Vec<HamlibExchange> {
    let mode = RadioMode {
        sideband: None,
        data: true,
    };
    vec![
        HamlibExchange::Close,
        HamlibExchange::SetFrequency(14_074_000.0),
        HamlibExchange::SetRadioMode {
            mode,
            passband_hz: Some(RADIO_PASSBAND_HZ),
        },
        HamlibExchange::SetRadioMode {
            mode,
            passband_hz: None,
        },
        HamlibExchange::SetSplit(true),
        HamlibExchange::SetSecondVfo(14_074_000.0),
        HamlibExchange::SetSecondVfoRadioMode {
            mode,
            passband_hz: Some(RADIO_PASSBAND_HZ),
        },
        HamlibExchange::SetSecondVfoRadioMode {
            mode,
            passband_hz: None,
        },
        HamlibExchange::Key { data_input: true },
        HamlibExchange::Key { data_input: false },
        HamlibExchange::Release,
        HamlibExchange::SetVox(false),
        HamlibExchange::SetOutputPower(0.5),
    ]
}

/// Each of these codes ends each of these exchanges so.
#[track_caller]
fn end(exchanges: &[HamlibExchange], codes: &[i32], end: Result<(), ExchangeFailure>) {
    for exchange in exchanges {
        for code in codes {
            assert_eq!(exchange_end(exchange, -code), end, "{exchange:?} -{code}");
        }
    }
}

#[track_caller]
fn end_every_exchange(codes: &[i32], failure: ExchangeFailure) {
    let all = [vec![open()], readings(), commands()].concat();
    end(&all, codes, Err(failure));
}

// Proves: TC-009-001-P
#[test]
fn an_exchange_hamlib_carried_out_has_succeeded() {
    let all = [vec![open()], readings(), commands()].concat();
    end(&all, &[RIG_OK], Ok(()));
}

// Factor: ending=rejected
// Proves: TC-009-001-P
#[test]
fn the_codes_of_a_refusal_are_rejected() {
    let codes = [
        RIG_ERJCTED,
        RIG_EINVAL,
        RIG_ELIMIT,
        RIG_EDOM,
        RIG_EVFO,
        RIG_ENTARGET,
    ];
    end_every_exchange(&codes, Rejected);
}

// Factor: ending=protocol
// Proves: TC-009-001-P
#[test]
fn an_answer_not_understood_and_every_unnamed_code_is_protocol() {
    let named = [RIG_EPROTO, RIG_BUSERROR, RIG_EINTERNAL];
    end_every_exchange(&named, Protocol);
    let unnamed = [
        RIG_ENOMEM,
        RIG_BUSBUSY,
        RIG_EARG,
        RIG_ESECURITY,
        RIG_EPOWER,
        9999,
    ];
    end_every_exchange(&unnamed, Protocol);
}

// Factor: ending=timeout
// Proves: TC-009-001-P
#[test]
fn no_answer_of_the_radio_is_timeout() {
    end_every_exchange(&[RIG_ETIMEOUT], Timeout);
}

// Factor: ending=portFailed
// Proves: TC-009-001-P
#[test]
fn the_codes_of_the_serial_port_are_port_failed() {
    end_every_exchange(&[RIG_EIO, RIG_EACCESS, RIG_ECONF], PortFailed);
}

// Factor: ending=unavailable
// Proves: TC-009-001-P
#[test]
fn what_hamlib_cannot_do_with_the_model_is_unavailable() {
    end_every_exchange(&[RIG_ENAVAIL, RIG_ENIMPL, RIG_EDEPRECATED], Unavailable);
}

// Proves: TC-009-001-E
#[test]
fn a_value_hamlib_shortened_counts_as_carried_out_but_not_as_read() {
    end(&commands(), &[RIG_ETRUNC], Ok(()));
    end(&readings(), &[RIG_ETRUNC], Err(Rejected));
    end(&[open()], &[RIG_ETRUNC], Err(Protocol));
}
