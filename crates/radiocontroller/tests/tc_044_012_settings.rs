//! TC-044-012: a value is changed only where it differs, and confirmed by its readback
//! ('CL-044-09').

mod common;

use common::radio::X;
use common::{Setup, World};
use wsjt_rust_radiocontroller::{HamlibExchange, SetTxPower};

const POWER: [X; 2] = [X::ReadOutputPower, X::SetOutputPower];

fn set_power(w: &mut World, power_pct: i64) {
    let band = "20m".into();
    w.rc.set_tx_power(SetTxPower { band, power_pct });
    w.pump();
}

#[track_caller]
fn until_power(w: &mut World, pct: i64) {
    w.until("the power read back", 3000, |w| {
        w.twin().actual_power_pct == Some(pct)
    });
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-P
#[test]
fn the_output_power_is_read_set_and_read_back() {
    let mut w = World::linked(Setup::cat());
    for pct in [50, 1, 100] {
        let mark = w.mark();
        set_power(&mut w, pct);
        until_power(&mut w, pct);
        w.run_ms(50);
        let course = w.kinds_of(mark, &POWER);
        let read = X::ReadOutputPower;
        assert_eq!(course, [read, X::SetOutputPower, read], "{pct}");
        let set = HamlibExchange::SetOutputPower(pct as f64 / 100.0);
        assert!(w.exchanges(mark).contains(&set), "{pct}");
        assert_eq!(w.halt_causes(mark), []);
    }
}
