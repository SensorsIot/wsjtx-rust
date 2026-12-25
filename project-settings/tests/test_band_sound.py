"""project-settings/tools/band_sound.py, the band's end of the TestConnector: the samples arrive the
same and in their order both ways, silence is there where no program is, a block that is lost on the
way ends the sound, and so does an error of the simulator, which is no loss.

Each end finds a loss in what it receives. Here a stand-in of the program on 127.0.0.1 gives the
band wrong blocks; that the program finds wrong blocks of the band is proven in
crates/shack/tests/fakes.rs. The band is two callbacks. No simulator, sound device or numpy.
"""
import array
import contextlib
import importlib.util
import socket
import struct
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("band_sound", ROOT / "project-settings" / "tools" / "band_sound.py")
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)

HANGS = 10


def sound(block):
    """The samples of a block with this number: no two samples of a test are the same, none is 0."""
    return array.array("f", ((block * tool.BLOCK + i + 1) / 2**23 for i in range(tool.BLOCK))).tobytes()


def of_program(number):
    """What the stand-in of the program plays in the block: nothing the band plays."""
    return sound(10_000 + number)


class Program:
    """A stand-in of the program's end."""

    def __init__(self, address):
        host, port = address.split(":")
        self.link = socket.create_connection((host, int(port)), HANGS)

    def takes(self):
        """The time, the number and the samples of the band's next block."""
        block = b""
        while len(block) < tool.BLOCK_BYTES:
            part = self.link.recv(tool.BLOCK_BYTES - len(block))
            if not part:
                raise EOFError
            block += part
        at, number = tool.PLACE.unpack(block[:tool.PLACE.size])
        return at, number, block[tool.PLACE.size + tool.CHECK.size:]

    def answers(self):
        """Takes a block and gives the right one back; the block taken."""
        at, number, heard = self.takes()
        self.link.sendall(tool.packed(at, number, of_program(number)))
        return at, number, heard

    def sees_the_end(self):
        try:
            return self.link.recv(1) == b""
        except ConnectionError:
            return True


class BandSound(unittest.TestCase):
    def setUp(self):
        for name, stands_in in (("empty_block", lambda: array.array("f", tool.SILENCE)),
                                ("frames", lambda given: array.array("f", given))):
            patch = mock.patch.object(tool, name, stands_in)
            patch.start()
            self.addCleanup(patch.stop)
        # What the band played, what it heard and the due time of each block, by the block's number.
        self.played, self.heard, self.due = [], [], []

    def starts(self):
        joined = tool.Joined()
        self.addCleanup(joined.close)

        def plays(out, _frames, timing, _status):
            self.assertEqual(out.tobytes(), tool.SILENCE)
            out[:] = array.array("f", sound(len(self.played)))
            self.played.append(out.tobytes())
            self.due.append(timing.outputBufferDacTime)

        def hears(given, _frames, _timing, _status):
            self.heard.append(given.tobytes())
        joined.InputStream(callback=hears).start()
        joined.OutputStream(callback=plays).start()
        return joined

    def joins(self, joined):
        program = Program(joined.address)
        self.addCleanup(program.link.close)
        return program

    def until(self, what, done):
        ends = time.monotonic() + HANGS
        while not done():
            self.assertLess(time.monotonic(), ends, f"never: {what}")
            time.sleep(0.005)

    # The program's end asserts the same bytes, so the two ends name one form.
    def test_a_block_has_the_form_the_program_reads(self):
        block = tool.packed(1.5, 7, tool.SILENCE)
        self.assertEqual(len(block), 1940)
        self.assertEqual(block[:20].hex(), "000000000000f83f" "0700000000000000" "ecd3bd0a")
        self.assertEqual(tool.unpacked(block, 1.5, 7), tool.SILENCE)

    # What is sent arrives with the same samples in the same order, both ways.
    def test_each_side_hears_the_samples_of_the_other_the_same_and_in_order(self):
        joined = self.starts()
        program = self.joins(joined)
        taken = [program.answers() for _ in range(50)]
        numbers = [number for _, number, _ in taken]
        first, last = numbers[0], numbers[-1]
        self.assertEqual(numbers, list(range(first, first + 50)))
        self.assertEqual([heard for _, _, heard in taken], [sound(n) for n in numbers])
        self.until("the last block heard", lambda: len(self.heard) > last)
        self.assertEqual(self.heard[first:last + 1], [of_program(n) for n in numbers])
        self.assertIsNone(joined.lost)

    # Silence where no program is, and nothing else added; a program that leaves between two
    # blocks is no loss, and another may join.
    def test_the_band_hears_silence_before_a_program_joins_and_after_it_has_left(self):
        joined = self.starts()
        self.until("blocks without a program", lambda: len(self.heard) >= 3)
        given = set()
        for _ in range(2):
            program = self.joins(joined)
            given |= {program.answers()[1] for _ in range(5)}
            program.link.close()
            after = max(given) + 3
            self.until("blocks after the program", lambda after=after: len(self.heard) > after)
        self.assertIsNone(joined.lost)
        self.assertEqual(len(given), 10)
        self.assertGreaterEqual(min(given), 3)
        expected = [of_program(n) if n in given else tool.SILENCE for n in range(max(given) + 4)]
        self.assertEqual(self.heard[:len(expected)], expected)

    # The time of a block follows from its number: an answer that comes late moves no block and
    # leaves none out.
    def test_a_late_answer_moves_the_time_of_no_block(self):
        joined = self.starts()
        program = self.joins(joined)
        taken = [program.answers() for _ in range(5)]
        time.sleep(0.1)
        taken += [program.answers() for _ in range(20)]
        at, first, _ = taken[0]
        for i, (at_i, number, heard) in enumerate(taken):
            self.assertEqual((number, heard), (first + i, sound(first + i)))
            self.assertAlmostEqual(at_i, at + i * 0.01, places=5)
            self.assertAlmostEqual(self.due[number], self.due[first] + i * 0.01, places=5)
        self.assertIsNone(joined.lost)

    def lost_by(self, wrong, reason):
        """After five right blocks the program gives what `wrong` makes of the place of the next:
        the loss is named, and the band hears nothing of it and nothing more."""
        joined = self.starts()
        program = self.joins(joined)
        for _ in range(5):
            program.answers()
        at, number, _ = program.takes()
        program.link.sendall(wrong(at, number))
        self.until("the loss", lambda: joined.lost is not None)
        self.assertRegex(joined.lost, reason)
        self.assertTrue(program.sees_the_end())
        joined.thread.join(HANGS)
        self.assertFalse(joined.thread.is_alive())
        self.assertEqual(len(self.heard), number)
        self.assertEqual(self.heard[-5:], [of_program(n) for n in range(number - 5, number)])

    # The bytes of the next block move up, as they do where a sample is left out on the way.
    def test_a_block_of_the_program_with_one_sample_left_out_is_a_loss(self):
        for left_out in (0, 200, tool.BLOCK - 1):
            with self.subTest(sample=left_out):
                self.heard, self.played, self.due = [], [], []

                def wrong(at, number, cut=tool.BLOCK_BYTES - tool.SOUND_BYTES + 4 * left_out):
                    block = tool.packed(at, number, of_program(number))
                    return block[:cut] + block[cut + 4:] + tool.packed(at + 0.01, number + 1, of_program(number + 1))[:4]
                self.lost_by(wrong, "came changed")

    def test_a_block_of_the_program_with_one_sample_altered_is_a_loss(self):
        def wrong(at, number):
            block = bytearray(tool.packed(at, number, of_program(number)))
            altered = struct.unpack_from("<f", block, 20 + 4 * 200)[0] + 2**-23
            struct.pack_into("<f", block, 20 + 4 * 200, altered)
            return bytes(block)
        self.lost_by(wrong, "came changed")

    def test_two_swapped_blocks_of_the_program_are_a_loss(self):
        def wrong(at, number):
            block, following = (tool.packed(at + i * 0.01, number + i, of_program(number + i)) for i in (0, 1))
            return following + block
        self.lost_by(wrong, r"block \d+ of the program came in place of block \d+")

    # The program ends in the middle of a block, which is no leaving between two blocks.
    def test_a_block_of_the_program_that_ends_before_its_last_sample_is_a_loss(self):
        joined = self.starts()
        program = self.joins(joined)
        at, number, _ = program.takes()
        program.link.sendall(tool.packed(at, number, of_program(number))[:-4])
        program.link.shutdown(socket.SHUT_WR)
        self.until("the loss", lambda: joined.lost is not None)
        self.assertIn("ended after 1936 of 1940 bytes", joined.lost)
        self.assertEqual(len(self.heard), number)

    # A socket that Windows breaks off may drop what it had received, so a stand-in gives the bytes.
    def test_a_connection_broken_off_is_a_loss_only_in_the_middle_of_a_block(self):
        class Broken:
            def __init__(self, *given):
                self.given = list(given)

            def sendall(self, _block):
                pass

            def recv(self, _count):
                if self.given:
                    return self.given.pop(0)
                raise ConnectionResetError
        self.assertIsNone(tool.exchanged(Broken(), 1.5, 7, tool.SILENCE))
        begun = tool.packed(1.5, 7, tool.SILENCE)[:100]
        with self.assertRaisesRegex(tool.Lost, "ended after 100 of 1940 bytes"):
            tool.exchanged(Broken(begun), 1.5, 7, tool.SILENCE)

    def test_a_program_that_gives_no_block_back_is_a_loss(self):
        with mock.patch.object(tool, "ANSWER_SECONDS", 0.2):
            joined = self.starts()
            program = self.joins(joined)
            _, number, _ = program.takes()
            self.until("the loss", lambda: joined.lost is not None)
        self.assertIn(f"gave no block {number}", joined.lost)
        self.assertIsNone(joined.fault)
        self.assertEqual(len(self.heard), number)

    def test_an_error_of_the_simulators_callback_is_a_fault_and_no_loss(self):
        for way in ("in", "out"):
            with self.subTest(way=way):
                self.played, self.heard, self.due = [], [], []
                joined = self.starts()
                program = self.joins(joined)
                program.answers()
                joined.callbacks[way] = mock.Mock(side_effect=RuntimeError("no band"))
                with contextlib.suppress(EOFError, ConnectionError):
                    while True:
                        program.answers()
                joined.thread.join(HANGS)
                self.assertFalse(joined.thread.is_alive())
                self.assertIn("no band", joined.fault)
                self.assertIsNone(joined.lost)


if __name__ == "__main__":
    unittest.main()
