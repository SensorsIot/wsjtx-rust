// WstxUI::Waterfall on the page: the rows on a canvas, the free slots and the Rx and Tx strip.

/** Builds the waterfall.
 * @param {HTMLElement} place
 * @param {(name: string, features: object) => Promise<object>} act
 * @returns {{row(row: object): void, show(shown: import("./link.mjs").Shown,
 *   shack: import("./link.mjs").Shown, names: string[]): void}} */
export function buildWaterfall(place, act) {
  throw new Error("not built");
}

/** The colour index of each bin of a row ('CL-054-02'). No DOM here, so that node runs it alone.
 * @param {Uint8Array} levels
 * @param {{zero_db: number, gain_db: number}} display
 * @returns {Uint8Array} */
export function colourIndexes(levels, display) {
  throw new Error("not built");
}
