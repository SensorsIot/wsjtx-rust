//! The binding to the Hamlib library: the filler of HamlibSeam, which is CatLink of a radio through
//! CAT.
//!
//! It calls Hamlib and names how each call ended, and decides nothing else. What each exchange calls
//! and what the filler owes beside it stand at HamlibSeam.

#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

#[allow(
    unsafe_code,
    reason = "it declares the functions of Hamlib, a C library"
)]
mod ffi;
#[allow(unsafe_code, reason = "it calls the functions of Hamlib, a C library")]
mod rig;
#[cfg(test)]
#[allow(unsafe_code, reason = "it calls a function of Hamlib, a C library")]
mod tests;

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_radiocontroller::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, RegisteredRig,
};

use ffi::errors;
use rig::OpenRig;

type ExchangeEnd = Result<HamlibAnswer, ExchangeFailure>;

/// The Hamlib the product links. Dropping it does not wait for a call of Hamlib that has not
/// returned.
///
/// A program uses one at a time, and the next one only when the calls of the one before have returned.
/// Hamlib 4.7.2 has one lock for all rigs of a program. A reading takes it for a moment, and one that
/// finds it taken is answered from Hamlib's cache, whatever the cache time: beside the call of another
/// rig it can give the value last set instead of the radio's.
pub struct LinkedHamlib {
    exchanges: Sender<(HamlibExchange, ExchangeTimes)>,
    call: Arc<Mutex<Call>>,
    /// The latest end of the exchange whose end has not been given yet.
    latest_end: Option<Instant>,
}

/// The call of Hamlib for the exchange begun last.
#[derive(Default)]
struct Call {
    running: bool,
    /// What it returned, and when.
    returned: Option<(ExchangeEnd, Instant)>,
}

fn locked(call: &Mutex<Call>) -> MutexGuard<'_, Call> {
    call.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LinkedHamlib {
    /// Registers Hamlib's rigs. It opens nothing.
    #[allow(
        clippy::new_without_default,
        reason = "loading a library is no default value"
    )]
    pub fn new() -> Self {
        rig::registered_rigs();
        let (exchanges, received) = channel();
        let call = Arc::new(Mutex::new(Call::default()));
        let for_thread = Arc::clone(&call);
        // Without the thread `begin` finds its queue closed, and every exchange fails there.
        let _ = thread::Builder::new()
            .name("hamlib".to_owned())
            .spawn(move || call_hamlib(&received, &for_thread));
        LinkedHamlib {
            exchanges,
            call,
            latest_end: None,
        }
    }
}

/// Makes the calls, one after the other, until the LinkedHamlib is gone. A rig still open then is
/// closed.
fn call_hamlib(exchanges: &Receiver<(HamlibExchange, ExchangeTimes)>, call: &Mutex<Call>) {
    let mut rig = None;
    while let Ok((exchange, times)) = exchanges.recv() {
        let end = carry_out(&mut rig, &exchange, times.answer_max_ms);
        let mut call = locked(call);
        call.returned = Some((end, Instant::now()));
        call.running = false;
    }
}

fn carry_out(
    rig: &mut Option<OpenRig>,
    exchange: &HamlibExchange,
    answer_max_ms: i64,
) -> ExchangeEnd {
    match exchange {
        HamlibExchange::Open {
            model,
            serial_port,
            serial_rate,
        } => {
            // The one before goes first, so that its port is free.
            drop(rig.take());
            rig.insert(OpenRig::new(*model).ok_or(ExchangeFailure::Protocol)?)
                .open(exchange, serial_port, *serial_rate, answer_max_ms)
                .map(HamlibAnswer::Opened)
        }
        HamlibExchange::Close => match rig.take() {
            Some(mut rig) => rig
                .close(exchange, answer_max_ms)
                .map(|()| HamlibAnswer::Done),
            None => Ok(HamlibAnswer::Done),
        },
        _ => rig
            .as_ref()
            .ok_or(ExchangeFailure::PortFailed)?
            .exchange(exchange, answer_max_ms),
    }
}

impl HamlibSeam for LinkedHamlib {
    fn rigs(&self) -> Vec<RegisteredRig> {
        rig::registered_rigs().to_vec()
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        let now = Instant::now();
        let max = Duration::from_millis(u64::try_from(times.exchange_max_ms).unwrap_or(0));
        self.latest_end = Some(now.checked_add(max).unwrap_or(now));
        let mut call = locked(&self.call);
        call.running = true;
        call.returned = None;
        if self.exchanges.send((exchange, times)).is_err() {
            call.running = false;
            call.returned = Some((Err(ExchangeFailure::Protocol), now));
        }
    }

    fn ended(&mut self) -> Option<ExchangeEnd> {
        let latest_end = self.latest_end?;
        let returned = locked(&self.call).returned.take();
        let end = match returned {
            Some((end, at)) if at <= latest_end => end,
            Some(_) => Err(ExchangeFailure::Timeout),
            None if Instant::now() >= latest_end => Err(ExchangeFailure::Timeout),
            None => return None,
        };
        self.latest_end = None;
        Some(end)
    }

    fn ready(&self) -> bool {
        self.latest_end.is_none() && !locked(&self.call).running
    }
}

/// How the exchange ended whose call of Hamlib returned `return_code`: RIG_OK or a negative RIG_E
/// code, as the function gives it. ExchangeFailure names the codes of each failure ('CL-008-06').
/// The same code can end two exchanges differently: RIG_ETRUNC is `Ok` for every exchange but a
/// reading and Open, Rejected for a reading and Protocol for Open.
pub fn exchange_end(exchange: &HamlibExchange, return_code: i32) -> Result<(), ExchangeFailure> {
    let reading = match exchange {
        HamlibExchange::ReadFrequency
        | HamlibExchange::ReadRadioMode
        | HamlibExchange::ReadSplit
        | HamlibExchange::ReadSecondVfo
        | HamlibExchange::ReadTransmitting
        | HamlibExchange::ReadVox
        | HamlibExchange::ReadOutputPower
        | HamlibExchange::ReadAttenuator
        | HamlibExchange::ReadPreamp
        | HamlibExchange::ReadMeter(_) => true,
        HamlibExchange::Open { .. }
        | HamlibExchange::Close
        | HamlibExchange::SetFrequency(_)
        | HamlibExchange::SetRadioMode { .. }
        | HamlibExchange::SetSplit(_)
        | HamlibExchange::SetSecondVfo(_)
        | HamlibExchange::SetSecondVfoRadioMode { .. }
        | HamlibExchange::Key { .. }
        | HamlibExchange::Release
        | HamlibExchange::SetVox(_)
        | HamlibExchange::SetOutputPower(_)
        | HamlibExchange::SetAttenuator(_) => false,
    };
    match return_code.checked_neg() {
        Some(0) => Ok(()),
        Some(errors::ETRUNC) => match exchange {
            HamlibExchange::Open { .. } => Err(ExchangeFailure::Protocol),
            _ if reading => Err(ExchangeFailure::Rejected),
            _ => Ok(()),
        },
        Some(
            errors::ERJCTED
            | errors::EINVAL
            | errors::ELIMIT
            | errors::EDOM
            | errors::EVFO
            | errors::ENTARGET,
        ) => Err(ExchangeFailure::Rejected),
        Some(errors::ETIMEOUT) => Err(ExchangeFailure::Timeout),
        Some(errors::EIO | errors::EACCESS | errors::ECONF) => Err(ExchangeFailure::PortFailed),
        Some(errors::ENAVAIL | errors::ENIMPL | errors::EDEPRECATED) => {
            Err(ExchangeFailure::Unavailable)
        }
        _ => Err(ExchangeFailure::Protocol),
    }
}
