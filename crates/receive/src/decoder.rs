//! Receive's decoder: the thread on which the decoder runs go, and Receive's hold on it
//! ('CL-007-03', 'CL-007-05').

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use crate::decoder_run::{DecoderRun, RunHost, RunKind, RunMessage, SharedCallsigns};
use crate::ft4::Ft4Decoder;
use crate::ft8::Ft8Decoder;
use crate::neighbours::OperatingMode;
use crate::port::HashedCallsignTable;
use crate::seams::{DecoderPaceSeam, DecoderPoint, DecoderStep};

#[cfg(test)]
mod tests;

/// What the decoder gives, in its order.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// A message of the decoder run in work.
    Message(Box<RunMessage>),
    /// The end of the decoder run in work.
    End {
        /// The withdrawal ended it.
        withdrawn: bool,
    },
}

/// The decoder as Receive holds it.
pub struct Decoder {
    pace: Arc<dyn DecoderPaceSeam>,
    callsigns: SharedCallsigns,
    worker: Worker,
}

/// Receive's ends of one decoder thread.
struct Worker {
    runs: Sender<(DecoderRun, Arc<Ending>)>,
    given: Receiver<Given>,
    /// Of the decoder run made last.
    ending: Arc<Ending>,
}

/// What ends a decoder run at its next halt point.
#[derive(Debug, Default)]
struct Ending {
    time_limit: AtomicBool,
    withdrawn: AtomicBool,
    /// DebugAid: the end of the period on the PC's UTC clock, in ms; 0 where not told.
    deadline_utc_ms: AtomicI64,
}

impl Decoder {
    /// A decoder that has just started.
    pub fn new(pace: Arc<dyn DecoderPaceSeam>) -> Self {
        let callsigns = SharedCallsigns::default();
        let worker = Worker::start(Arc::clone(&pace), callsigns.clone());
        Self {
            pace,
            callsigns,
            worker,
        }
    }

    /// Makes a decoder run. The one before has ended.
    pub fn make(&mut self, run: DecoderRun) {
        self.worker.ending = Arc::default();
        // Without a thread to take it the decoder run shows no progress, and its stall time
        // restarts the decoder.
        let _ = self
            .worker
            .runs
            .send((run, Arc::clone(&self.worker.ending)));
    }

    /// DebugAid: the end of the period of the decoder run made last, on the PC's UTC clock.
    pub fn deadline_is(&self, utc_ms: i64) {
        self.worker
            .ending
            .deadline_utc_ms
            .store(utc_ms, Ordering::SeqCst);
    }

    /// What the decoder has given and Receive has not taken.
    pub fn take(&mut self) -> Option<Given> {
        self.worker.given.try_recv().ok()
    }

    /// The time limit of the decoder run in work is reached.
    pub fn end_at_time_limit(&mut self) {
        self.worker.ending.time_limit.store(true, Ordering::SeqCst);
    }

    /// Withdraws the decoder run in work.
    pub fn withdraw(&mut self) {
        self.worker.ending.withdrawn.store(true, Ordering::SeqCst);
    }

    /// Starts the decoder anew: what the thread before still does reaches nobody. The callsigns
    /// learned stay.
    pub fn restart(&mut self) {
        self.withdraw();
        self.callsigns = self.callsigns.parted();
        self.worker = Worker::start(Arc::clone(&self.pace), self.callsigns.clone());
    }

    /// Learns the callsigns of a text transmit packs.
    pub fn learn_packed(&self, text: &str, own_callsign: &str) {
        // A text that cannot be packed teaches nothing.
        let _ = self.callsigns.learn_packed(text, own_callsign);
    }

    /// The table of hashed callsigns.
    pub fn hashed_callsigns(&self) -> HashedCallsignTable {
        self.callsigns.table().entries()
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // The thread ends at the next halt point, as nobody gives it a further decoder run.
        self.withdraw();
    }
}

impl Worker {
    fn start(pace: Arc<dyn DecoderPaceSeam>, callsigns: SharedCallsigns) -> Self {
        let (runs, runs_made) = channel::<(DecoderRun, Arc<Ending>)>();
        let (giving, given) = channel();
        // DebugAid: the decoder's lines and its thread name the station that made it.
        let letter = wstx_eventlog::letter();
        let name = match letter {
            '-' => "decoder".to_owned(),
            letter => format!("decoder {letter}"),
        };
        let thread = thread::Builder::new().name(name);
        // Where the PC gives no thread, the stall time of the first decoder run tries again.
        let _ = thread.spawn(move || {
            wstx_eventlog::set_letter(letter);
            let mut decoders = Decoders::new(callsigns);
            for (run, ending) in runs_made {
                let mut host = Host {
                    step: |point| DecoderStep {
                        period_start_ms: run.period_start_ms,
                        ft8_decoder_run: run.kind.ft8_decoder_run(),
                        point,
                    },
                    pace: &*pace,
                    giving: &giving,
                    ending: &ending,
                    withdrawn: false,
                    messages: 0,
                };
                let timed = wstx_eventlog::Timed::start();
                host.reached(DecoderPoint::Begun);
                decoders.run(&run, &mut host);
                log_run(&run, timed, host.messages, &ending, host.withdrawn);
                host.reached(DecoderPoint::BeforeEnd);
                let end = Given::End {
                    withdrawn: host.withdrawn,
                };
                if giving.send(end).is_err() {
                    return;
                }
                host.reached(DecoderPoint::EndGiven);
            }
        });
        Self {
            runs,
            given,
            ending: Arc::default(),
        }
    }
}

/// Whom a decoder run on the thread gives its messages.
struct Host<'a, S: Fn(DecoderPoint) -> DecoderStep> {
    step: S,
    pace: &'a dyn DecoderPaceSeam,
    giving: &'a Sender<Given>,
    ending: &'a Ending,
    /// A halt point has seen the withdrawal.
    withdrawn: bool,
    /// DebugAid: the messages given.
    messages: usize,
}

/// DebugAid: a decoder run with its wall and CPU time, its messages, and whether it ended before
/// the end of its period.
fn log_run(
    run: &DecoderRun,
    timed: Option<wstx_eventlog::Timed>,
    messages: usize,
    ending: &Ending,
    withdrawn: bool,
) {
    let Some(timed) = timed else { return };
    let end_ms = wstx_eventlog::utc_ms();
    let deadline_ms = ending.deadline_utc_ms.load(Ordering::SeqCst);
    let before_deadline = if deadline_ms == 0 {
        "-".to_owned()
    } else {
        (end_ms <= deadline_ms).to_string()
    };
    wstx_eventlog::event!(
        "decoding run {:?} {:?} of period {}: begun {} ms, ended {end_ms} ms, wall {} ms, \
         CPU {} ms, {messages} messages, ended before the period's end {deadline_ms} ms: \
         {before_deadline}, at the time limit {}, withdrawn {withdrawn}",
        run.kind.operating_mode(),
        run.kind,
        run.period_start_ms,
        timed.begun_utc_ms(),
        timed.wall_ms(),
        timed.cpu_ms(),
        ending.time_limit.load(Ordering::SeqCst),
    );
}

impl<S: Fn(DecoderPoint) -> DecoderStep> Host<'_, S> {
    fn reached(&self, point: DecoderPoint) {
        self.pace.reached((self.step)(point));
    }
}

impl<S: Fn(DecoderPoint) -> DecoderStep> RunHost for Host<'_, S> {
    fn give(&mut self, message: RunMessage) {
        // After a restart nobody takes it.
        self.messages += 1;
        let _ = self.giving.send(Given::Message(Box::new(message)));
        self.reached(DecoderPoint::MessageGiven);
    }

    fn halts(&mut self) -> bool {
        self.reached(DecoderPoint::HaltPoint);
        self.withdrawn |= self.ending.withdrawn.load(Ordering::SeqCst);
        self.withdrawn || self.ending.time_limit.load(Ordering::SeqCst)
    }
}

/// The decoders of the two OperatingModes, and what they hold from one decoder run to the next.
struct Decoders {
    ft8: Ft8Decoder,
    ft4: Ft4Decoder,
    callsigns: SharedCallsigns,
    /// The source, the OperatingMode and the period start of the last decoder run.
    last: Option<(u64, OperatingMode, i64)>,
}

impl Decoders {
    fn new(callsigns: SharedCallsigns) -> Self {
        Self {
            ft8: Ft8Decoder::new(),
            ft4: Ft4Decoder::new(),
            callsigns,
            last: None,
        }
    }

    fn run(&mut self, run: &DecoderRun, host: &mut dyn RunHost) {
        if !run.has_audio() {
            return;
        }
        let period = (run.source, run.kind.operating_mode(), run.period_start_ms);
        if self.last.replace(period) != Some(period) {
            self.ft8.drop_period();
        }
        match run.kind {
            RunKind::Ft8(which) => self.ft8.run(run, which, &self.callsigns, host),
            RunKind::Ft4 => self.ft4.run(run, &self.callsigns, host),
        }
    }
}
