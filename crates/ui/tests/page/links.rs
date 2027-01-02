//! The other ends of a real StationUI in the tests that join it to the page.

use crate::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wsjt_rust_ui::{
    ActAnswer, ActId, LinksSeam, SourcedItem, StationAct, StationLinksSeam, StationOwnersSeam,
    StationUI, StationUISeams,
};

/// Takes what a StationUI gives and drops it: only what it kept counts here.
pub struct Nobody;

impl StationOwnersSeam for Nobody {
    fn request(&mut self, _: ActId, _: StationAct) {}
}

impl LinksSeam<StationValue> for Nobody {
    fn shown_value(&mut self, _: &StationValue) {}
    fn act_answer(&mut self, _: ActId, _: ActAnswer) {}
}

impl StationLinksSeam for Nobody {
    fn shown_item(&mut self, _: &SourcedItem) {}
}

/// Keeps what a StationUI gives its links, in the order it came, for the page that is open.
#[derive(Clone, Default)]
pub struct ForThePage(Rc<RefCell<Vec<Given>>>);

enum Given {
    Value(StationValue),
    Item(SourcedItem),
}

impl ForThePage {
    /// A StationUI with these values, which the page has from its opening.
    pub fn own_station(&self, values: Vec<StationValue>) -> StationUI {
        let mut own_station = StationUI::new(StationUISeams {
            owners: Box::new(Nobody),
            links: Box::new(self.clone()),
        });
        for value in values {
            own_station.value(value);
        }
        self.0.take();
        own_station
    }

    pub fn hand_on(&self, page: &mut Page) {
        for given in self.0.take() {
            match given {
                Given::Value(value) => page.own_station(A, vec![value]),
                Given::Item(item) => page.item(A, item),
            }
        }
        page.settle();
    }
}

impl LinksSeam<StationValue> for ForThePage {
    fn shown_value(&mut self, value: &StationValue) {
        self.0.borrow_mut().push(Given::Value(value.clone()));
    }
    fn act_answer(&mut self, _: ActId, _: ActAnswer) {}
}

impl StationLinksSeam for ForThePage {
    fn shown_item(&mut self, item: &SourcedItem) {
        self.0.borrow_mut().push(Given::Item(item.clone()));
    }
}

/// A page opened now, with what the StationUI shows.
pub fn opened_now(shack: Vec<ShackValue>, own_station: &StationUI) -> Page {
    let (values, items) = own_station.shown();
    let values = values.into_iter().cloned().collect();
    let items = items.into_iter().cloned().collect();
    Page::open(Opening::new(shack, values).items(items))
}
