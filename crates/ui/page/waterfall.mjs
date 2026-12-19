// WstxUI::Waterfall on the page: the rows on a canvas, the free slots and the Rx and Tx strip.
//
// The canvas data-canvas="waterfall" fills its place: 0 Hz at its left edge, 3000 Hz at its right,
// the newest row at its top. Each level is drawn in colour(its index); a gap in GAP_COLOUR, a run of
// rows of a transmit period in TRANSMIT_COLOUR; what no row has reached yet in colour(0). The canvas
// data-canvas="spectrum_line" stands above it while the setting spectrum_line is on.
//
// The functions below the builder have no DOM, so that node runs them alone. A width and a height are
// in CSS pixels, a colour is [red, green, blue], each 0 to 255.

/** Builds the waterfall.
 * @param {HTMLElement} place
 * @param {(name: string, features: object) => Promise<object>} act
 * @returns {{row(row: object): void, show(shown: import("./link.mjs").Shown,
 *   shack: import("./link.mjs").Shown, names: string[]): void}} */
export function buildWaterfall(place, act) {
  throw new Error("not built");
}

/** The grey of a gap, in every theme. */
export const GAP_COLOUR = Object.freeze([96, 96, 96]);

/** The dark red of the band of a transmit run, in every theme. */
export const TRANSMIT_COLOUR = Object.freeze([96, 0, 0]);

/** The settings by which levels become colours.
 * @typedef {object} LevelDisplay
 * @property {number} zero_db
 * @property {number} gain_db
 * @property {boolean} flattened whether the setting flatten was on when the row came; a row keeps it */

/** The colour index of each level of a row, 0 to 255 ('CL-054-02'): 0 at black and below it, 255 at
 * gain_db above black and higher, and between them the share of gain_db in 255ths, rounded to the
 * nearest whole number. Black is the level -zero_db for a flattened row, else 35 - zero_db.
 * @param {Uint8Array} levels
 * @param {LevelDisplay} display
 * @returns {Uint8Array} */
export function colourIndexes(levels, display) {
  throw new Error("not built");
}

/** The colour of a colour index: dark at 0, the strongest at 255, no two indexes alike and none
 * GAP_COLOUR or TRANSMIT_COLOUR.
 * @param {number} index
 * @returns {number[]} */
export function colour(index) {
  throw new Error("not built");
}

/** Where a frequency lies, from the left edge; outside 0 to width for one beyond the scale.
 * @param {number} hz
 * @param {number} width
 * @returns {number} */
export function hzToX(hz, width) {
  throw new Error("not built");
}

/** The frequency at a place, not rounded: the inverse of hzToX. An offset given by a click is it
 * rounded to the nearest whole Hz.
 * @param {number} x
 * @param {number} width
 * @returns {number} */
export function xToHz(x, width) {
  throw new Error("not built");
}

/** The height on the canvas of the slice audio of `ms`: 1000 for a spectrum row, 200 for a detailed
 * one. It grows in proportion to both.
 * @param {number} ms
 * @param {number} speed the setting speed
 * @returns {number} */
export function rowHeight(ms, speed) {
  throw new Error("not built");
}

/** Where the spectrum line lies at a level, from the top of its canvas: `height` at black and below
 * it, 0 at the level 120. Its black is that of colourIndexes.
 * @param {number} level
 * @param {LevelDisplay} display
 * @param {number} height
 * @returns {number} */
export function spectrumLineY(level, display, height) {
  throw new Error("not built");
}
