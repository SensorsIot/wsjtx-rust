//! A test of the output's thread, which alone knows when its AudioEndpoint runs dry: the ModuleAPI
//! opens a real one.

use super::*;

/// What the AudioEndpoint holds, in frames of one byte.
const HOLDS: usize = 100;

/// An AudioEndpoint that plays, at each wait, as many frames as the test says pass in it.
#[derive(Default)]
struct FakeRender {
    held: usize,
    position: u64,
    passes: usize,
}

impl Render for FakeRender {
    fn wait(&mut self, _ms: u32) {
        let played = self.passes.min(self.held);
        self.held -= played;
        self.position += played as u64;
    }

    fn position(&mut self) -> Result<u64, Failed> {
        Ok(self.position)
    }

    fn space(&mut self) -> Result<usize, Failed> {
        Ok(HOLDS - self.held)
    }

    fn holds(&mut self) -> Result<usize, Failed> {
        Ok(self.held)
    }

    fn write(&mut self, frames: usize, data: &[u8]) -> Result<(), Failed> {
        assert_eq!(data.len(), frames, "whole frames");
        self.held += frames;
        assert!(self.held <= HOLDS, "more than it takes");
        Ok(())
    }

    fn stop(&mut self) -> Result<(), Failed> {
        Ok(())
    }

    fn reset(&mut self) -> Result<(), Failed> {
        (self.held, self.position) = (0, 0);
        Ok(())
    }

    fn start(&mut self) -> Result<(), Failed> {
        Ok(())
    }
}

/// The output's thread at this AudioEndpoint, with the stream the radio controller has of it.
struct Thread {
    render: FakeRender,
    pacing: Pacing,
    stream: WindowsOutput,
}

impl Thread {
    /// One round, before which so many frames pass.
    fn round_after(&mut self, passes: usize) {
        self.render.passes = passes;
        let goes_on = self.pacing.round(&mut self.render, &self.stream.0);
        assert!(goes_on.expect("no failure"), "the stream is open");
    }
}

/// The operator reads in the journal that his PC broke the signal. A break nobody counts sends him to
/// look at his cable, and one counted at a halt or at the end of a message looks like a fault of a PC
/// that has none.
// Proves: TC-009-029
#[test]
fn an_output_that_runs_dry_while_samples_wait_counts_one_break_and_a_halt_or_an_end_none() {
    let stream = WindowsOutput(Arc::new(Mutex::new(Playing {
        state: AudioOutputState::Opening,
        waits: VecDeque::new(),
        played: 0,
        drop: false,
        breaks: 0,
        closed: false,
    })));
    let mut thread = Thread {
        render: FakeRender::default(),
        pacing: Pacing::new(1, 10),
        stream,
    };

    thread.round_after(10);
    thread.round_after(10);
    assert_eq!(thread.stream.breaks(), 0, "nothing written yet");

    thread.stream.write(&[1; 5 * HOLDS]);
    thread.round_after(10);
    thread.round_after(HOLDS - 1);
    assert_eq!(thread.stream.breaks(), 0, "late, with a frame left to play");
    thread.round_after(3 * HOLDS);
    assert_eq!(
        thread.stream.breaks(),
        1,
        "later than the output holds: it was silent while samples waited"
    );
    thread.round_after(10);
    thread.round_after(10);
    assert_eq!(thread.stream.breaks(), 1, "the same break counts once");

    thread.stream.drop_unplayed();
    thread.round_after(10);
    thread.stream.write(&[1; 2 * HOLDS]);
    thread.round_after(10);
    thread.round_after(10);
    assert_eq!(
        thread.stream.breaks(),
        1,
        "a halt, and the next start after it"
    );

    for _ in 0..4 {
        thread.round_after(HOLDS / 2);
    }
    assert_eq!(thread.render.held, 0, "played to its end");
    thread.round_after(10);
    assert_eq!(
        thread.stream.breaks(),
        1,
        "a message played to its last sample"
    );
}
