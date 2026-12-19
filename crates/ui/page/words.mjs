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

/** The names of the files the exports of Settings give the browser ('CL-227-01'). */
export const EXPORT_FILES = Object.freeze({ ADIF: "wstx_log.adi", CABRILLO: "wstx_cabrillo.log" });

/** WstxUIRequirements::ErrorEntry('CL-037-02'): the entries of the error fields, in the order
 * shown, each with its EntrySeverity and its text; "<…>" stands for what the entry fills in. */
export const ERROR_ENTRIES = Object.freeze({
  link_lost: { severity: "error", text: "No link to the shack · reconnecting" },
  shack_updated: { severity: "warn", text: "Shack updated · reload" },
  emergency_halt: {
    severity: "error",
    text: "Emergency halt · <cause in words> · <what clears it>",
  },
  slice_not_live: { severity: "error", text: "Slice not live · waiting for the radio" },
  radio_not_ready: { severity: "error", text: "Radio not ready · <reasons in words>" },
  tx_refused: { severity: "error", text: "Tx refused · <refusal in words>" },
  shack_time_off: { severity: "error", text: "Shack time <condition in words> · Tx blocked" },
  other_radio_found: {
    severity: "warn",
    text: "Radio found: <model of radioFound> · the settings name <model of radio>",
  },
  alc_high: { severity: "warn", text: "ALC too high · audio drive lowered" },
  po_low: { severity: "warn", text: "Output power low" },
  swr_high: { severity: "warn", text: "SWR high" },
  swr_fault: {
    severity: "error",
    text: "SWR fault · no transmission until a Tune tone runs clean",
  },
  no_log_file: { severity: "warn", text: "No log file · the shack log started empty" },
  log_write_error: {
    severity: "error",
    text: "Log file error · not logged: <stationLetter> <call> <qsoDate> <timeOn>",
  },
  audio_not_ready: { severity: "error", text: "No slice audio · <condition in words>" },
  external_log_failed: {
    severity: "warn",
    text: "External log not reached · <address> · <condition in words>",
  },
  lotw_upload_failed: {
    severity: "warn",
    text:
      "Not uploaded to LoTW · <notSent> QSOs · <cause in words, with the exit code> · " +
      "they go at the next closing",
  },
  settings_directory_missing: {
    severity: "error",
    text: "Settings directory missing · <path> · no change is kept",
  },
  saved_not_usable: {
    severity: "warn",
    text: "Saved data not usable · <parts in words> · first values in use",
  },
  strategy_renamed: {
    severity: "warn",
    text: "Operating strategy <savedName> is now <readName>",
  },
});

/** A literal of an enumeration in words.
 * @param {string} value the name of the value it comes in
 * @param {string} literal
 * @returns {string} */
export function words(value, literal) {
  throw new Error("not built");
}
