//! The program's end of the TestConnector that joins the sound of the FT-8 Band Simulator to the
//! assembled program at AudioInputSeam and AudioOutputSeam, over a loopback socket and without a
//! sound device. The other end, project-settings/tools/band_sound.py, keeps the clock and says the
//! form of a block.
//!
//! A block of the band is given to each open input with the age that follows from the block's own
//! time, so that the way over the socket does not move a period. For each block of the band the
//! same span of what the open output was given goes back, with silence where nothing was written
//! in time ('CL-009-08').
//!
//! A block that is not whole, not the next one or changed is a loss, as is the end of the band's
//! sound while the program still has it: `lost` gives the reason, nothing more flows, and the test
//! fails by it.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, AudioInputStream, AudioOutputSeam, AudioOutputState,
    AudioOutputStream, NativeBuffer, NativeFormat, SampleEncoding,
};

use super::gzip::crc32;
use super::program::{INPUT, OUTPUT};

/// The name of the environment variable in which band_simulator.py gives the band's address.
pub const ADDRESS_VARIABLE: &str = "WSJT_RUST_TEST_BAND_SOUND";

pub const FORMAT: NativeFormat = NativeFormat {
    rate_hz: 48_000,
    channels: 1,
    encoding: SampleEncoding::Float32,
};
/// The frames of a block.
pub const BLOCK: usize = 480;
/// The bytes of the time and the number of a block, and of those with their check.
const PLACE_BYTES: usize = 16;
const HEAD_BYTES: usize = PLACE_BYTES + 4;
const FRAME_BYTES: usize = 4;
pub const BLOCK_BYTES: usize = HEAD_BYTES + BLOCK * FRAME_BYTES;
/// A band that gives no block for so long hangs.
const HANGS: Duration = Duration::from_secs(10);

/// A block as it goes over the socket, in either direction.
pub fn packed(at_s: f64, number: u64, sound: &[u8]) -> Vec<u8> {
    let mut block = Vec::with_capacity(BLOCK_BYTES);
    block.extend(at_s.to_le_bytes());
    block.extend(number.to_le_bytes());
    let check = crc32(&[&block, sound].concat());
    block.extend(check.to_le_bytes());
    block.extend(sound);
    block
}

#[derive(Clone)]
struct Block {
    at_s: f64,
    number: u64,
    sound: Arc<[u8]>,
}

/// The time and the number of a block and its sound, where its check fits.
fn unpacked(block: &[u8]) -> Option<Block> {
    let eight = |at: usize| block[at..at + 8].try_into().expect("8 bytes");
    let (head, sound) = block.split_at(HEAD_BYTES);
    let (place, check) = head.split_at(PLACE_BYTES);
    (crc32(&[place, sound].concat()).to_le_bytes() == check).then(|| Block {
        at_s: f64::from_le_bytes(eight(0)),
        number: u64::from_le_bytes(eight(8)),
        sound: sound.into(),
    })
}

/// What an output was given.
#[derive(Default)]
struct Playing {
    unplayed: VecDeque<u8>,
    frames_played: u64,
}

#[derive(Default)]
struct Joined {
    inputs: Vec<Sender<Block>>,
    /// The output opened last, while it is open.
    output: Weak<Mutex<Playing>>,
    lost: Option<String>,
    /// Whether the band gets silence in place of what the output plays.
    silent: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The sound of the band, for both seams of one program. It leaves the band when the last of its
/// clones and streams goes.
#[derive(Clone)]
pub struct BandSound(Arc<Mutex<Joined>>);

impl BandSound {
    /// Joins the band at the address `ADDRESS_VARIABLE` gives.
    pub fn join(address: &str) -> io::Result<BandSound> {
        let link = TcpStream::connect(address)?;
        link.set_nodelay(true)?;
        link.set_read_timeout(Some(HANGS))?;
        link.set_write_timeout(Some(HANGS))?;
        let joined = Arc::new(Mutex::new(Joined::default()));
        let weak = Arc::downgrade(&joined);
        thread::spawn(move || {
            let end = flow(link, &weak);
            if let (Err(lost), Some(joined)) = (end, weak.upgrade()) {
                lock(&joined).lost = Some(lost);
            }
        });
        Ok(BandSound(joined))
    }

    /// Why the sound is lost; none while every block came and went as it should.
    pub fn lost(&self) -> Option<String> {
        lock(&self.0).lost.clone()
    }

    /// From now on nobody on the band hears the program, or hears it again. The output plays on all
    /// the same.
    pub fn is_silent(&self, silent: bool) {
        lock(&self.0).silent = silent;
    }
}

/// Takes each block of the band and gives its answer, until the program has left the sound.
fn flow(mut link: TcpStream, joined: &Weak<Mutex<Joined>>) -> Result<(), String> {
    let mut last: Option<u64> = None;
    let mut bytes = [0; BLOCK_BYTES];
    loop {
        let read = link.read_exact(&mut bytes);
        let Some(joined) = joined.upgrade() else {
            return Ok(());
        };
        read.map_err(|e| format!("no block of the band after {last:?}: {e}"))?;
        let block = unpacked(&bytes)
            .ok_or_else(|| format!("the block of the band after {last:?} came changed"))?;
        if last.is_some_and(|last| block.number != last + 1) {
            let number = block.number;
            return Err(format!("block {number} of the band came after {last:?}"));
        }
        last = Some(block.number);
        let (playing, silent) = {
            let mut joined = lock(&joined);
            joined
                .inputs
                .retain(|input| input.send(block.clone()).is_ok());
            (joined.output.upgrade(), joined.silent)
        };
        let mut sound = playing.map_or_else(|| vec![0; BLOCK * FRAME_BYTES], |p| next_block(&p));
        if silent {
            sound.fill(0);
        }
        link.write_all(&packed(block.at_s, block.number, &sound))
            .map_err(|e| format!("the band took no block {}: {e}", block.number))?;
    }
}

/// The next block of what the output was given, silence where that ends.
fn next_block(playing: &Mutex<Playing>) -> Vec<u8> {
    let mut playing = lock(playing);
    let there = playing.unplayed.len().min(BLOCK * FRAME_BYTES);
    let mut sound: Vec<u8> = playing.unplayed.drain(..there).collect();
    playing.frames_played += (there / FRAME_BYTES) as u64;
    sound.resize(BLOCK * FRAME_BYTES, 0);
    sound
}

struct Input {
    there: bool,
    told: bool,
    blocks: Receiver<Block>,
    /// The number of the first block this opening was given.
    first: Option<u64>,
    /// The band's sound lasts as long as a stream of it.
    _sound: BandSound,
}

impl AudioInputSeam for BandSound {
    fn open(&mut self, audio_endpoint: &str) -> Box<dyn AudioInputStream> {
        let (give, blocks) = mpsc::channel();
        let there = audio_endpoint == INPUT;
        if there {
            lock(&self.0).inputs.push(give);
        }
        Box::new(Input {
            there,
            told: false,
            blocks,
            first: None,
            _sound: self.clone(),
        })
    }
}

impl AudioInputStream for Input {
    fn events(&mut self) -> Vec<AudioInputEvent> {
        let mut events = Vec::new();
        if !self.told {
            self.told = true;
            events.push(match self.there {
                true => AudioInputEvent::Opened(FORMAT),
                false => AudioInputEvent::Missing,
            });
        }
        for block in self.blocks.try_iter() {
            let first = *self.first.get_or_insert(block.number);
            events.push(AudioInputEvent::Buffer(NativeBuffer {
                data: block.sound.to_vec(),
                frames: BLOCK,
                first_frame: (block.number - first) * BLOCK as u64,
                age_ms: Some(age_ms(block.at_s)),
                silent: false,
                discontinuity: false,
                read_late: false,
            }));
        }
        events
    }
}

/// How long ago this time of day was, by the PC's clock.
fn age_ms(at_s: f64) -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now_s = now.expect("the PC's clock is after 1970").as_secs_f64();
    ((now_s - at_s) * 1000.0).max(0.0)
}

struct Output {
    there: bool,
    playing: Arc<Mutex<Playing>>,
    _sound: BandSound,
}

impl AudioOutputSeam for BandSound {
    fn open(&mut self, audio_endpoint: &str, rate_hz: u32) -> Box<dyn AudioOutputStream> {
        assert_eq!(rate_hz, FORMAT.rate_hz, "the rate of the band");
        let playing = Arc::default();
        let there = audio_endpoint == OUTPUT;
        if there {
            lock(&self.0).output = Arc::downgrade(&playing);
        }
        Box::new(Output {
            there,
            playing,
            _sound: self.clone(),
        })
    }
}

impl AudioOutputStream for Output {
    fn state(&mut self) -> AudioOutputState {
        match self.there {
            true => AudioOutputState::Open(FORMAT),
            false => AudioOutputState::Missing,
        }
    }

    fn write(&mut self, data: &[u8]) {
        assert_eq!(data.len() % FRAME_BYTES, 0, "whole frames");
        lock(&self.playing).unplayed.extend(data);
    }

    fn frames_played(&mut self) -> u64 {
        lock(&self.playing).frames_played
    }

    fn drop_unplayed(&mut self) {
        lock(&self.playing).unplayed.clear();
    }

    /// The band takes a block at a time whatever the program does: nothing here can break.
    fn breaks(&mut self) -> u64 {
        0
    }
}
