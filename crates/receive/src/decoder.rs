//! Receive's decoder: the thread on which the decoder runs go, and Receive's hold on it
//! ('CL-007-03', 'CL-007-05').

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use crate::decoder_run::{DecoderRun, RunHost, RunKind, RunMessage, SharedCallsigns};
use crate::ft4::Ft4Decoder;
use crate::ft8::Ft8Decoder;
use crate::neighbours::OperatingMode;
use crate::port::HashedCallsignTable;
use crate::seams::{DecoderPaceSeam, DecoderPoint, DecoderStep};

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
        // Before the thread can take it, so that none of its other points comes first.
        self.pace.reached(step_of(&run, DecoderPoint::Ordered));
        // Without a thread to take it the decoder run shows no progress, and its stall time
        // restarts the decoder.
        let _ = self
            .worker
            .runs
            .send((run, Arc::clone(&self.worker.ending)));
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
        // Transmit still needs this station's learned calls. Copy them so the old
        // worker cannot change the new decoder's table while it winds down.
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
        self.callsigns.table().hashed_callsign_table()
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
        let thread = thread::Builder::new().name("decoder".to_owned());
        // Where the PC gives no thread, the stall time of the first decoder run tries again.
        let _ = thread.spawn(move || {
            let mut decoders = Decoders::new(callsigns);
            for (run, ending) in runs_made {
                let mut host = Host {
                    run: &run,
                    pace: &*pace,
                    giving: &giving,
                    ending: &ending,
                    withdrawn: false,
                };
                host.reached(DecoderPoint::Begun);
                decoders.run(&run, &mut host);
                host.reached(DecoderPoint::BeforeEnd);
                let end = Given::End {
                    withdrawn: host.withdrawn,
                };
                let sent = giving.send(end);
                host.reached(DecoderPoint::EndGiven);
                if sent.is_err() {
                    return;
                }
            }
        });
        Self {
            runs,
            given,
            ending: Arc::default(),
        }
    }
}

/// This decoder run at this point.
fn step_of(run: &DecoderRun, point: DecoderPoint) -> DecoderStep {
    DecoderStep {
        period_start_ms: run.period_start_ms,
        ft8_decoder_run: run.kind.ft8_decoder_run(),
        point,
    }
}

/// Whom a decoder run on the thread gives its messages.
struct Host<'a> {
    run: &'a DecoderRun,
    pace: &'a dyn DecoderPaceSeam,
    giving: &'a Sender<Given>,
    ending: &'a Ending,
    /// A halt point has seen the withdrawal.
    withdrawn: bool,
}

impl Host<'_> {
    fn reached(&self, point: DecoderPoint) {
        self.pace.reached(step_of(self.run, point));
    }
}

impl RunHost for Host<'_> {
    fn give(&mut self, message: RunMessage) {
        // After a restart nobody takes it.
        let _ = self.giving.send(Given::Message(Box::new(message)));
        self.reached(DecoderPoint::MessageGiven);
    }

    fn halts(&mut self) -> bool {
        self.reached(DecoderPoint::HaltPoint);
        self.withdrawn |= self.ending.withdrawn.load(Ordering::SeqCst);
        self.withdrawn || self.ending.time_limit.load(Ordering::SeqCst)
    }
}

/// Use one worker per station so processor count cannot change the order in
/// which the QSO sees the standard decoder's messages.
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
