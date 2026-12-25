"""The band's end of the TestConnector that joins the sound of the FT-8 Band Simulator to the program
under test over a loopback socket, without a sound device.

Task: carry the sound between the FT-8 Band Simulator and the program under test, and find a loss
Used by: band_simulator.py

The other end is crates/shack/tests/common/band_sound.rs. The form is the same in both directions,
all numbers little-endian: a block is

    f64  the time of its first sample, in seconds since the Unix epoch
    u64  its number, counted from the start of the band
    u32  the CRC-32 of the two fields above and the samples
    480 samples of 48,000 a second, one channel, float32

The band's end keeps the one clock: block i is due 480 * i / 48,000 s after the start. At its time
it goes to the program, which gives a block of the same number and time back: what it plays then,
silence where it has written nothing. So the time of a block never depends on how long the socket
took. Before a program has joined, and after it has left, the band hears silence.

Each end takes a block only whole, in its order and with its CRC-32. Else the sound is lost: the end
that sees it keeps the reason (`Joined.lost`) and closes the socket, and the run fails. Any other
error of the band's end, as one of the simulator itself, ends the sound too and is kept apart
(`Joined.fault`): it says nothing about the program.
"""
import contextlib
import socket
import struct
import threading
import time
import zlib
from types import SimpleNamespace

RATE, BLOCK = 48000, 480
PLACE, CHECK = struct.Struct("<dQ"), struct.Struct("<I")
SOUND_BYTES = BLOCK * 4
BLOCK_BYTES = PLACE.size + CHECK.size + SOUND_BYTES
SILENCE = bytes(SOUND_BYTES)
ANSWER_SECONDS = 10     # a program that gives no block back for so long hangs


class Lost(Exception):
    """A block that did not come whole, in its order and unchanged."""


def packed(at, number, sound):
    """The block as it goes over the socket."""
    place = PLACE.pack(at, number)
    return place + CHECK.pack(zlib.crc32(place + sound)) + sound


def unpacked(block, at, number):
    """The samples of the block that must be the one of this time and number."""
    place, check, sound = block[:PLACE.size], block[PLACE.size:PLACE.size + CHECK.size], block[PLACE.size + CHECK.size:]
    if CHECK.unpack(check)[0] != zlib.crc32(place + sound):
        raise Lost(f"what the program played in block {number} came changed")
    if PLACE.unpack(place) != (at, number):
        raise Lost(f"block {PLACE.unpack(place)[1]} of the program came in place of block {number}")
    return sound


def received(link):
    """The next block of the program; none where it has left between two blocks."""
    got = b""
    while len(got) < BLOCK_BYTES:
        try:
            part = link.recv(BLOCK_BYTES - len(got))
        except ConnectionError:     # broken off, as by a program that was ended
            part = b""
        if not part:
            if got:
                raise Lost(f"a block of the program ended after {len(got)} of {BLOCK_BYTES} bytes")
            return None
        got += part
    return got


def exchanged(link, at, number, sound):
    """What the program plays in the block, for what the band plays in it; none once it has left."""
    try:
        link.sendall(packed(at, number, sound))
        block = received(link)
    except TimeoutError as e:
        raise Lost(f"the program gave no block {number} within {ANSWER_SECONDS} s") from e
    except ConnectionError:
        return None
    return None if block is None else unpacked(block, at, number)


def empty_block():
    """The frames an output stream's callback fills."""
    import numpy as np      # the simulator's Python has it, the one of the tool's tests need not
    return np.zeros((BLOCK, 1), np.float32)


def frames(sound):
    """The frames an input stream's callback gets."""
    import numpy as np
    return np.frombuffer(sound, np.float32)[:, None]


class Joined:
    """What BandRuntime takes in place of the module sounddevice: one input and one output, whose
    streams end at the socket. The clock starts once both streams have."""

    def __init__(self):
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.listener.setblocking(False)
        self.address = f"127.0.0.1:{self.listener.getsockname()[1]}"
        self.callbacks, self.started = {}, set()
        self.stopped, self.thread = threading.Event(), None
        self.lost = self.fault = None

    def query_hostapis(self):
        return [{"name": "Windows WASAPI"}]

    def query_devices(self):
        # The band simulator takes only devices of a virtual cable, which it tells by the name.
        return [{"name": "VB-Audio joined in", "hostapi": 0, "default_samplerate": RATE,
                 "max_input_channels": 1, "max_output_channels": 0},
                {"name": "VB-Audio joined out", "hostapi": 0, "default_samplerate": RATE,
                 "max_input_channels": 0, "max_output_channels": 1}]

    def check_input_settings(self, **_settings):
        pass

    check_output_settings = check_input_settings

    def InputStream(self, **settings):      # noqa: N802 (sounddevice's name)
        return self.stream("in", settings)

    def OutputStream(self, **settings):     # noqa: N802
        return self.stream("out", settings)

    def stream(self, way, settings):
        self.callbacks[way] = settings["callback"]

        def start():
            self.started.add(way)
            if self.started == {"in", "out"} and self.thread is None:
                self.thread = threading.Thread(target=self.run, daemon=True)
                self.thread.start()

        return SimpleNamespace(start=start, abort=self.stopped.set, stop=self.stopped.set, close=lambda: None)

    def run(self):
        link = None
        try:
            start, start_utc, number = time.perf_counter(), time.time(), 0
            while not self.stopped.is_set():
                due = start + number * BLOCK / RATE
                if (wait := due - time.perf_counter()) > 0:
                    time.sleep(wait)
                link = link or self.joining()
                timing = SimpleNamespace(currentTime=time.perf_counter(), outputBufferDacTime=due, inputBufferAdcTime=due)
                out = empty_block()
                self.callbacks["out"](out, BLOCK, timing, None)
                played = SILENCE
                if link:
                    played = exchanged(link, start_utc + number * BLOCK / RATE, number, out.tobytes())
                    if played is None:
                        link.close()
                        link, played = None, SILENCE
                self.callbacks["in"](frames(played), BLOCK, timing, None)
                number += 1
        except Lost as e:           # the thread's end: whoever ran the band reads why
            self.lost = str(e)
        except Exception as e:
            self.fault = repr(e)
        finally:
            if link:
                link.close()

    def joining(self):
        """The socket of a program that has joined since the last block, else none."""
        try:
            link, _ = self.listener.accept()
        except BlockingIOError:
            return None
        link.settimeout(ANSWER_SECONDS)
        link.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        return link

    def close(self):
        """Ends the sound, and waits until its thread has."""
        self.stopped.set()
        if self.thread:
            self.thread.join()
        with contextlib.suppress(OSError):
            self.listener.close()
