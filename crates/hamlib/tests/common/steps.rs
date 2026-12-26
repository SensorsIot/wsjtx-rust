//! What a wait for the product that ran out proves, by the test's own look at the simulator after
//! the shack has ended: the simulator did not do the step the tester was asked for, so the TestRun
//! can judge nothing (`inconclusive:`), or it did, so the product fails. Each function gives the
//! message the test ends with.

/// No reading of the product had the dial the tester was asked to turn the simulator to.
/// `dial_hz`: the dial the test reads itself. `product_set_it`: the product began a SetFrequency
/// since the request.
pub fn dial_not_read(asked_hz: f64, dial_hz: f64, product_set_it: bool) -> String {
    if product_set_it {
        return format!(
            "the product set the dial after the tester was asked to turn it to {asked_hz} Hz; \
             it is at {dial_hz} Hz"
        );
    }
    if dial_hz == asked_hz {
        return format!("the dial is at {asked_hz} Hz, and no reading of the product had it");
    }
    format!(
        "inconclusive: the dial of the simulator was not turned to {asked_hz} Hz: it is at \
         {dial_hz} Hz"
    )
}

/// The product reported no missing link after the tester was asked to silence the simulator.
/// `answers`: the simulator answers the test's short question.
pub fn link_not_missing(answers: bool) -> &'static str {
    if answers {
        "inconclusive: the simulator was not silenced: it answers the test"
    } else {
        "the simulator is silent, and the product did not report the missing link"
    }
}

/// The link did not come after the tester was asked to let the simulator answer again.
pub fn link_not_back(answers: bool) -> &'static str {
    if answers {
        "the simulator answers again, and the product did not link"
    } else {
        "inconclusive: the simulator does not answer again"
    }
}
