// The BrowserPage's end of the operator link: the one socket, the requests, and the values of the
// socket that is open. No DOM here, so that node runs it alone.

/** What one UI has been given over the open socket. A message is known by its source and its
 * message_number together: the numbers begin anew with each source, and the rows of an earlier
 * source stay shown.
 * @typedef {object} Shown
 * @property {Map<string, unknown>} values each value by its name; a name not in it is not given yet,
 *   null is an absent value
 * @property {Map<string, object>} messages the decoded messages, whole, by
 *   "<source>/<message_number>", each with its ranked_messages: one, or two that differ in
 *   dxpedition_addressee
 * @property {object[]} ranked_lists the RankedLists, oldest first, each with its source; its
 *   ranked_messages stand for those of `messages`, but carry their own rank, result_kind, grey, why
 *   and contest_result, and one that names no other station its decoded_message too
 * @property {object[]} rx_frequency the rows of Rx Frequency, oldest first, each a decoded message
 *   as in `messages` or a sent_message */

/** Opens the socket and keeps it open ('CL-003-04').
 * @param {object} with_
 * @param {() => WebSocket} with_.openSocket
 * @param {(call: () => void, ms: number) => unknown} with_.after
 * @param {(change: {station: string|null, names: string[], item?: object}) => void} with_.changed
 * @param {(connected: boolean) => void} with_.connected
 * @param {(status: {version: string, build: string}) => void} with_.status
 * @returns {{shown(station: string|null): Shown,
 *   spectrum(station: string, detail: "off"|"thin"|"detail"): void, close(): void}} spectrum asks
 *   for the rows of the station of that letter ('CL-006-08'), off until it is called; each new
 *   socket asks again for every station what was last asked for it */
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

/** The radios the operator chooses from: the GET of /shack/radio_list, when the ShackUI opens
 * Settings at radio ('CL-003-08').
 * @param {typeof fetch} fetch
 * @returns {Promise<object[]>} radio_list */
export function getRadioList(fetch) {
  throw new Error("not built");
}

/** Uploads a log file in parts ('CL-003-13'), each a POST to /shack/log_import of one JSON object
 * with v, id (a new UUID of version 4 in lower case) and total_bytes. The first reserves the upload
 * and has no more; each one after it is a part, with start, the bytes before it, and bytes, its 1
 * to 16384 bytes as base64 text. The answers: 201 a new reservation, 200 the same one again, 202 a
 * part that is not the last, each with v, id, total_bytes and taken; the last part 201 with the
 * import_result, or the refusal. An upload whose answer is lost is reserved again with its id and
 * goes on at taken.
 * @param {typeof fetch} fetch
 * @param {Blob} file
 * @param {(taken: number) => void} progress the bytes taken so far
 * @returns {Promise<{taken: boolean, features: object, code?: string, field?: string,
 *   message?: string}>} the answer of the last part, or the first refusal, as giveAct gives it */
export function uploadLogFile(fetch, file, progress) {
  throw new Error("not built");
}
