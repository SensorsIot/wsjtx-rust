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

/** The version of the messages of the link (WsjtRustShack::SocketProtocol). */
const VERSION = 1;

/** The subprotocol the socket offers (WsjtRustShack::SocketProtocol). */
export const SUBPROTOCOL = "wsjt-rust.v1";

/** The wait before a new socket, in ms: short at first, since a new start of the program takes a
 * moment, then longer, and never given up. */
const RETRY_MS = Object.freeze([500, 1000, 2000, 5000]);

/** How long the open socket may bring no whole message, and an attempt no station.status, in ms
 * (WsjtRustShack::SocketProtocol::silentMs). */
export const SILENT_MS = 15000;

/** The bytes of a part of a log file (WsjtRustShack::LinkLimits::uploadChunkBytes). */
const UPLOAD_CHUNK_BYTES = 16384;

/** How often in a row an upload is reserved again whose answer was lost. */
const UPLOAD_ATTEMPTS = 5;

/** The half of the shortest period, FT4's, in ms: RankedLists of different OperatingModes and
 * parities differ in the remainder of their start by four of these. */
const PARITY_STEP_MS = 7500;

/** How long the decoded messages of earlier periods are kept beside those a row shows, in ms. */
const MESSAGES_KEPT_MS = 60000;

/** @returns {Shown} */
function nothingShown() {
  return { values: new Map(), messages: new Map(), ranked_lists: [], rx_frequency: [] };
}

/** The key of a decoded message in Shown.messages. */
export function messageKey(source, number) {
  return `${source}/${number}`;
}

/** Opens the socket and keeps it open ('CL-003-04').
 * @param {object} with_
 * @param {() => WebSocket} with_.openSocket
 * @param {(call: () => void, ms: number) => () => void} with_.after calls once after the time; what
 *   it returns cancels the call
 * @param {(change: {station: string|null, names: string[], item?: object}) => void} with_.changed
 * @param {(connected: boolean) => void} with_.connected
 * @param {(status: {version: string, build: string}) => void} with_.status
 * @returns {{shown(station: string|null): Shown,
 *   spectrum(station: string, detail: "off"|"thin"|"detail"): void, close(): void}} spectrum asks
 *   for the rows of the station of that letter ('CL-006-08'), off until it is called; each new
 *   socket asks again for every station what was last asked for it */
export function openLink({ openSocket, after, changed, connected, status }) {
  let uis = new Map();
  /** What the new socket has given before its values.whole; null once they are shown. */
  let opening = null;
  /** The station.status of the open socket has come. */
  let isConnected = false;
  let saidLost = false;
  let closed = false;
  let socket = null;
  let attempts = 0;
  /** Cancels the link's one timer: the silence of `socket`, or without one the wait before the next. */
  let cancelTimer = () => {};
  let nextId = 0;
  const details = new Map();

  function uiOf(all, station) {
    let ui = all.get(station);
    if (!ui) {
      ui = nothingShown();
      all.set(station, ui);
    }
    return ui;
  }

  function ask(station, detail) {
    socket.send(JSON.stringify({ v: VERSION, type: `spectrum.${detail}`, id: nextId, station }));
    nextId += 1;
  }

  function take(message) {
    const station = typeof message.station === "string" ? message.station : null;
    const into = opening ?? uis;
    switch (message.type) {
      case "station.status":
        attempts = 0;
        isConnected = true;
        awaitMessage();
        saidLost = false;
        opening = new Map();
        status({ version: String(message.version), build: String(message.build) });
        connected(true);
        for (const [letter, detail] of details) ask(letter, detail);
        break;
      case "values": {
        const names = takeValues(uiOf(into, station), message.values);
        if (!opening && names.length > 0) changed({ station, names });
        break;
      }
      case "item": {
        if (station === null || message.item === null || typeof message.item !== "object") break;
        takeItem(uiOf(into, station), message.name, message.item);
        if (!opening) changed({ station, names: [message.name], item: message.item });
        break;
      }
      case "values.whole": {
        if (!opening) break;
        const before = uis;
        uis = opening;
        opening = null;
        for (const letter of before.keys()) uiOf(uis, letter);
        uiOf(uis, null);
        // The ShackUI first: the stations read the settings there.
        const letters = [...uis.keys()].sort((a, b) => (a ?? "").localeCompare(b ?? ""));
        for (const letter of letters) {
          const ui = uis.get(letter);
          const names = [...ui.values.keys()];
          if (ui.messages.size > 0) names.push("ranked_message");
          if (ui.ranked_lists.length > 0) names.push("ranked_list");
          if (ui.rx_frequency.length > 0) names.push("decoded_message", "sent_message");
          changed({ station: letter, names });
        }
        break;
      }
      case "station.tick": {
        if (Number.isFinite(message.current_time_ms)) {
          uiOf(into, null).values.set("current_time_ms", message.current_time_ms);
          if (!opening) changed({ station: null, names: ["current_time_ms"] });
        }
        for (const [letter, gone] of byLetter(message.period_gone_pct)) {
          uiOf(into, letter).values.set("period_gone_pct", gone);
          if (!opening) changed({ station: letter, names: ["period_gone_pct"] });
        }
        break;
      }
      default:
        // heartbeat, spectrum.subscription, refusal: nothing a UI shows.
        break;
    }
  }

  /** Begins the time `socket` may be silent anew. */
  function awaitMessage() {
    cancelTimer();
    const silent = socket;
    cancelTimer = after(() => {
      // Lost first: whatever its closing brings then comes from a socket that is no longer the one.
      lost(silent);
      silent.close();
    }, SILENT_MS);
  }

  function lost(of) {
    if (of !== socket || closed) return;
    cancelTimer();
    socket = null;
    isConnected = false;
    opening = null;
    if (!saidLost) {
      saidLost = true;
      connected(false);
    }
    const wait = RETRY_MS[Math.min(attempts, RETRY_MS.length - 1)];
    attempts += 1;
    cancelTimer = after(attempt, wait);
  }

  function attempt() {
    if (closed || socket) return;
    let opened;
    try {
      opened = openSocket();
    } catch {
      socket = undefined;
      lost(undefined);
      return;
    }
    socket = opened;
    listen(opened, "message", (event) => {
      if (opened !== socket) return;
      // Until station.status the time runs from the beginning of the attempt.
      if (isConnected) awaitMessage();
      const message = objectOf(event.data);
      if (message && message.v === VERSION) take(message);
    });
    listen(opened, "close", () => lost(opened));
    awaitMessage();
  }

  attempt();
  return {
    shown: (station) => uiOf(uis, station),
    spectrum(station, detail) {
      if (details.get(station) === detail) return;
      if (!details.has(station) && detail === "off") return;
      details.set(station, detail);
      if (isConnected) ask(station, detail);
    },
    close() {
      closed = true;
      cancelTimer();
      const open = socket;
      socket = null;
      open?.close();
    },
  };
}

function listen(target, type, listener) {
  if (typeof target.addEventListener === "function") target.addEventListener(type, listener);
  else target[`on${type}`] = listener;
}

/** The object a text is, else null. */
function objectOf(text) {
  try {
    const value = JSON.parse(text);
    return value !== null && typeof value === "object" && !Array.isArray(value) ? value : null;
  } catch {
    return null;
  }
}

/** The pairs of letter and number of station.tick: an object by letter, or a list of pairs. */
function byLetter(given) {
  if (Array.isArray(given)) {
    return given.map((one) => (Array.isArray(one) ? one : [one.station, one.period_gone_pct]));
  }
  return given !== null && typeof given === "object" ? Object.entries(given) : [];
}

function takeValues(ui, values) {
  if (values === null || typeof values !== "object") return [];
  const names = Object.keys(values);
  for (const name of names) ui.values.set(name, values[name]);
  return names;
}

function takeItem(ui, name, item) {
  switch (name) {
    case "decoded_message":
      ui.rx_frequency.push(keepMessage(ui, item.source, item));
      break;
    case "sent_message":
      ui.rx_frequency.push(item);
      break;
    case "ranked_message": {
      const { decoded_message: decoded, source, ...facts } = item;
      if (!decoded) break;
      const ranked = keepMessage(ui, source, decoded).ranked_messages;
      const same = (one) => one.dxpedition_addressee === facts.dxpedition_addressee;
      const at = ranked.findIndex(same);
      if (at < 0) ranked.push(facts);
      else ranked[at] = facts;
      break;
    }
    case "ranked_list":
      takeRankedList(ui, item);
      break;
    default:
      // A row of the spectrum and a QSOKept go to the UI as they come and are not kept.
      break;
  }
}

/** Keeps a decoded message as one object, whichever item brings it first. */
function keepMessage(ui, source, decoded) {
  const key = messageKey(source, decoded.message_number);
  const known = ui.messages.get(key);
  if (known) return known;
  const message = { ...decoded, source, ranked_messages: [] };
  ui.messages.set(key, message);
  return message;
}

function takeRankedList(ui, list) {
  const start = list.period_decoded?.period_start_ms;
  if (!Number.isFinite(start) || !Array.isArray(list.ranked_messages)) return;
  for (const ranked of list.ranked_messages) {
    if (ranked.decoded_message) keepMessage(ui, list.source, ranked.decoded_message);
  }
  // Ranking gives a RankedList again when a worked set changes, and without its messages once their
  // source has ended: the period then stays as it stands.
  const isEmpty = list.ranked_messages.length === 0;
  const again = ui.ranked_lists.find(
    (one) => one.period_decoded.period_start_ms === start && (one.source === list.source || isEmpty),
  );
  if (again) {
    const { ranked_messages, source, ...facts } = list;
    Object.assign(again, facts);
    if (!isEmpty) again.ranked_messages = ranked_messages;
    return;
  }
  ui.ranked_lists.push(list);
  const alike = (one) =>
    (one.period_decoded.period_start_ms - start) % (4 * PARITY_STEP_MS) === 0;
  const older = ui.ranked_lists.filter(alike);
  if (older.length > 2) ui.ranked_lists.splice(ui.ranked_lists.indexOf(older[0]), 1);
  forget(ui, start);
}

/** Drops the decoded messages no list, no row and no recent period shows. */
function forget(ui, start) {
  const shown = new Set(ui.rx_frequency);
  for (const list of ui.ranked_lists) {
    for (const ranked of list.ranked_messages) {
      shown.add(ui.messages.get(messageKey(list.source, ranked.message_number)));
    }
  }
  for (const [key, message] of ui.messages) {
    const isRecent = Math.abs(message.period_start_ms - start) <= MESSAGES_KEPT_MS;
    if (!isRecent && !shown.has(message)) ui.messages.delete(key);
  }
}

/** The answer of a request in the form of giveAct. */
async function answerOf(response) {
  const body = objectOf(await response.text()) ?? {};
  const { v, code, field, message, ...features } = body;
  if (response.ok) return { taken: true, features: withoutVersion(body) };
  return {
    taken: false,
    features,
    code: code ?? `http${response.status}`,
    field,
    message: message ?? `The shack refused the request (${response.status}). Load the page again.`,
  };
}

function withoutVersion({ v, ...features }) {
  return features;
}

async function post(fetch, path, features) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ v: VERSION, ...features }),
  });
  return answerOf(response);
}

/** Gives an act ('CL-003-08'): the POST of its body, with v added.
 * @param {typeof fetch} fetch
 * @param {string|null} station the letter; null for the ShackUI
 * @param {string} name
 * @param {object} features
 * @returns {Promise<{taken: boolean, features: object, code?: string, field?: string,
 *   message?: string}>} it rejects only where no answer came */
export function giveAct(fetch, station, name, features) {
  const path = station === null ? `/shack/${name}` : `/stations/${station}/${name}`;
  return post(fetch, path, features);
}

/** The radios the operator chooses from: the GET of /shack/radio_list, when the ShackUI opens
 * Settings at radio ('CL-003-08').
 * @param {typeof fetch} fetch
 * @returns {Promise<object[]>} radio_list */
export async function getRadioList(fetch) {
  const answer = await answerOf(await fetch("/shack/radio_list"));
  if (!answer.taken) throw new Error(answer.message);
  return Array.isArray(answer.features.radio_list) ? answer.features.radio_list : [];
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
export async function uploadLogFile(fetch, file, progress) {
  const upload = { id: newUuid(), total_bytes: file.size };
  /** The bytes taken; null while the upload is to be reserved, at first and after a lost answer. */
  let start = null;
  let lost = 0;
  for (;;) {
    let answer;
    try {
      if (start === null) {
        answer = await post(fetch, "/shack/log_import", upload);
      } else {
        const part = await file.slice(start, start + UPLOAD_CHUNK_BYTES).arrayBuffer();
        const bytes = base64(new Uint8Array(part));
        answer = await post(fetch, "/shack/log_import", { ...upload, start, bytes });
      }
    } catch (error) {
      lost += 1;
      if (lost >= UPLOAD_ATTEMPTS) throw error;
      start = null;
      continue;
    }
    const taken = answer.features.taken;
    // The answer of the last part is the import's result and counts no bytes.
    if (!answer.taken || !Number.isInteger(taken)) return answer;
    if (taken > (start ?? -1)) lost = 0;
    start = taken;
    progress(taken);
  }
}

/** A UUID of version 4. crypto.randomUUID is there only where the page is of a secure origin, which
 * the shack's address on the network is not. */
function newUuid() {
  const bytes = globalThis.crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)]
    .join("-");
}

function base64(bytes) {
  return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
}
