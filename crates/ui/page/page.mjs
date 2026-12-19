// The entry of the BrowserPage: it opens the link, places the ShackUI and the StationUIs and gives
// each what the link brings.
//
// How a test finds and works the page, whatever the look:
//   data-ui="shack" | data-ui="station" data-station="<letter>"   a UI
//   data-value="<name>"                 the place that shows a value, by its name on the link
//   data-act="<name>"                   the control that gives an act, by its name on the link
//   data-message="<message_number>"     a row
//   data-stale                          on a UI, while the socket is lost
//   data-overlay="<name>"               an open overlay or question
// data-layout of the body is "wide" or "stacked" (WstxUI::ScreenLayout).

/** Starts the BrowserPage in a document.
 * @param {Document} document
 * @param {Window} window its socket, its requests and its timers
 * @returns {{close(): void}} close ends its socket and its timers */
export function start(document, window) {
  throw new Error("not built");
}
