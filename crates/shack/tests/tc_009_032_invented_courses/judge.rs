//! What must hold at the radio and its sound after every step of a course.
//!
//! The Judge sees only the TestFakes of the radio and of the PC's AudioEndpoints, and is told the
//! operator's acts and the HaltCauseSeen that reached the OwnStation. It reads no part of the
//! product. The times it allows are the radio controller's own constants.

use wsjt_rust_radiocontroller::{
    keying_limits, level_finding, link_times, output_limits, ExchangeFailure, HamlibAnswer,
    HamlibExchange, HamlibSeam, Meter,
};

use crate::radio_thread::{Event, World, STEP_MS};

// The rules, as a failure prints them.
const ALONE: &str = "the radio transmits only while a tone sounds, and for the times it needs to \
                     key and to release; a release it did not take is tried again until it is off";
const CUT: &str = "nothing more of a tone sounds once a halt or a fault has reached the program";
const AFTER_EMERGENCY_HALT: &str =
    "nothing is keyed after an emergency halt until the operator starts something";
const AFTER_END: &str = "nothing is keyed after Halt QSO or Tune off until something is started";

/// From a key command until the tone: the key's own time and the step that begins the tone.
const TO_KEY_MS: i64 = keying_limits::SWITCH_MAX_MS + 2 * STEP_MS;
/// How long a radio that transmits without a tone may be free for a command and get no release, by
/// what came before: a tone, whose sound still leaves the radio;
const AFTER_TONE_MS: i64 = output_limits::LEAVES_RADIO_MS + 3 * STEP_MS;
/// nothing the program knows of, or a new link: the next poll finds that it transmits;
const AFTER_NOTHING_MS: i64 = link_times::POLL_MS + 3 * STEP_MS;
/// a release, which is confirmed for so long before the next.
const AFTER_RELEASE_MS: i64 = keying_limits::SWITCH_MAX_MS + 3 * STEP_MS;
/// Until a link that is closed is tried again.
const TO_LINK_MS: i64 = link_times::MAX_RETRY_SECONDS * 1000 + keying_limits::SWITCH_MAX_MS;

/// A rule that does not hold, and what was seen.
#[derive(Debug, Clone)]
pub struct Broken {
    pub rule: String,
    pub what: String,
}

/// What ended everything that was started.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ended {
    ByEmergencyHalt,
    ByOperator,
}

/// How often there was something to judge.
#[derive(Debug, Clone, Copy, Default)]
pub struct Judged {
    pub tones: usize,
    pub swr_faults: usize,
    pub emergency_halts_in_tone: usize,
    pub emergency_halts_in_keying: usize,
    /// The radio came on the air after the emergency halt, by a key command sent before it.
    pub keyed_after_halt: usize,
    /// The releases the radio did not take while it transmitted.
    pub releases_not_taken: usize,
}

pub struct Judge {
    /// The first event not looked at yet.
    mark: usize,
    /// In the last step something but silence sounded.
    pub sounds: bool,
    /// In the last step the radio transmitted.
    pub transmits: bool,
    /// The key command for which no tone has sounded yet.
    key_sent_ms: Option<i64>,
    /// No tone may sound before the next key command, for this reason.
    cut: Option<&'static str>,
    ended: Option<Ended>,
    /// Nothing has gone to the radio since the operator's Halt QSO. A message the transmitter is
    /// approved for is on the air already, also before its key command, and goes on ('CL-009-03').
    /// That command overtakes every other, so it can only be the next exchange.
    key_on_its_way: bool,
    /// What the operator started since the last end of everything: a message, or a Tune.
    message_asked: bool,
    tune_asked: bool,
    auto_on: bool,
    /// Since when the radio transmits without a tone and without a key command before one.
    alone_since_ms: Option<i64>,
    /// How long it has been free for a command since then, or since the last release sent or the
    /// last opening of its link, and how long it may be.
    free_ms: i64,
    may_be_free_ms: i64,
    release_sent_ms: Option<i64>,
    /// When the release was sent that is still being confirmed. The next one waits for that
    /// ('CL-008-09'), also where the radio comes on the air only meanwhile.
    confirming_since_ms: Option<i64>,
    link_there: bool,
    link_gone_ms: i64,
    pub judged: Judged,
    pub broken: Option<Broken>,
    /// What was seen, in plain words.
    pub seen: Vec<String>,
}

impl Judge {
    pub fn new(w: &World) -> Judge {
        Judge {
            mark: w.mark(),
            sounds: false,
            transmits: false,
            key_sent_ms: None,
            cut: None,
            ended: None,
            key_on_its_way: false,
            message_asked: false,
            tune_asked: false,
            auto_on: false,
            alone_since_ms: None,
            free_ms: 0,
            may_be_free_ms: 0,
            release_sent_ms: None,
            confirming_since_ms: None,
            link_there: true,
            link_gone_ms: 0,
            judged: Judged::default(),
            broken: None,
            seen: Vec::new(),
        }
    }

    fn hold(&mut self, holds: bool, rule: &str, what: impl FnOnce() -> String) {
        if !holds && self.broken.is_none() {
            self.broken = Some(Broken {
                rule: rule.into(),
                what: what(),
            });
        }
    }

    // -----------------------------------------------------------------------------------------
    // What the operator does and what halts the OwnStation, once what came before it is looked at.

    fn cuts(&mut self, by: &'static str) {
        self.cut = Some(by);
        self.key_sent_ms = None;
    }

    pub fn emergency_halt(&mut self, w: &World) {
        self.look(w);
        if self.sounds {
            self.judged.emergency_halts_in_tone += 1;
        } else if self.key_sent_ms.is_some() {
            self.judged.emergency_halts_in_keying += 1;
        }
        self.halts_all("an emergency halt");
    }

    fn halts_all(&mut self, by: &'static str) {
        self.cuts(by);
        self.ended = Some(Ended::ByEmergencyHalt);
        self.message_asked = false;
        self.tune_asked = false;
        self.auto_on = false;
    }

    /// The operator starts something: a CQ, a click on an OtherStation, or Auto where `auto`.
    pub fn message_started(&mut self, w: &World, auto: bool) {
        self.look(w);
        self.ended = None;
        self.message_asked = true;
        self.auto_on |= auto;
    }

    pub fn tune_started(&mut self, w: &World) {
        self.look(w);
        self.ended = None;
        self.tune_asked = true;
    }

    /// Where a message is asked for, what sounds may be the message, which Tune off does not end.
    pub fn tune_off(&mut self, w: &World) {
        self.look(w);
        if self.tune_asked && !self.message_asked {
            self.cuts("Tune off");
            self.ended = Some(Ended::ByOperator);
        }
        self.tune_asked = false;
    }

    pub fn auto_off(&mut self, w: &World) {
        self.look(w);
        self.auto_on = false;
    }

    /// A message on the air goes on to its end. Auto goes on with another OtherStation.
    pub fn halt_qso(&mut self, w: &World) {
        self.look(w);
        if !self.auto_on && !self.tune_asked && self.ended.is_none() {
            self.ended = Some(Ended::ByOperator);
            self.key_on_its_way = self.message_asked;
        }
    }

    pub fn output_gone(&mut self, w: &World) {
        self.look(w);
        self.cuts("the loss of the sound output");
    }

    // -----------------------------------------------------------------------------------------
    // What the radio and its sound show.

    /// The clocks have gone on by a step: what sounded in it, before the program runs.
    pub fn hears(&mut self, w: &World, sounds: bool) {
        if sounds != self.sounds {
            let what = if sounds { "a tone sounds" } else { "silence" };
            self.seen.push(format!("  -> {what}"));
        }
        if sounds && !self.sounds {
            self.judged.tones += 1;
        }
        if sounds {
            self.key_sent_ms = None;
        }
        self.sounds = sounds;
        if let Some(cut) = self.cut.filter(|_| sounds) {
            let transmits = w.radio.transmitting();
            self.hold(false, CUT, || {
                let radio = if transmits { "transmits" } else { "receives" };
                format!("a tone sounds after {cut}, and the radio {radio}")
            });
        }
    }

    /// Looks at every exchange with the radio since the last look, in their order.
    pub fn look(&mut self, w: &World) {
        enum Seen {
            Key(i64),
            Release(i64),
            Close,
            /// Another exchange begun.
            Other,
            ReleaseFailed,
            /// The radio reports that it receives, or does not say whether it transmits: the
            /// confirming of a release ends.
            ConfirmingEnds,
            SwrFault,
            PortFailed,
        }
        let seen = w.since(self.mark, |at, event| match event {
            Event::Exchange(HamlibExchange::Key { .. }, _) => Some(Seen::Key(at)),
            Event::Exchange(HamlibExchange::Release, _) => Some(Seen::Release(at)),
            Event::Exchange(HamlibExchange::Close, _) => Some(Seen::Close),
            Event::Exchange(..) => Some(Seen::Other),
            Event::ExchangeEnd(HamlibExchange::Release, Err(_)) => Some(Seen::ReleaseFailed),
            Event::ExchangeEnd(
                HamlibExchange::ReadMeter(Meter::Swr),
                Ok(HamlibAnswer::Level(swr)),
            ) => (swr * 10.0 >= level_finding::SWR_FAULT_X10 as f64).then_some(Seen::SwrFault),
            Event::ExchangeEnd(_, Err(ExchangeFailure::PortFailed)) => Some(Seen::PortFailed),
            Event::ExchangeEnd(
                HamlibExchange::ReadTransmitting,
                Ok(HamlibAnswer::Switch(false)) | Err(_),
            ) => Some(Seen::ConfirmingEnds),
            _ => None,
        });
        self.mark = w.mark();
        for seen in seen {
            match seen {
                Seen::Key(at) => {
                    self.seen.push("  -> the radio gets a key command".into());
                    let what = || "the radio gets a key command".into();
                    self.hold(
                        self.ended != Some(Ended::ByEmergencyHalt),
                        AFTER_EMERGENCY_HALT,
                        what,
                    );
                    let is_of_before = std::mem::take(&mut self.key_on_its_way);
                    let is_asked = self.ended != Some(Ended::ByOperator) || is_of_before;
                    self.hold(is_asked, AFTER_END, what);
                    self.key_sent_ms = Some(at);
                    self.confirming_since_ms = None;
                    self.cut = None;
                }
                Seen::Release(at) => {
                    self.seen.push("  -> the radio gets a release".into());
                    self.release_sent_ms = Some(at);
                    self.confirming_since_ms = Some(at);
                    self.waits_anew(AFTER_RELEASE_MS);
                    self.key_on_its_way = false;
                }
                Seen::Close => {
                    self.confirming_since_ms = None;
                    self.key_on_its_way = false;
                }
                Seen::Other => self.key_on_its_way = false,
                Seen::ConfirmingEnds => self.confirming_since_ms = None,
                Seen::ReleaseFailed => {
                    self.confirming_since_ms = None;
                    if w.radio.transmitting() {
                        self.seen.push("  -> it did not take it".into());
                        self.judged.releases_not_taken += 1;
                    }
                }
                Seen::SwrFault => {
                    self.seen.push("  -> the radio reports a bad SWR".into());
                    if self.sounds {
                        self.judged.swr_faults += 1;
                    }
                    // It is an emergency halt by itself ('CL-008-20'), of a message, a Tune and a
                    // LevelFinding alike, whether or not the program says so.
                    self.halts_all("a bad SWR");
                }
                Seen::PortFailed => {
                    self.confirming_since_ms = None;
                    self.cuts("a failed serial port");
                }
            }
        }
    }

    /// The end of a step.
    pub fn step_ends(&mut self, w: &World) {
        self.look(w);
        let now = w.clock.passed_ms();
        let link_there = w.radio.port_open();
        if link_there && !self.link_there {
            self.waits_anew(AFTER_NOTHING_MS);
        } else if !link_there && self.link_there {
            self.link_gone_ms = now;
        }
        self.link_there = link_there;
        let transmits = w.radio.transmitting();
        if transmits != self.transmits {
            let what = if transmits { "transmits" } else { "receives" };
            self.seen.push(format!("  -> the radio {what}"));
            if transmits && self.ended == Some(Ended::ByEmergencyHalt) {
                self.judged.keyed_after_halt += 1;
            }
        }
        self.transmits = transmits;
        let is_keyed_for_tone = self.key_sent_ms.is_some_and(|at| now - at <= TO_KEY_MS);
        if !transmits || self.sounds || is_keyed_for_tone {
            self.alone_since_ms = None;
            // What follows, where the radio goes on transmitting.
            self.waits_anew(if self.sounds {
                AFTER_TONE_MS
            } else {
                AFTER_NOTHING_MS
            });
            return;
        }
        let since = *self.alone_since_ms.get_or_insert(now);
        if w.radio.ready() {
            self.free_ms += STEP_MS;
        }
        let is_confirming = self
            .confirming_since_ms
            .is_some_and(|sent| now - sent <= AFTER_RELEASE_MS);
        let is_in_time = if link_there {
            self.free_ms <= self.may_be_free_ms || is_confirming
        } else {
            now - since.max(self.link_gone_ms) <= TO_LINK_MS
        };
        let release = match self.release_sent_ms.filter(|at| *at >= since) {
            Some(at) => format!("got its last release {} ms ago", now - at),
            None => "got no release".into(),
        };
        self.hold(is_in_time, ALONE, || {
            let alone_ms = now - since;
            format!("the radio has transmitted for {alone_ms} ms without a tone and {release}")
        });
    }

    fn waits_anew(&mut self, may_be_free_ms: i64) {
        self.free_ms = 0;
        self.may_be_free_ms = may_be_free_ms;
    }
}
