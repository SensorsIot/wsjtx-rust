// WstxUI::StationUI on the page: BandActivity, RxFrequency and Controls, with the Waterfall of
// waterfall.mjs.

/** Builds a StationUI. It reads the settings from the ShackUI's values: they cross the link once.
 * @param {HTMLElement} place
 * @param {string} letter
 * @param {(name: string, features: object) => Promise<object>} act
 * @returns {{show(shown: import("./link.mjs").Shown, shack: import("./link.mjs").Shown,
 *   names: string[]): void, stale(stale: boolean): void}} */
export function buildStationUI(place, letter, act) {
  throw new Error("not built");
}
