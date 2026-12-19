// The values of WstxUI that only the page reads, named after their features, and the words of each
// value. No DOM here, so that node runs it alone.

/** WstxUI::ScreenLayout, in CSS pixels. */
export const SCREEN_LAYOUT = Object.freeze({
  MIN_WIDTH_PX: 1366,
  MIN_HEIGHT_PX: 768,
  PHONE_WIDTH_PX: 360,
});

/** WstxUI::TxLine. */
export const TX_LINE = Object.freeze({
  on: "Tx on",
  on_auto: "Tx on · Auto",
  off: "Tx off",
  halted: "Tx off · halted · <cause>",
  slice_not_live: "Tx off · slice not live",
});

/** WstxUI::MessageLines. */
export const MESSAGE_LINES = Object.freeze({ LOGGED_SECONDS: 8 });

/** WstxUI::FreeSlotMarks, in CSS pixels. */
export const FREE_SLOT_MARKS = Object.freeze({ BAR_HEIGHT_PX: 8 });

/** WstxUI::DisplayLevels. */
export const DISPLAY_LEVELS = Object.freeze({ REFERENCE_DBFS: -85, SPEED_STEP: 0.5 });

/** WstxUI::RxTxStrip, in Hz. */
export const RX_TX_STRIP = Object.freeze({ STEP_HZ: 1, SHIFT_STEP_HZ: 10 });

/** A literal of an enumeration in words.
 * @param {string} value the name of the value it comes in
 * @param {string} literal
 * @returns {string} */
export function words(value, literal) {
  throw new Error("not built");
}
