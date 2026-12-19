// The BrowserPage's end of the operator link: the one socket, the requests, and the values of the
// socket that is open. No DOM here, so that node runs it alone.

/** What one UI has been given over the open socket.
 * @typedef {object} Shown
 * @property {Map<string, unknown>} values each value by its name; a name not in it is not given yet,
 *   null is an absent value
 * @property {Map<number, object>} messages the decoded messages of the source, by their number, each
 *   with its ranked_messages
 * @property {number} source the source the numbers count in */

/** Opens the socket and keeps it open ('CL-003-04').
 * @param {object} with_
 * @param {() => WebSocket} with_.openSocket
 * @param {(call: () => void, ms: number) => unknown} with_.after
 * @param {(change: {station: string|null, names: string[], item?: object}) => void} with_.changed
 * @param {(connected: boolean) => void} with_.connected
 * @param {(status: {version: string, build: string}) => void} with_.status
 * @returns {{shown(station: string|null): Shown, spectrum(detail: "off"|"thin"|"detail"): void,
 *   close(): void}} */
export function openLink({ openSocket, after, changed, connected, status }) {
  throw new Error("not built");
}

/** Gives an act ('CL-003-08'): the POST of its body, with v added.
 * @param {typeof fetch} fetch
 * @param {string|null} station the letter; null for the ShackUI
 * @param {string} name
 * @param {object} features
 * @returns {Promise<{taken: boolean, features: object, code?: string, field?: string,
 *   message?: string}>} it rejects only where no answer came */
export function giveAct(fetch, station, name, features) {
  throw new Error("not built");
}

/** Uploads a log file in parts ('CL-003-13').
 * @param {typeof fetch} fetch
 * @param {Blob} file
 * @param {(taken: number) => void} progress
 * @returns {Promise<object>} the answer of the last part */
export function uploadLogFile(fetch, file, progress) {
  throw new Error("not built");
}
