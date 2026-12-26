//! DetailTests of the way of the shack log's answers to the acts they answer.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_settings::StationLetter::{A, B};
use wsjt_rust_shacklog::{
    ADIFFile, ControlsSeam, ExportLog, ImportRefusalReason, ImportRefused, LogAgain,
    LogAgainAnswer, LogImport, ShackUISeam,
};
use wsjt_rust_ui::{ActId, AnswerItem};

use super::{Given, LogEnds};
use crate::program::tests::shared;
use crate::threads::{ShackEvent, StationEvent};

#[test]
fn an_answer_goes_to_the_first_act_of_its_kind() {
    let given = Rc::new(RefCell::new(Given {
        export_log: [ActId(2), ActId(3)].into(),
        log_import: [ActId(1)].into(),
        ..Given::default()
    }));
    let mut ends = LogEnds(shared().0, Rc::clone(&given));
    // An export is answered while an import that came before it still waits.
    for _ in 0..2 {
        ends.adif_file(ADIFFile {
            export_log: ExportLog,
            text: String::new(),
        });
    }
    ends.import_refused(ImportRefused {
        log_import: LogImport { file: Vec::new() },
        reason: ImportRefusalReason::ShackClosing,
        callsign_log_counts: Vec::new(),
    });
    let given = given.borrow();
    assert!(matches!(
        given.to_shack[..],
        [
            ShackEvent::LogAnswer(ActId(2), AnswerItem::AdifFile(_)),
            ShackEvent::LogAnswer(ActId(3), AnswerItem::AdifFile(_)),
            ShackEvent::LogAnswer(ActId(1), AnswerItem::ImportRefused(_)),
        ]
    ));
}

#[test]
fn the_answer_of_a_log_again_goes_to_the_station_that_asked() {
    let given = Rc::new(RefCell::new(Given {
        log_again: [(ActId(7), B), (ActId(8), A)].into(),
        ..Given::default()
    }));
    let mut ends = LogEnds(shared().0, Rc::clone(&given));
    for station_letter in ["B", "A"] {
        ends.log_again_answer(LogAgainAnswer {
            log_again: LogAgain {
                station_letter: station_letter.to_owned(),
            },
            given: true,
        });
    }
    assert!(matches!(
        given.borrow().to_stations[..],
        [
            (B, StationEvent::LogAnswer(ActId(7), _)),
            (A, StationEvent::LogAnswer(ActId(8), _)),
        ]
    ));
}
