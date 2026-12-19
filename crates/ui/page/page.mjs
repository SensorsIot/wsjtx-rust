// The entry of the BrowserPage: it opens the link, places the ShackUI and the StationUIs and gives
// each what the link brings. Importing it starts nothing; main.mjs calls start.
//
// How a test finds and works the page, whatever the look. A name is in snake case as on the link; a
// mark without a value is there or not.
//
// The frame and the parts
//   data-ui="shack" | data-ui="station" data-station="<letter>"   a UI
//   data-part="band_activity | rx_frequency | waterfall | controls"   a part of a StationUI
//   data-value="<name>"                 the place that shows a value, by its name on the link
//   data-stale                          on a UI, while the socket is lost
//   data-layout="wide | stacked"        on the body (WstxUI::ScreenLayout)
//   data-theme="dark | day | night"     on the body, also on that of a detached StationUI
//   data-state="green | red | error"    the fixed colours of CL-010-16, on the period bar, Tune, the
//                                       SWR and the activity's mark; absent while it has none of them
//   data-text="<name>"                  a line of text made of several values: strategy, contest,
//                                       late, header and divider (of a period) in Band Activity;
//                                       heard in Rx Frequency; receive_level, not_ready in the
//                                       waterfall; tx_line (WstxUI::TxLine), auto, message_to_send,
//                                       after_this_qso, logged in the controls; result, the result
//                                       line of each UI
// Rows
//   data-row="received | sent | tx_period | fox_result"   a row and its kind
//   data-source="<source>" data-message="<message_number>"   on a received row: its message; beside
//   data-dxpedition-addressee="first_callsign | second_callsign"   them where the message has two
//   data-column="utc | db | dt | freq | message | dxcc | distance"   a cell (RowColumn)
//   data-highlight="<name>"             on a row or a cell, the Highlight ranking gives it
//   data-period="even | odd"            on Band Activity's rows of one period, under each other
//   data-empty                          the line Band Activity shows in place of rows
// Errors and overlays
//   data-entry="<name>" data-severity="error | warn"   an entry of the error field, by its name in
//                                       ERROR_ENTRIES
//   data-overlay="<name>"               an open overlay or question: settings (the ShackUI's or the
//                                       station's, as the UI it stands in), help, ignored, alerts,
//                                       shack_close, slice_lost with data-station, answer_anyway,
//                                       ignore (the choice on a row), factory_reset, leave_edited
//   data-section="<name>"               a section of Settings (ShackSettingsSection,
//                                       StationSettingsSection)
//   data-setting="<path>"               the control of a setting, by the path a refusal names it with
//                                       (callsign, display_settings.zero_db, udp_targets[2].address)
//   data-refusal="<path>"               the reason of a refusal, at the control of that path
// Controls
//   data-act="<name>"                   the control that gives an act, by its name on the link. Where
//                                       several give one act, data-choice="<value>" tells them apart
//   data-control="<name>"               a control without an act of its own, or one of several that
//                                       give the same: erase, help, settings, tab, detach,
//                                       back_to_tabs, open_window (the last four with data-station),
//                                       ignored, alerts, close; yes, no and cancel in a question;
//                                       rx_offset and tx_offset (the fields), rx_minus, rx_plus,
//                                       tx_minus, tx_plus, tx_equals_rx, rx_equals_tx; zero, gain,
//                                       speed, divider; import_log, export_adif, export_cabrillo,
//                                       refresh_audio, copy, delete, save, factory_reset
// The waterfall (waterfall.mjs says what its canvas shows)
//   data-canvas="waterfall | spectrum_line"   the canvases
//   data-line="rx | tx"                 the Rx and the Tx line over the waterfall, each with its
//                                       bracket
//   data-slot="<lo_hz>-<hi_hz>"         the bar of a free slot
//   data-pointer data-hz="<Hz>" data-level="<level>"   the pointer's read-out; data-level absent
//                                       where no row lies under it

/** What start takes from the browser beside the document and the window; a test gives its own.
 * @typedef {object} Browser
 * @property {(name: string) => void} playSound plays an OperatorAlertSound once, by its name in
 *   snake case; that of a station that calls the shack is old_phone
 * @property {(title: string, body: string) => void} notify shows a notification of the browser
 * @property {(letter: string, place: string|null) => Window|null} openWindow opens the window of a
 *   detached StationUI at its window_place, anywhere at null, or gives null where the browser
 *   refuses. The window has an empty document of this origin: the page builds the StationUI in its
 *   body, so that it is found there by the same names, and feeds it over its own one socket
 * @property {() => void} reload loads the BrowserPage again
 * @property {(name: string, text: string) => void} saveFile gives a file to the browser as a
 *   download, by its name in EXPORT_FILES */

/** The key in the sessionStorage of the window under which the page keeps the build it has last
 * loaded itself again for, the one station.status gave ('CL-051-02'). For that build it never does it
 * again by itself. */
export const RELOADED_BUILD_KEY = "wstx.reloaded_build";

/** How long the place of a detached window stays the same, in ms, until its move or resize has ended
 * ('CL-010-30'). The page reads screenX, screenY, innerWidth and innerHeight of the window by a
 * timer, since no event tells of a move, and gives window_place as the features window.open takes:
 * "left=<x>,top=<y>,width=<w>,height=<h>". */
export const WINDOW_STILL_MS = 500;

/** The browser's own sounds, notifications, windows, reload and downloads.
 * @param {Document} document
 * @param {Window} window
 * @returns {Browser} */
export function browserOf(document, window) {
  throw new Error("not built");
}

/** Starts the BrowserPage in a document.
 * @param {Document} document its visibilityState says whether the page is hidden
 * @param {Window} window its socket, its requests, its timers and its sessionStorage
 * @param {Browser} browser
 * @returns {{close(): void}} close ends its socket and its timers and closes its windows */
export function start(document, window, browser) {
  throw new Error("not built");
}
