use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_settings::{BandLevel, CatPlace, SettingChange, SplitOperation, StationLetter};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::{
    HaltAudio, ReleaseTransmitter, Tone, TransmitterNeed, TransmitterRefusal, TransmitterUse,
    Waveform,
};

use crate::audio::{AudioInputEvent, AudioOutputState, NativeBuffer, NativeFormat, SampleEncoding};
use crate::flex_session::{FlexCommand, FlexReport, SessionEnd};
use crate::hamlib::{ExchangeFailure, HamlibAnswer, HamlibExchange};
use crate::port::{HaltCause, HaltTransmitter, SliceLostAnswer};
use crate::seams::RadioLinkLine;
use crate::values::{
    AudioCondition, LevelResult, NamedAudioEndpoints, RadioAbility, RadioNotReady, Sideband,
};

use world::{cat_radio, flex_radio, Got, Rule, Shack, FORMAT, MODEL, STATION};

mod world;

const A: StationLetter = StationLetter::A;
const B: StationLetter = StationLetter::B;
const KEY: HamlibExchange = HamlibExchange::Key { data_input: true };
const RELEASE: ReleaseTransmitter = ReleaseTransmitter { at_halt: false };
const AT_HALT: ReleaseTransmitter = ReleaseTransmitter { at_halt: true };
const NOT_READY: Got = Got::Refused(TransmitterRefusal::RadioNotReady);

fn refuses(refused: HamlibExchange, failure: ExchangeFailure) -> Rule {
    Box::new(move |exchange| (*exchange == refused).then_some(Err(failure)))
}

fn not_ready(shack: &Shack) -> Vec<RadioNotReady> {
    shack.part.transmitter_twin().radio_not_ready
}

fn is_linked(shack: &Shack) -> bool {
    !not_ready(shack).contains(&RadioNotReady::LinkMissing)
}

// The search, the attempts and the waits.

#[test]
fn the_search_goes_by_port_and_rate_and_the_link_uses_where_the_radio_answered() {
    let mut shack = Shack::new(Some(cat_radio()), |_| ());
    assert!(shack.part.link_closed());
    shack.run_ms(100);
    assert!(shack.world.borrow().opens.is_empty());
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", |s| s.part.attached_letters() == [A]);
    let opens = shack.world.borrow().opens.clone();
    let shown: Vec<(&str, i64)> = opens.iter().map(|(p, r)| (p.as_str(), *r)).collect();
    assert_eq!(
        shown,
        [
            ("COM9", 19_200),
            ("COM11", 19_200),
            ("COM11", 9600),
            ("COM11", 4800),
            ("COM12", 19_200),
            ("COM12", 9600),
            ("COM12", 9600),
        ]
    );
    let place = shack.part.radio_place().expect("the place");
    assert_eq!(place.container.as_deref(), Some("container of COM12"));
    assert_eq!(place.model.as_deref(), Some(MODEL));
    assert!(!shack.part.link_closed());
    let world = shack.world.borrow();
    assert!((world.dial_hz - 14_074_000.0).abs() < 0.5);
    assert_eq!(world.radio_mode, crate::core::DESIRED_RADIO_MODE);
    assert!(!world.split && !world.vox);
    assert!(world.causes.is_empty());
}

// The kept place ('CL-044-15').

fn kept(container_of: &str, serial_port: &str, serial_rate: i64) -> CatPlace {
    CatPlace {
        container: Some(format!("container of {container_of}")),
        usb_parent: None,
        serial_port: serial_port.to_owned(),
        serial_rate,
    }
}

fn opens(shack: &Shack) -> Vec<(String, i64)> {
    shack.world.borrow().opens.clone()
}

fn open(port: &str, rate: i64) -> (String, i64) {
    (port.to_owned(), rate)
}

/// The catPlace each SaveShack asked the settings to keep.
fn places_kept(shack: &Shack) -> Vec<Option<CatPlace>> {
    let world = shack.world.borrow();
    let changes = world.saved.iter().flat_map(|s| s.changes.iter());
    changes
        .filter_map(|c| match c {
            SettingChange::CatPlace(place) => Some(place.clone()),
            _ => None,
        })
        .collect()
}

/// The shack with catPlace in its settings, in service until the link is there; gives how long
/// that took.
fn linked_from(place: Option<CatPlace>) -> (Shack, i64) {
    let mut shack = Shack::with_settings(Some(cat_radio()), |_| (), |s| s.cat_place = place);
    shack.part.shack_in_service_changed(true);
    let took = shack.run_until("the link", |s| s.part.attached_letters() == [A]);
    (shack, took)
}

#[test]
fn a_search_at_the_kept_place_opens_only_there_and_takes_no_unanswered_open() {
    let (shack, took) = linked_from(Some(kept("COM12", "COM12", 9600)));
    // The search and the attempt that follows it, each at the kept port and rate only.
    assert_eq!(opens(&shack), [open("COM12", 9600), open("COM12", 9600)]);
    assert!(places_kept(&shack).is_empty());
    // No Open waited for an answer: less than one answer time of the model (600 ms) in all.
    assert!(took < 600, "{took} ms");
    let (_, without) = linked_from(None);
    assert!(without >= 3 * 600, "{without} ms without a kept place");
}

#[test]
fn a_search_without_a_kept_place_keeps_where_it_found_the_radio_once() {
    let (shack, _) = linked_from(None);
    assert_eq!(places_kept(&shack), [Some(kept("COM12", "COM12", 9600))]);
}

#[test]
fn a_renumbered_kept_port_is_found_by_its_container_and_kept_with_its_new_name() {
    // COM11 now has the kept name's number elsewhere: the container decides.
    let (shack, _) = linked_from(Some(kept("COM12", "COM11", 9600)));
    assert_eq!(opens(&shack)[0], open("COM12", 9600));
    assert_eq!(places_kept(&shack), [Some(kept("COM12", "COM12", 9600))]);
}

#[test]
fn a_kept_place_without_container_or_usb_parent_is_found_by_its_name() {
    let mut place = kept("COM12", "COM12", 9600);
    place.container = None;
    let (shack, _) = linked_from(Some(place));
    assert_eq!(opens(&shack)[0], open("COM12", 9600));
    // The place found has the container the port has now.
    assert_eq!(places_kept(&shack), [Some(kept("COM12", "COM12", 9600))]);
}

#[test]
fn where_the_radio_does_not_answer_at_the_kept_place_the_search_goes_on_without_it() {
    let (shack, _) = linked_from(Some(kept("COM11", "COM11", 9600)));
    assert_eq!(
        opens(&shack),
        [
            open("COM11", 9600),
            open("COM9", 19_200),
            open("COM11", 19_200),
            open("COM11", 4800),
            open("COM12", 19_200),
            open("COM12", 9600),
            open("COM12", 9600),
        ]
    );
    assert_eq!(places_kept(&shack), [Some(kept("COM12", "COM12", 9600))]);
}

#[test]
fn an_attempt_after_a_lost_link_asks_at_the_kept_place_and_makes_no_search() {
    let place = kept("COM12", "COM12", 9600);
    let mut shack = Shack::linked_with(cat_radio(), |_| (), |s| s.cat_place = Some(place));
    shack.world.borrow_mut().port = "COM8";
    shack.run_until("the link missing", |s| !is_linked(s));
    shack.forget();
    shack.world.borrow_mut().port = "COM12";
    shack.run_until("the link back", is_linked);
    assert_eq!(opens(&shack), [open("COM12", 9600)]);
    assert!(places_kept(&shack).is_empty());
}

#[test]
fn a_kept_place_asked_is_not_asked_again_before_the_settings_take_it() {
    let (mut shack, _) = linked_from(None);
    assert_eq!(places_kept(&shack).len(), 1);
    let opened = opens(&shack).len();
    // The settings take it: a change that names it asks nothing more.
    let mut settings = shack.settings.clone();
    settings.cat_place = Some(kept("COM12", "COM12", 9600));
    shack
        .part
        .settings_changed(settings, NamedAudioEndpoints::default());
    shack.run_ms(100);
    assert_eq!(places_kept(&shack).len(), 1);
    assert_eq!(
        opens(&shack).len(),
        opened,
        "catPlace connects nothing anew"
    );
}

#[test]
fn a_slice_is_live_only_after_its_dial_is_set() {
    let mut shack = Shack::new(Some(cat_radio()), |_| ());
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", |s| s.part.attached_letters() == [A]);
    let world = shack.world.borrow();
    let live = world.receive.iter().find(|v| v.slice_live).expect("live");
    assert_eq!(live.actual_dial_frequency_hz, Some(14_074_000.0));
}

#[test]
fn a_link_that_goes_missing_is_tried_again_after_1_2_4_8_and_8_seconds() {
    // The settings keep where the radio was found; each attempt asks there.
    let place = kept("COM12", "COM12", 9600);
    let mut shack = Shack::linked_with(cat_radio(), |_| (), |s| s.cat_place = Some(place));
    shack.world.borrow_mut().port = "COM8";
    shack.run_until("the link missing", |s| !is_linked(s));
    assert_eq!(shack.part.attached_letters(), [A]);
    assert!(shack.world.borrow().causes.is_empty());
    for wait in [1000, 2000, 4000, 8000, 8000] {
        assert_eq!(shack.part.retry_after_ms(), Some(wait));
        let took = shack.run_until("the attempt", |s| s.part.retry_after_ms().is_none());
        assert!((wait - 20..=wait + 20).contains(&took), "{wait}: {took}");
        shack.run_until("its failure", |s| s.part.retry_after_ms().is_some());
    }
    shack.world.borrow_mut().port = "COM11";
    shack.run_until("the link back", is_linked);
    assert_eq!(shack.part.retry_after_ms(), None);
    let place = shack.part.radio_place().expect("the place");
    assert_eq!(place.container.as_deref(), Some("container of COM11"));
}

#[test]
fn without_a_radio_named_or_found_no_attempt_is_made() {
    let mut shack = Shack::new(None, |_| ());
    shack.part.shack_in_service_changed(true);
    shack.run_ms(2000);
    assert!(shack.part.no_radio());
    assert!(shack.part.link_closed());
    assert_eq!(shack.part.retry_after_ms(), None);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(20);
    assert_eq!(shack.got(), [NOT_READY]);
    let mut settings = shack.settings.clone();
    settings.radio = Some(cat_radio());
    shack
        .part
        .settings_changed(settings, NamedAudioEndpoints::default());
    assert!(!shack.part.no_radio());
    shack.run_until("the link", is_linked);
}

#[test]
fn a_change_of_the_radio_settings_closes_the_link_and_searches_anew() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    let mut settings = shack.settings.clone();
    let named = NamedAudioEndpoints::default();
    shack.part.settings_changed(settings.clone(), named);
    shack.run_ms(100);
    assert!(shack.commands().is_empty());
    settings.gui_client = Some("another".to_owned());
    shack.part.settings_changed(settings, named);
    shack.run_until("the close", |s| s.part.link_closed());
    assert!(shack.part.attached_letters().is_empty());
    shack.run_until("the link", is_linked);
    assert_eq!(shack.commands()[0], HamlibExchange::Close);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_close_that_does_not_end_takes_the_slice_until_the_next_link() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().hangs = true;
    shack.run_until("the link missing", |s| !is_linked(s));
    assert_eq!(shack.part.attached_letters(), [A]);
    let took = shack.run_until("the slice gone", |s| s.part.attached_letters().is_empty());
    assert!((4900..=5100).contains(&took), "{took}");
    assert!(!shack.part.link_closed());
    shack.run_ms(12_000);
    assert!(shack.world.borrow().causes.is_empty());
    assert!(!shack.part.link_closed());
    shack.world.borrow_mut().hangs = false;
    shack.run_until("the slice live", |s| s.part.attached_letters() == [A]);
    assert_eq!(shack.commands()[0], HamlibExchange::Close);
}

#[test]
fn a_close_owed_goes_out_when_the_call_returns_in_the_wait_between_attempts() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().hangs = true;
    shack.run_until("the link missing", |s| !is_linked(s));
    shack.run_until("the second wait", |s| s.part.retry_after_ms() == Some(2000));
    assert!(shack.commands().is_empty());
    shack.world.borrow_mut().hangs = false;
    let took = shack.run_until("the close", |s| s.part.link_closed());
    assert!(took <= 20, "{took}");
    assert_eq!(shack.commands(), [HamlibExchange::Close]);
    let times = shack.world.borrow().times.expect("the Close's times");
    let closing = crate::limits::keying_limits::CLOSING_RELEASE_MAX_MS;
    assert_eq!(
        (times.answer_max_ms, times.exchange_max_ms),
        (closing, closing)
    );
    assert_eq!(shack.part.retry_after_ms(), Some(2000));
    assert!(shack.world.borrow().opens.is_empty());
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn the_shacks_end_waits_for_a_call_that_hangs() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    shack.forget();
    shack.world.borrow_mut().hangs = true;
    shack.part.halt_transmitter(HaltTransmitter);
    shack.run_ms(700);
    shack.part.shack_ends();
    shack.run_ms(20_000);
    assert!(!shack.part.link_closed());
    shack.world.borrow_mut().hangs = false;
    shack.run_until("the close", |s| s.part.link_closed());
    let commands = shack.commands();
    assert_eq!(commands.last(), Some(&HamlibExchange::Close));
    assert!(commands.contains(&HamlibExchange::Release));
    assert!(!shack.world.borrow().transmitting);
}

// The key and the release.

#[test]
fn a_request_keys_and_its_release_releases() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    assert_eq!(shack.got(), [Got::Approved(0)]);
    assert_eq!(shack.commands(), [KEY]);
    assert!(shack.part.slice_twin(A).expect("a twin").transmitter_keyed);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_ms(300);
    assert_eq!(shack.got(), [Got::Approved(0), Got::Released]);
    assert_eq!(shack.commands(), [KEY, HamlibExchange::Release]);
    assert!(!shack.part.slice_twin(A).expect("a twin").transmitter_keyed);
}

#[test]
fn a_release_before_the_key_went_out_sends_nothing() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForMessage);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_ms(300);
    assert!(shack.commands().is_empty());
}

#[test]
fn a_halt_holds_the_station_back_until_its_own_halt() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    shack.part.halt_transmitter(HaltTransmitter);
    shack.run_ms(300);
    assert!(!shack.world.borrow().transmitting);
    shack.part.release_transmitter(A, RELEASE);
    shack.request(A, TransmitterUse::ForMessage);
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForMessage);
    assert_eq!(
        shack.got(),
        [Got::Approved(0), NOT_READY, NOT_READY, Got::Approved(0)]
    );
}

#[test]
fn a_radio_found_transmitting_is_released() {
    let mut shack = Shack::new(Some(cat_radio()), |w| w.transmitting = true);
    shack.part.shack_in_service_changed(true);
    shack.run_until("the slice live", |s| s.part.attached_letters() == [A]);
    let commands = shack.commands();
    assert!(!commands.contains(&KEY));
    let releases = commands.iter().filter(|c| **c == HamlibExchange::Release);
    assert_eq!(releases.count(), 1);
    shack.forget();
    shack.world.borrow_mut().transmitting = true;
    shack.run_ms(1000);
    assert_eq!(shack.commands(), [HamlibExchange::Release]);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_radio_that_cannot_be_asked_gets_one_release_at_each_link() {
    let asks = HamlibExchange::ReadTransmitting;
    let rule = refuses(asks, ExchangeFailure::Unavailable);
    let mut shack = Shack::new(Some(cat_radio()), |w| w.rule = Some(rule));
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", is_linked);
    shack.run_ms(2000);
    let releases = |s: &Shack| {
        let commands = s.commands();
        let releases = commands.iter().filter(|c| **c == HamlibExchange::Release);
        releases.count()
    };
    assert_eq!(releases(&shack), 1);
    assert_eq!(shack.part.transmitter_twin().transmitting, None);
    shack.key();
    shack.part.release_transmitter(A, RELEASE);
    shack.run_ms(300);
    assert_eq!(releases(&shack), 2);
    assert!(!shack.part.slice_twin(A).expect("a twin").transmitter_keyed);
}

#[test]
fn a_radio_that_cannot_be_keyed_gets_no_key_and_no_release() {
    let mut shack = Shack::linked(cat_radio(), |w| w.abilities.clear());
    assert_eq!(not_ready(&shack), [RadioNotReady::CannotKey]);
    shack.world.borrow_mut().transmitting = true;
    shack.run_ms(1000);
    shack.part.halt_transmitter(HaltTransmitter);
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(1000);
    assert_eq!(shack.commands(), []);
    assert_eq!(shack.got(), [NOT_READY]);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_key_the_radio_refuses_is_a_fault_that_a_tune_check_clears() {
    let rule = refuses(KEY, ExchangeFailure::Rejected);
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().rule = Some(rule);
    shack.request(A, TransmitterUse::ForMessage);
    shack.run_ms(500);
    assert_eq!(shack.got(), [Got::Approved(0), NOT_READY]);
    assert_eq!(not_ready(&shack), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!(shack.commands(), [KEY, HamlibExchange::Release]);
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioError]);
    shack.world.borrow_mut().rule = None;
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(500);
    assert_eq!(shack.got().last(), Some(&Got::Approved(0)));
    assert!(not_ready(&shack).is_empty());
}

#[test]
fn a_key_not_shown_by_the_radio_fails_after_its_bound() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    let mut taken = false;
    shack.world.borrow_mut().rule = Some(Box::new(move |exchange| {
        taken |= *exchange == KEY;
        match exchange {
            HamlibExchange::ReadTransmitting if taken => Some(Ok(HamlibAnswer::Switch(false))),
            _ => None,
        }
    }));
    shack.request(A, TransmitterUse::ForMessage);
    let took = shack.run_until("the fault", |s| !s.world.borrow().causes.is_empty());
    assert!((1000..=1050).contains(&took), "{took}");
    shack.run_ms(300);
    assert!(is_linked(&shack));
}

#[test]
fn a_key_without_an_answer_is_released_once_and_the_link_closed() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().rule = Some(refuses(KEY, ExchangeFailure::Timeout));
    shack.request(A, TransmitterUse::ForMessage);
    shack.run_until("the close", |s| s.part.link_closed());
    let expected = [KEY, HamlibExchange::Release, HamlibExchange::Close];
    assert_eq!(shack.commands(), expected);
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioError]);
}

#[test]
fn a_release_while_the_key_is_unanswered_begins_no_fault() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().rule = Some(refuses(KEY, ExchangeFailure::Timeout));
    shack.request(A, TransmitterUse::ForMessage);
    shack.run_ms(100);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_until("the close", |s| s.part.link_closed());
    let expected = [KEY, HamlibExchange::Release, HamlibExchange::Close];
    assert_eq!(shack.commands(), expected);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_port_that_fails_while_keyed_begins_the_fault_without_a_release() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    shack.forget();
    shack.world.borrow_mut().rule = Some(Box::new(|exchange| {
        (*exchange != HamlibExchange::Close).then_some(Err(ExchangeFailure::PortFailed))
    }));
    shack.part.release_transmitter(A, RELEASE);
    shack.run_until("the close", |s| s.part.link_closed());
    let expected = [HamlibExchange::Release, HamlibExchange::Close];
    assert_eq!(shack.commands(), expected);
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioError]);
}

#[test]
fn the_shacks_end_releases_a_keyed_radio_and_closes_the_link() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    shack.forget();
    shack.part.halt_transmitter(HaltTransmitter);
    shack.part.shack_ends();
    assert!(!shack.part.link_closed());
    shack.run_until("the close", |s| s.part.link_closed());
    let expected = [HamlibExchange::Release, HamlibExchange::Close];
    assert_eq!(shack.commands(), expected);
    shack.run_ms(20_000);
    assert_eq!(shack.commands().len(), 2);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_release_refused_at_the_change_is_the_fault_that_stays() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    let rule = refuses(HamlibExchange::Release, ExchangeFailure::Rejected);
    shack.world.borrow_mut().rule = Some(rule);
    let mut settings = shack.settings.clone();
    settings.gui_client = Some("another".to_owned());
    shack
        .part
        .settings_changed(settings, NamedAudioEndpoints::default());
    shack.run_until("the close", |s| s.part.link_closed());
    shack.world.borrow_mut().rule = None;
    // The change closed the input AudioEndpoint: its next opening is answered too.
    let opened = AudioInputEvent::Opened(FORMAT);
    shack.world.borrow_mut().input.push_back(opened);
    shack.run_until("the link", is_linked);
    assert!(!shack.world.borrow().transmitting);
    assert_eq!(not_ready(&shack), [RadioNotReady::KeyNotConfirmed]);
}

// The shift of a split operation.

#[test]
fn a_fake_it_shift_is_set_before_the_key_and_back_after_the_release() {
    let set = |s: &mut crate::RadioControllerSettings| s.split = SplitOperation::FakeIt;
    let mut shack = Shack::linked_with(cat_radio(), |_| (), set);
    shack.key();
    assert_eq!(shack.got(), [Got::Approved(500)]);
    let twin = shack.part.slice_twin(A).expect("a twin");
    assert_eq!(twin.actual_dial_frequency_hz, Some(14_074_000.0));
    shack.part.release_transmitter(A, RELEASE);
    shack.run_ms(500);
    let expected = [
        HamlibExchange::SetFrequency(14_074_500.0),
        KEY,
        HamlibExchange::Release,
        HamlibExchange::SetFrequency(14_074_000.0),
    ];
    assert_eq!(shack.commands(), expected);
}

#[test]
fn a_fake_it_shift_is_set_back_in_closing_after_the_release() {
    let set = |s: &mut crate::RadioControllerSettings| s.split = SplitOperation::FakeIt;
    let mut shack = Shack::linked_with(cat_radio(), |_| (), set);
    shack.key();
    shack.forget();
    shack.part.shack_ends();
    shack.run_until("the close", |s| s.part.link_closed());
    let expected = [
        HamlibExchange::Release,
        HamlibExchange::SetFrequency(14_074_000.0),
        HamlibExchange::Close,
    ];
    assert_eq!(shack.commands(), expected);
}

#[test]
fn a_shift_the_radio_refuses_keys_nothing() {
    let set = |s: &mut crate::RadioControllerSettings| s.split = SplitOperation::FakeIt;
    let mut shack = Shack::linked_with(cat_radio(), |_| (), set);
    let shifted = HamlibExchange::SetFrequency(14_074_500.0);
    shack.world.borrow_mut().rule = Some(refuses(shifted.clone(), ExchangeFailure::Rejected));
    shack.request(A, TransmitterUse::ForMessage);
    shack.run_ms(500);
    assert_eq!(shack.commands(), [shifted, HamlibExchange::Release]);
    assert_eq!(not_ready(&shack), [RadioNotReady::KeyNotConfirmed]);
}

#[test]
fn a_rig_split_sets_the_second_vfo_with_its_mode() {
    let set = |s: &mut crate::RadioControllerSettings| s.split = SplitOperation::Rig;
    let mut shack = Shack::linked_with(cat_radio(), |_| (), set);
    for _ in 0..2 {
        shack.key();
        shack.part.release_transmitter(A, RELEASE);
        shack.run_ms(500);
    }
    let expected = [
        HamlibExchange::SetSecondVfo(14_074_500.0),
        HamlibExchange::SetSecondVfoRadioMode {
            mode: crate::core::DESIRED_RADIO_MODE,
            passband_hz: Some(crate::limits::radio_mode_limits::RADIO_PASSBAND_HZ),
        },
        KEY,
        HamlibExchange::Release,
        KEY,
        HamlibExchange::Release,
    ];
    assert_eq!(shack.commands(), expected);
    assert!(shack.world.borrow().split);
}

// The values kept.

#[test]
fn a_value_changed_at_the_radio_is_set_back() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().dial_hz = 14_080_000.0;
    shack.run_ms(700);
    let set = HamlibExchange::SetFrequency(14_074_000.0);
    assert_eq!(shack.commands(), [set]);
    let twin = shack.part.slice_twin(A).expect("a twin");
    assert_eq!(twin.desired_dial_frequency_hz, Some(14_074_000.0));
    assert_eq!(twin.band.as_deref(), Some("20m"));
    shack.forget();
    shack.world.borrow_mut().vox = true;
    shack.run_ms(15_700);
    assert_eq!(shack.commands(), [HamlibExchange::SetVox(false)]);
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn a_dial_the_radio_refuses_is_the_fault_of_its_slice() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    let set = HamlibExchange::SetFrequency(7_074_000.0);
    shack.world.borrow_mut().rule = Some(refuses(set.clone(), ExchangeFailure::Rejected));
    let choose_band = crate::ChooseBand {
        band: "40m".to_owned(),
        dial_frequency_hz: None,
    };
    shack.part.choose_band(A, choose_band);
    shack.run_ms(2000);
    assert_eq!(shack.commands(), [set, HamlibExchange::Release]);
    assert!(shack.part.slice_twin(A).expect("a twin").value_not_set_back);
    assert!(not_ready(&shack).is_empty());
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioDiffers]);
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForMessage);
    assert_eq!(shack.got(), [NOT_READY]);
    shack.world.borrow_mut().rule = None;
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(500);
    assert_eq!(shack.got().last(), Some(&Got::Approved(0)));
    assert!(!shack.part.slice_twin(A).expect("a twin").value_not_set_back);
}

#[test]
fn a_value_that_cannot_be_read_is_set_once_on_a_link() {
    let reads = refuses(HamlibExchange::ReadVox, ExchangeFailure::Unavailable);
    let mut shack = Shack::new(Some(cat_radio()), |w| w.rule = Some(reads));
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", is_linked);
    shack.run_ms(40_000);
    let commands = shack.commands();
    let set = HamlibExchange::SetVox(false);
    assert_eq!(commands.iter().filter(|c| **c == set).count(), 1);
    assert_eq!(shack.part.transmitter_twin().actual_vox, None);
}

// The readings that fail ('CL-008-06') and the radio link log ('CL-008-21').

/// The readings begun, and a rule that lets those fail that `fails` says, by their number and kind.
fn failing(
    failure: ExchangeFailure,
    fails: impl Fn(usize, &HamlibExchange) -> bool + 'static,
) -> (Rc<RefCell<Vec<HamlibExchange>>>, Rule) {
    let made = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&made);
    let rule = Box::new(move |exchange: &HamlibExchange| {
        let mut seen = seen.borrow_mut();
        seen.push(exchange.clone());
        fails(seen.len(), exchange).then_some(Err(failure))
    });
    (made, rule)
}

fn count(made: &RefCell<Vec<HamlibExchange>>, of: &HamlibExchange) -> usize {
    made.borrow().iter().filter(|e| *e == of).count()
}

#[test]
fn a_failed_reading_is_made_first_by_the_next_poll_and_the_third_in_a_row_ends_the_link() {
    for failure in [ExchangeFailure::Rejected, ExchangeFailure::Protocol] {
        let mode = HamlibExchange::ReadRadioMode;
        let mut shack = Shack::linked(cat_radio(), |_| ());
        let (made, rule) = failing(failure, |_, e| *e == HamlibExchange::ReadRadioMode);
        shack.world.borrow_mut().rule = Some(rule);
        shack.run_until("the first", |_| count(&made, &mode) == 1);
        let took = shack.run_until("the second", |_| count(&made, &mode) == 2);
        assert!((400..=520).contains(&took), "{took}");
        assert_eq!(made.borrow()[3], mode, "{made:?}");
        assert!(is_linked(&shack) && shack.part.attached_letters() == [A]);
        shack.run_until("the link missing", |s| !is_linked(s));
        assert_eq!(count(&made, &mode), 3);
        assert!(shack.world.borrow().causes.is_empty());
        let logged = shack.world.borrow().logged.clone();
        assert_eq!(logged.len(), 3);
        assert!(logged.iter().all(|l| l.asked == mode && l.ended == failure));
    }
}

#[test]
fn a_reading_answered_between_begins_the_row_anew() {
    let mode = HamlibExchange::ReadRadioMode;
    let mut shack = Shack::linked(cat_radio(), |_| ());
    let modes = std::cell::Cell::new(0);
    let (made, rule) = failing(ExchangeFailure::Protocol, move |_, e| {
        let is_mode = *e == HamlibExchange::ReadRadioMode;
        modes.set(modes.get() + usize::from(is_mode));
        is_mode && !modes.get().is_multiple_of(3)
    });
    shack.world.borrow_mut().rule = Some(rule);
    shack.run_until("ten readings", |_| count(&made, &mode) == 10);
    assert!(is_linked(&shack));
}

#[test]
fn the_first_poll_goes_on_after_a_failed_reading_and_then_the_slice_is_live() {
    let (made, rule) = failing(ExchangeFailure::Protocol, {
        let failed = std::cell::Cell::new(false);
        move |_, e| *e == HamlibExchange::ReadSplit && !failed.replace(true)
    });
    let mut shack = Shack::new(Some(cat_radio()), |w| w.rule = Some(rule));
    shack.part.shack_in_service_changed(true);
    let split = HamlibExchange::ReadSplit;
    // Whether the radio transmits, the dial frequency and the RadioMode are read before split.
    shack.run_until("the failure", |_| count(&made, &split) == 1);
    shack.run_ms(300);
    assert!(is_linked(&shack));
    assert!(shack.part.attached_letters().is_empty());
    assert!(shack.commands().iter().all(|c| !is_setting(c)));
    let before = made.borrow().len();
    shack.run_until("the slice live", |s| s.part.attached_letters() == [A]);
    let expected = [split, HamlibExchange::ReadVox];
    assert_eq!(made.borrow()[before..before + 2], expected, "{made:?}");
    assert_eq!(count(&made, &HamlibExchange::ReadTransmitting), 1);
    assert!(!shack.world.borrow().split);
}

fn is_setting(command: &HamlibExchange) -> bool {
    matches!(
        command,
        HamlibExchange::SetFrequency(_)
            | HamlibExchange::SetRadioMode { .. }
            | HamlibExchange::SetSplit(_)
            | HamlibExchange::SetVox(_)
            | HamlibExchange::SetOutputPower(_)
    )
}

#[test]
fn a_readback_without_an_answer_is_made_again_and_the_value_set_once() {
    for (unanswered, stays) in [(1, true), (2, true), (3, false)] {
        let mut shack = Shack::linked(cat_radio(), |_| ());
        let left = std::cell::Cell::new(unanswered);
        let set = HamlibExchange::SetFrequency(7_074_000.0);
        let was_set = std::cell::Cell::new(false);
        let (_, rule) = failing(ExchangeFailure::Protocol, move |_, e| {
            was_set.set(was_set.get() || matches!(e, HamlibExchange::SetFrequency(_)));
            let fails = was_set.get() && *e == HamlibExchange::ReadFrequency && left.get() > 0;
            left.set(left.get() - usize::from(fails));
            fails
        });
        shack.world.borrow_mut().rule = Some(rule);
        let choose_band = crate::ChooseBand {
            band: "40m".to_owned(),
            dial_frequency_hz: None,
        };
        shack.part.choose_band(A, choose_band);
        shack.run_ms(900);
        assert_eq!(is_linked(&shack), stays, "{unanswered}");
        let commands = shack.commands();
        assert_eq!(commands.iter().filter(|c| **c == set).count(), 1);
        assert!(shack.world.borrow().causes.is_empty());
    }
}

#[test]
fn a_release_owed_goes_out_after_a_first_reading_without_an_answer() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    let refused = |e: &HamlibExchange| {
        matches!(e, HamlibExchange::Release | HamlibExchange::Key { .. })
            || *e == HamlibExchange::ReadTransmitting
    };
    let (_, rule) = failing(ExchangeFailure::Protocol, move |_, e| refused(e));
    shack.world.borrow_mut().rule = Some(rule);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_until("the close", |s| s.part.link_closed());
    assert!(shack.world.borrow().transmitting);
    let (made, rule) = failing(ExchangeFailure::Protocol, {
        let failed = std::cell::Cell::new(false);
        move |_, e| *e == HamlibExchange::ReadTransmitting && !failed.replace(true)
    });
    shack.world.borrow_mut().rule = Some(rule);
    shack.run_until("the link", is_linked);
    let made = made.borrow();
    let first = made
        .iter()
        .position(|e| *e == HamlibExchange::ReadTransmitting);
    let first = first.expect("the first reading");
    assert_eq!(made[first + 1], HamlibExchange::Release, "{made:?}");
    assert!(!shack.world.borrow().transmitting);
}

#[test]
fn a_release_that_fails_in_the_first_poll_fails_the_tune_check_that_waits_for_it() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    let (_, rule) = failing(ExchangeFailure::Protocol, |_, e| {
        matches!(
            e,
            HamlibExchange::Release | HamlibExchange::ReadTransmitting
        )
    });
    shack.world.borrow_mut().rule = Some(rule);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_until("the close", |s| s.part.link_closed());
    let (_, rule) = failing(ExchangeFailure::Rejected, |_, e| {
        matches!(
            e,
            HamlibExchange::Release | HamlibExchange::ReadTransmitting
        )
    });
    shack.world.borrow_mut().rule = Some(rule);
    shack.part.release_transmitter(A, AT_HALT);
    shack.forget();
    shack.request(A, TransmitterUse::ForTune);
    shack.run_until("the refusal", |s| !s.got().is_empty());
    assert_eq!(shack.got(), [NOT_READY]);
    assert!(shack.commands().contains(&HamlibExchange::Release));
}

#[test]
fn a_call_that_never_returns_ends_the_link_after_its_time() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().hangs = true;
    shack.run_until("the failure", |s| !s.world.borrow().logged.is_empty());
    let took = shack.run_until("the link missing", |s| !is_linked(s));
    assert!((4990..=5010).contains(&took), "{took}");
    assert_eq!(shack.world.borrow().logged.len(), 1);
}

#[test]
fn a_cancelled_exchange_has_no_line_but_one_whose_port_fails_has() {
    for (failure, lines) in [
        (ExchangeFailure::Timeout, 0),
        (ExchangeFailure::PortFailed, 1),
    ] {
        let mut shack = Shack::linked(cat_radio(), |_| ());
        // The first reading gets no end before the shack ends.
        let ends = Rc::new(std::cell::Cell::new(false));
        let ended = Rc::clone(&ends);
        shack.world.borrow_mut().rule = Some(Box::new(move |e| {
            (*e != HamlibExchange::Close).then_some(Err(if ended.get() {
                failure
            } else {
                ExchangeFailure::Timeout
            }))
        }));
        shack.run_ms(550);
        assert!(shack.world.borrow().logged.is_empty());
        shack.part.shack_ends();
        ends.set(true);
        shack.run_until("the close", |s| s.part.link_closed());
        assert_eq!(shack.world.borrow().logged.len(), lines, "{failure:?}");
    }
}

#[test]
fn a_line_of_the_radio_link_log_names_the_time_what_was_asked_and_the_end() {
    let line = |ms, asked, ended| {
        let at = TimeOfDayMs(ms);
        RadioLinkLine { at, asked, ended }.text()
    };
    let open = HamlibExchange::Open {
        model: crate::RigModel(1),
        serial_port: "COM5".to_owned(),
        serial_rate: 9600,
    };
    let set = HamlibExchange::SetFrequency(14_074_000.0);
    assert_eq!(
        line(951_782_399_999, open, ExchangeFailure::Timeout),
        "2000-02-28 23:59:59.999Z opening COM5 at 9600 baud: timeout"
    );
    assert_eq!(
        line(951_782_400_000, set, ExchangeFailure::Rejected),
        "2000-02-29 00:00:00.000Z setting the dial frequency to 14074000 Hz: rejected"
    );
    assert_eq!(
        line(951_868_800_005, KEY, ExchangeFailure::PortFailed),
        "2000-03-01 00:00:00.005Z key: port failed"
    );
}

// The audio, the meters and the levels.

#[test]
fn a_waveform_is_started_read_once_and_ended() {
    let mut shack = Shack::linked(cat_radio(), |w| w.swr = 1.2);
    shack.key();
    let samples = vec![1.0; 48_000 * 4];
    let skip_samples = 48_000;
    shack.part.waveform(
        A,
        Waveform {
            samples,
            skip_samples,
        },
    );
    let took = shack.run_until("the end", |s| s.got().last() == Some(&Got::Ended));
    assert!((3000..=3050).contains(&took), "{took}");
    assert_eq!(shack.got(), [Got::Approved(0), Got::Started, Got::Ended]);
    let meters = shack.commands();
    let meters = meters
        .iter()
        .filter(|c| matches!(c, HamlibExchange::ReadMeter(_)));
    assert_eq!(meters.count(), 3);
    let twin = shack.part.transmitter_twin();
    assert_eq!(twin.meters.and_then(|m| m.swr_times_ten), Some(12));
}

/// Runs until the radio transmits; when it began.
fn until_transmitting(shack: &mut Shack) -> i64 {
    shack.run_until("the key", |s| s.world.borrow().transmitting);
    shack.world.borrow().now
}

/// The audio written, without its silence: when each sample was written.
fn sounding(shack: &Shack) -> Vec<i64> {
    let world = shack.world.borrow();
    world
        .written
        .iter()
        .filter(|w| w.1 != 0.0)
        .map(|w| w.0)
        .collect()
}

#[test]
fn a_waveform_given_before_the_key_waits_and_keeps_its_place_in_the_period() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForMessage);
    let given = shack.world.borrow().now;
    let samples = vec![1.0; 48_000 * 2];
    let len = samples.len();
    shack.part.waveform(
        A,
        Waveform {
            samples,
            skip_samples: 0,
        },
    );
    assert_eq!(shack.got(), [Got::Approved(0)]);
    let keyed = until_transmitting(&mut shack);
    shack.run_until("the end", |s| s.got().last() == Some(&Got::Ended));
    assert_eq!(shack.got(), [Got::Approved(0), Got::Started, Got::Ended]);
    let sounding = sounding(&shack);
    let first = sounding[0];
    assert!(first >= keyed && first > given, "{given} {keyed} {first}");
    let passed = usize::try_from((first - given) * 48).expect("a time");
    assert_eq!(sounding.len(), len - passed);
}

#[test]
fn a_waveform_whose_samples_passed_before_the_key_plays_nothing() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForMessage);
    let samples = vec![1.0; 48];
    shack.part.waveform(
        A,
        Waveform {
            samples,
            skip_samples: 0,
        },
    );
    until_transmitting(&mut shack);
    shack.run_ms(1000);
    assert_eq!(shack.got(), [Got::Approved(0)]);
    assert!(sounding(&shack).is_empty());
}

#[test]
fn a_tone_given_before_the_key_starts_with_the_key() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForTune);
    shack.run_until("the approval", |s| s.got() == [Got::Approved(0)]);
    let played_frequency_hz = 1500.0;
    shack.part.tone(
        A,
        Tone {
            played_frequency_hz,
        },
    );
    let keyed = until_transmitting(&mut shack);
    assert_eq!(shack.got(), [Got::Approved(0)]);
    shack.run_ms(500);
    assert_eq!(shack.got(), [Got::Approved(0), Got::Started]);
    assert!(sounding(&shack)[0] >= keyed);
}

#[test]
fn a_waveform_given_before_a_key_that_fails_plays_nothing() {
    let key = refuses(KEY, ExchangeFailure::Rejected);
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.world.borrow_mut().rule = Some(key);
    shack.request(A, TransmitterUse::ForMessage);
    let samples = vec![1.0; 48_000 * 2];
    shack.part.waveform(
        A,
        Waveform {
            samples,
            skip_samples: 0,
        },
    );
    shack.run_ms(3000);
    assert_eq!(shack.got(), [Got::Approved(0), NOT_READY]);
    assert!(sounding(&shack).is_empty());
}

#[test]
fn an_swr_fault_halts_and_lasts_for_messages() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(500);
    let played_frequency_hz = 1500.0;
    shack.part.tone(
        A,
        Tone {
            played_frequency_hz,
        },
    );
    shack.run_ms(1500);
    assert_eq!(shack.part.transmitter_twin().tone_level, Some(-10));
    shack.world.borrow_mut().swr = 3.0;
    shack.run_ms(1500);
    let swr = Got::Refused(TransmitterRefusal::SwrFaultLasts);
    assert_eq!(shack.got(), [Got::Approved(0), Got::Started, swr]);
    assert_eq!(shack.world.borrow().causes, [HaltCause::SwrFault]);
    assert!(!shack.world.borrow().transmitting);
    assert_eq!(shack.part.transmitter_twin().tone_level, None);
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForMessage);
    assert_eq!(shack.got().last(), Some(&swr));
}

#[test]
fn a_finding_steps_up_until_the_alc_passes_its_limit() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForLevelFinding);
    assert!(shack.part.transmitter_twin().finding);
    shack.run_ms(500);
    let played_frequency_hz = 1500.0;
    shack.part.tone(
        A,
        Tone {
            played_frequency_hz,
        },
    );
    shack.run_until("a step", |s| {
        s.part.transmitter_twin().tone_level == Some(-27)
    });
    shack.world.borrow_mut().alc = 0.09;
    shack.run_ms(600);
    let twin = shack.part.transmitter_twin();
    assert_eq!(twin.result, Some(LevelResult::AlcBeforeTarget));
    assert!(!twin.finding);
    assert_eq!(twin.common_audio_drive, -28);
    let ended = Got::Refused(TransmitterRefusal::FindingEnded);
    assert_eq!(shack.got().last(), Some(&ended));
    let saved = shack.world.borrow().saved.last().map(|s| s.changes.clone());
    let band = BandLevel {
        band: "20m".to_owned(),
        drive_db: -28,
    };
    assert_eq!(
        saved,
        Some(vec![
            SettingChange::KeptAudioDrives(vec![band]),
            SettingChange::KeptCommonAudioDrive(-28)
        ])
    );
}

#[test]
fn a_tune_on_a_band_taken_up_without_a_kept_level_is_no_finding() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForTune);
    assert!(!shack.part.transmitter_twin().finding);
    shack.run_ms(500);
    let played_frequency_hz = 1500.0;
    shack.part.tone(
        A,
        Tone {
            played_frequency_hz,
        },
    );
    shack.run_ms(100);
    let twin = shack.part.transmitter_twin();
    assert!(!twin.finding);
    assert_eq!(twin.tone_level, Some(twin.common_audio_drive));
}

#[test]
fn a_halted_tone_interrupts_the_finding() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.request(A, TransmitterUse::ForLevelFinding);
    shack.run_ms(500);
    let played_frequency_hz = 1500.0;
    shack.part.tone(
        A,
        Tone {
            played_frequency_hz,
        },
    );
    shack.run_ms(200);
    shack.part.halt_audio(A, HaltAudio);
    let twin = shack.part.transmitter_twin();
    assert_eq!(twin.result, Some(LevelResult::Interrupted));
    assert_eq!(twin.common_audio_drive, -10);
}

#[test]
fn an_output_refused_is_opened_again_at_a_tune_check_only() {
    let refused = NativeFormat {
        encoding: SampleEncoding::Other,
        ..FORMAT
    };
    let mut shack = Shack::new(Some(cat_radio()), |w| {
        w.output = AudioOutputState::Open(refused);
    });
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", |s| s.part.attached_letters() == [A]);
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioError]);
    shack.world.borrow_mut().output = AudioOutputState::Open(FORMAT);
    shack.run_ms(20_000);
    let expected = [RadioNotReady::LinkMissing, RadioNotReady::LinkError];
    assert_eq!(not_ready(&shack), expected);
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(500);
    assert_eq!(shack.got(), [Got::Approved(0)]);
    assert!(not_ready(&shack).is_empty());
}

#[test]
fn an_output_lost_ends_the_audio_and_opens_again_after_a_second() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    shack.key();
    let samples = vec![1.0; 48_000 * 4];
    let skip_samples = 0;
    shack.part.waveform(
        A,
        Waveform {
            samples,
            skip_samples,
        },
    );
    shack.run_ms(500);
    shack.world.borrow_mut().output = AudioOutputState::Missing;
    shack.run_ms(20);
    assert_eq!(shack.got(), [Got::Approved(0), Got::Started, NOT_READY]);
    shack.world.borrow_mut().output = AudioOutputState::Open(FORMAT);
    let took = shack.run_until("the output", |s| not_ready(s).is_empty());
    assert!((950..=1050).contains(&took), "{took}");
    assert!(shack.world.borrow().causes.is_empty());
}

#[test]
fn the_slice_audio_comes_while_the_slice_is_live() {
    let mut shack = Shack::linked(cat_radio(), |_| ());
    let condition = |s: &Shack| s.part.slice_twin(A).expect("a twin").audio_condition;
    assert_eq!(condition(&shack), AudioCondition::AudioRunning);
    let buffer = |first_frame| {
        AudioInputEvent::Buffer(NativeBuffer {
            data: vec![0; 480 * 4],
            frames: 480,
            first_frame,
            age_ms: Some(0.0),
            silent: false,
            discontinuity: false,
        })
    };
    shack.world.borrow_mut().input.push_back(buffer(0));
    shack.run_ms(10);
    assert!(shack.world.borrow().blocks[0].new_start);
    shack.world.borrow_mut().input.push_back(buffer(480));
    shack.run_ms(10);
    assert!(!shack.world.borrow().blocks[1].new_start);
    shack
        .world
        .borrow_mut()
        .input
        .push_back(AudioInputEvent::Missing);
    shack.run_ms(20);
    assert_eq!(condition(&shack), AudioCondition::AudioMissing);
    let ready = shack.world.borrow().receive.last().map(|v| v.audio_ready);
    assert_eq!(ready, Some(false));
}

// One station at a time, on a FlexRadio with two slices.

fn two_slices() -> Shack {
    let mut shack = Shack::linked_with(
        flex_radio(),
        |w| {
            w.flex_there = true;
            w.flex_next = ['A', 'B', 'C'].into();
        },
        |s| s.slice_count = 2,
    );
    shack.run_until("the radio ready", |s| not_ready(s).is_empty());
    shack.forget();
    shack
}

#[test]
fn the_session_opens_the_slices_and_tunes_them_before_they_are_live() {
    let shack = two_slices();
    assert_eq!(shack.part.attached_letters(), [A, B]);
    assert_eq!(shack.part.slices_offered(), 2);
    for slice in &shack.world.borrow().slices {
        assert!((slice.1 - 14_074_000.0).abs() < 0.5);
        assert_eq!(slice.2.sideband, Some(Sideband::Usb));
    }
    let twin = shack.part.slice_twin(B).expect("a twin");
    assert_eq!(twin.audio_condition, AudioCondition::AudioRunning);
}

#[test]
fn the_transmitter_moves_to_the_station_that_is_approved() {
    let mut shack = two_slices();
    shack.request(B, TransmitterUse::ForMessage);
    shack.run_ms(300);
    let expected = [FlexCommand::MoveTransmitter('B'), FlexCommand::Key];
    assert_eq!(shack.world.borrow().flex_commands, expected);
    assert_eq!(shack.part.transmitter_twin().current_slice, Some(B));
}

#[test]
fn the_station_refused_first_is_approved_first_after_the_qso() {
    let mut shack = two_slices();
    let message = TransmitterUse::ForMessage;
    let other = Got::Refused(TransmitterRefusal::OtherStationTransmits);
    let qso = Some(TransmitterNeed::ForQso);
    shack.part.transmitter_need_changed(A, qso);
    shack.part.transmitter_need_changed(B, qso);
    shack.request(A, message);
    shack.run_ms(300);
    shack.part.release_transmitter(A, RELEASE);
    shack.run_ms(300);
    shack.request(B, message);
    shack.request(A, message);
    shack.run_ms(300);
    shack.part.release_transmitter(A, RELEASE);
    shack.part.transmitter_need_changed(A, None);
    shack.part.transmitter_need_changed(A, qso);
    shack.request(A, message);
    shack.request(B, message);
    let got = shack.world.borrow().transmit.clone();
    assert_eq!(
        got,
        [
            (A, Got::Approved(0)),
            (A, Got::Released),
            (B, other),
            (A, Got::Approved(0)),
            (A, Got::Released),
            (A, other),
            (B, Got::Approved(0)),
        ]
    );
}

#[test]
fn a_slice_lost_outside_is_opened_again_only_when_the_operator_says_so() {
    for open_new in [true, false] {
        let mut shack = two_slices();
        {
            let mut world = shack.world.borrow_mut();
            world.slices.retain(|s| s.0 != 'B');
            world.flex_reports.push(FlexReport::SliceGone('B'));
            world.flex_next = ['B'].into();
        }
        shack.run_ms(2000);
        assert_eq!(shack.part.slices_lost(), [B]);
        assert_eq!(shack.part.attached_letters(), [A]);
        assert!(shack.world.borrow().flex_commands.is_empty());
        let letter = B;
        shack
            .part
            .slice_lost_answer(SliceLostAnswer { letter, open_new });
        shack.run_ms(1000);
        assert!(shack.part.slices_lost().is_empty());
        let saved = shack.world.borrow().saved.clone();
        if open_new {
            assert_eq!(shack.part.attached_letters(), [A, B]);
            assert!(saved.is_empty());
        } else {
            assert_eq!(shack.part.attached_letters(), [A]);
            assert_eq!(saved[0].changes, [SettingChange::SliceCount(1)]);
        }
    }
}

#[test]
fn a_slice_count_lowered_closes_the_highest_letter() {
    let mut shack = two_slices();
    let mut settings = shack.settings.clone();
    settings.slice_count = 1;
    shack
        .part
        .settings_changed(settings, NamedAudioEndpoints::default());
    shack.run_ms(100);
    assert_eq!(shack.part.attached_letters(), [A]);
    assert!(shack.part.slices_lost().is_empty());
    let expected = [FlexCommand::CloseSlice('B')];
    assert_eq!(shack.world.borrow().flex_commands, expected);
}

#[test]
fn a_slice_without_a_station_is_closed_and_no_other_opened() {
    let mut shack = Shack::with_settings(
        Some(flex_radio()),
        |w| {
            w.flex_there = true;
            w.flex_next = ['A', 'D', 'B'].into();
        },
        |s| s.slice_count = 2,
    );
    shack.part.shack_in_service_changed(true);
    shack.run_ms(5000);
    assert_eq!(shack.part.attached_letters(), [A]);
    let commands = shack.world.borrow().flex_commands.clone();
    let opened = commands.iter().filter(|c| **c == FlexCommand::OpenSlice);
    assert_eq!(opened.count(), 2);
    assert!(commands.contains(&FlexCommand::CloseSlice('D')));
}

#[test]
fn an_unnamed_flexradio_is_named_and_linked_without_a_second_search() {
    let mut shack = Shack::new(None, |w| {
        w.flex_there = true;
        w.flex_next = ['A'].into();
    });
    shack.part.shack_in_service_changed(true);
    shack.run_until("the link", |s| s.part.attached_letters() == [A]);
    // The band taken up keeps its level too (KeptAudioDrives); the radio is saved once.
    let radio = SettingChange::Radio(Some(flex_radio()));
    let saved: Vec<_> = shack
        .world
        .borrow()
        .saved
        .iter()
        .map(|s| s.changes.clone())
        .collect();
    assert_eq!(saved.iter().filter(|c| c.contains(&radio)).count(), 1);
    let mut settings = shack.settings.clone();
    settings.radio = Some(flex_radio());
    shack
        .part
        .settings_changed(settings, NamedAudioEndpoints::default());
    shack.run_ms(500);
    assert!(!shack.part.link_closed());
    assert_eq!(shack.part.attached_letters(), [A]);
}

#[test]
fn an_error_of_the_session_is_tried_again_only_at_a_tune_check() {
    let mut shack = Shack::new(Some(flex_radio()), |w| {
        w.flex_there = true;
        w.flex_next = ['A'].into();
        w.flex_end = Some(SessionEnd::IncompatibleApi);
    });
    shack.part.shack_in_service_changed(true);
    shack.run_ms(500);
    assert_eq!(shack.world.borrow().causes, [HaltCause::RadioError]);
    assert_eq!(shack.part.retry_after_ms(), None);
    shack.world.borrow_mut().flex_end = None;
    shack.run_ms(30_000);
    assert!(!is_linked(&shack));
    shack.part.release_transmitter(A, AT_HALT);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(1000);
    assert_eq!(shack.got(), [Got::Approved(0)]);
    assert!(not_ready(&shack).is_empty());
}

#[test]
fn a_flexradio_without_the_key_refuses_the_transmitter() {
    let mut shack = Shack::linked(flex_radio(), |w| {
        w.flex_there = true;
        w.flex_next = ['A'].into();
        w.abilities = vec![RadioAbility::DataRadioMode];
    });
    assert_eq!(not_ready(&shack), [RadioNotReady::CannotKey]);
    shack.request(A, TransmitterUse::ForMessage);
    shack.request(A, TransmitterUse::ForTune);
    shack.run_ms(100);
    assert_eq!(shack.got(), [NOT_READY, NOT_READY]);
    shack.part.station_changed(B, STATION);
    assert!(shack.world.borrow().flex_commands.is_empty());
}
