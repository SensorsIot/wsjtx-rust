// The functions of waterfall.mjs without DOM, run by node's own test runner:
//   node --test crates/ui/tests/modules/
// TC-010-006 ('CL-054-02'): levels to colours, the spectrum line and the time scale; TC-010-008
// ('CL-050-01'): the one frequency scale of 0 to 3000 Hz. Each ExpectedValue follows from the rule of
// the requirement; the levels are chosen so that no share falls on a half.

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  GAP_COLOUR,
  TRANSMIT_COLOUR,
  colour,
  colourIndexes,
  hzToX,
  rowHeight,
  spectrumLineY,
  xToHz,
} from "../../page/waterfall.mjs";
import { DISPLAY_LEVELS } from "../../page/words.mjs";

/** The base display: Zero 0, Gain 50, flatten on. */
const BASE = Object.freeze({ zero_db: 0, gain_db: 50, flattened: true });

/** The index of each level, as an array. */
function indexes(levels, display) {
  return Array.from(colourIndexes(Uint8Array.from(levels), display));
}

/** The black of an unflattened row at Zero 0: displayLevels::referenceDbfs as a level. */
const UNFLATTENED_BLACK = DISPLAY_LEVELS.REFERENCE_DBFS + 120;

/** The two numbers agree but for the rounding of floating point. */
function near(actual, expected, what) {
  assert.ok(Math.abs(actual - expected) < 1e-9, `${what}: ${actual}, not ${expected}`);
}

/** The brightness of a colour, for the order of dark and strong. */
function brightness([red, green, blue]) {
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** The base: black at the level 0, the scale over 50 dB; dark at 0, the strongest at 255, every
 * colour its own and none the gap's or the transmit band's; the spectrum line from black to 120; a
 * row's height in proportion to its time. */
// Proves: TC-010-006-P
test("the base display colours by the share of Gain above the level 0", () => {
  assert.deepEqual(indexes([0, 1, 22, 49, 50, 51, 120], BASE), [0, 5, 112, 250, 255, 255, 255]);

  const seen = new Set();
  for (let index = 0; index <= 255; index++) {
    const c = Array.from(colour(index));
    assert.equal(c.length, 3);
    const key = c.join(",");
    assert.ok(!seen.has(key), `colour ${index} is its own`);
    seen.add(key);
    assert.notDeepEqual(c, Array.from(GAP_COLOUR), `colour ${index} is no gap`);
    assert.notDeepEqual(c, Array.from(TRANSMIT_COLOUR), `colour ${index} is no transmit band`);
  }
  assert.ok(brightness(colour(0)) < brightness(colour(255)), "dark at 0, strongest at 255");

  near(spectrumLineY(0, BASE, 100), 100, "at black, the bottom");
  near(spectrumLineY(120, BASE, 100), 0, "at 120, the top");
  near(spectrumLineY(60, BASE, 100), 50, "halfway between");

  assert.ok(Math.abs(rowHeight(1000, 1) - 5 * rowHeight(200, 1)) < 1e-9, "in proportion to the time");
});

// Proves: TC-010-006-P
// Factor: zero=5
test("a higher Zero lowers black and brightens", () => {
  const zero5 = { ...BASE, zero_db: 5 };
  assert.deepEqual(indexes([1, 22, 44, 45, 46], zero5), [31, 138, 250, 255, 255]);
  assert.ok(indexes([22], zero5)[0] > indexes([22], BASE)[0]);
  near(spectrumLineY(0, zero5, 125), 120, "black at -5, the scale over 125 dB");
});

/** At Gain 10 the scale ends at the level 10: just before it, at it and above it. */
// Proves: TC-010-006-P
// Factor: gain=10
test("Gain 10 spans ten dB above black", () => {
  const gain10 = { ...BASE, gain_db: 10 };
  assert.deepEqual(indexes([0, 2, 8, 10, 12], gain10), [0, 51, 204, 255, 255]);
});

// Proves: TC-010-006-P
// Factor: gain=80
test("a higher Gain gives weaker colours", () => {
  const gain80 = { ...BASE, gain_db: 80 };
  assert.deepEqual(indexes([16, 32, 79, 80, 81], gain80), [51, 102, 252, 255, 255]);
  assert.ok(indexes([32], gain80)[0] < indexes([32], BASE)[0]);
});

// Proves: TC-010-006-P
// Factor: speed=0.5
test("speed 0.5 halves the height of a row", () => {
  assert.equal(DISPLAY_LEVELS.SPEED_STEP, 0.5);
  assert.ok(Math.abs(rowHeight(200, 0.5) - rowHeight(200, 1) / 2) < 1e-9);
  assert.ok(Math.abs(rowHeight(1000, 0.5) - 5 * rowHeight(200, 0.5)) < 1e-9);
});

// Proves: TC-010-006-P
// Factor: speed=2
test("speed 2 doubles the height of a row", () => {
  assert.ok(Math.abs(rowHeight(200, 2) - 2 * rowHeight(200, 1)) < 1e-9);
});

/** A row that came while flatten was off: black at referenceDbfs, the level 35 at Zero 0. */
// Proves: TC-010-006-P
// Factor: flatten=off
test("an unflattened row's black lies at referenceDbfs", () => {
  const off = { ...BASE, flattened: false };
  assert.equal(UNFLATTENED_BLACK, 35);
  assert.deepEqual(indexes([0, 34, 35, 36, 61, 85, 86, 120], off), [0, 0, 0, 5, 133, 255, 255, 255]);
  near(spectrumLineY(35, off, 85), 85, "at black, the bottom");
  near(spectrumLineY(20, off, 85), 85, "below black, the bottom");
  near(spectrumLineY(120, off, 85), 0, "at 120, the top");
  near(spectrumLineY(60, off, 85), 60, "25 dB above black");
});

/** The requirement's own example: black is the level 30 at Zero 5. */
// Proves: TC-010-006-P
// Factor: flatten=off, zero=5
test("an unflattened row's black is the level 30 at Zero 5", () => {
  const off5 = { zero_db: 5, gain_db: 50, flattened: false };
  assert.deepEqual(indexes([29, 30, 31, 52], off5), [0, 0, 5, 112]);
});

/** The scale: 0 Hz at the left edge, 3000 Hz at the right, xToHz its inverse; an offset beyond it
 * lies outside the width. */
// Proves: TC-010-008-P
// Factor: input=beyondScale
test("the one frequency scale runs from 0 to 3000 Hz across the width", () => {
  for (const width of [600, 1000, 1366]) {
    assert.equal(hzToX(0, width), 0);
    assert.equal(hzToX(3000, width), width);
    assert.ok(Math.abs(hzToX(1500, width) - width / 2) < 1e-9);
    assert.ok(Math.abs(xToHz(hzToX(1234, width), width) - 1234) < 1e-9);
    assert.ok(Math.abs(xToHz(width * 0.4, width) - 1200) < 1e-9, "not rounded");
    assert.ok(hzToX(3500, width) > width, "beyond the scale");
  }
});
