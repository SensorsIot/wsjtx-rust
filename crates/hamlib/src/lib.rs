//! The binding to the Hamlib library: the filler of HamlibSeam, which is CatLink of a radio through
//! CAT.
//!
//! It calls Hamlib and names how each call ended, and decides nothing else. What each exchange calls
//! and what the filler owes beside it stand at HamlibSeam.

use wstx_radiocontroller::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, RegisteredRig,
};

/// The Hamlib the product links. Dropping it does not wait for a call of Hamlib that has not
/// returned.
pub struct LinkedHamlib {}

impl LinkedHamlib {
    /// Registers Hamlib's rigs. It opens nothing.
    #[allow(clippy::new_without_default)] // Its body is not built.
    pub fn new() -> Self {
        todo!()
    }
}

impl HamlibSeam for LinkedHamlib {
    fn rigs(&self) -> Vec<RegisteredRig> {
        todo!()
    }

    fn begin(&mut self, _exchange: HamlibExchange, _times: ExchangeTimes) {
        todo!()
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        todo!()
    }

    fn ready(&self) -> bool {
        todo!()
    }
}

/// How the exchange ended whose call of Hamlib returned `return_code`: RIG_OK or a negative RIG_E
/// code, as the function gives it. ExchangeFailure names the codes of each failure ('CL-008-06').
/// The same code can end two exchanges differently: RIG_ETRUNC is `Ok` for every exchange but a
/// reading and Open, Rejected for a reading and Protocol for Open.
pub fn exchange_end(exchange: &HamlibExchange, return_code: i32) -> Result<(), ExchangeFailure> {
    let _ = (exchange, return_code);
    todo!()
}
