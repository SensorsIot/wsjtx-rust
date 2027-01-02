// The BrowserPage's end of the operator link: the one socket, the requests, and the values of the
// socket that is open. No DOM here, so that node runs it alone.

/** What one UI has been given over the open socket. A message is known by its source and its
 * message_number together: the numbers begin anew with each source, and the rows of an earlier
 * source stay shown.
 * @typedef {object} Shown
 * @property {Map<string, unknown>} values each value by its name; a name not in it is not given yet,
 *   null is an absent value
 * @property {Map<string, number>} came when each value came, on the clock of `now`
 * @property {Map<string, number>} turns a number for each value that is another each time its owner
 *   gives it, also where the value is the same
 * @property {number|null} lost_at when the socket was lost whose values these are; null while it is
 *   open
 * @property {Set<string>} stale the values of the open tab of Settings that were given for an earlier
 *   opening of it and wait for its answer
 * @property {Map<string, object>} messages the decoded messages, whole, by
 *   "<source>/<message_number>", each with its ranked_messages: one, or two that differ in
 *   dxpedition_addressee
 * @property {object[]} ranked_lists the RankedLists, the latest last, each with its source; its
 *   ranked_messages stand for those of `messages`, but carry their own ranking_class, rank,
 *   result_kind, grey, why and contest_result, and one of another period or source than the list all its
 *   facts and its own source; hidden is true in one of a period that a change of the band or
 *   OperatingMode has hidden, which then stands alone, else absent
 * @property {object[]} rx_frequency the rows of Rx Frequency, oldest first, each a decoded message
 *   as in `messages` or a sent_message; another array from each rx_frequency_emptied on */

/** The version of the messages of the link (WsjtRustShack::SocketProtocol). */
const VERSION = 1;

/** The subprotocol the socket offers (WsjtRustShack::SocketProtocol). */
export const SUBPROTOCOL = "wsjt-rust.v1";

/** The wait before a new socket, in ms: short at first, since a new start of the program takes a
 * moment, then longer, and never given up. */
const RETRY_MS = Object.freeze([500, 1000, 2000, 5000]);

/** How long the open socket may bring no whole message, and an attempt no station.status, in ms
 * (WsjtRustShack::SocketProtocol::silentMs). */
const SILENT_MS = 15000;

/** The bytes of a part of a log file (WsjtRustShack::LinkLimits::uploadChunkBytes). */
const UPLOAD_CHUNK_BYTES = 16384;

/** How often in a row an upload is reserved again whose answer was lost. */
const UPLOAD_ATTEMPTS = 5;

/** How long the decoded messages of earlier periods are kept beside those a row shows, in ms. */
const MESSAGES_KEPT_MS = 60000;

/** @returns {Shown} */
function nothingShown() {
  return {
    values: new Map(),
    came: new Map(),
    turns: new Map(),
    lost_at: null,
    stale: new Set(),
    messages: new Map(),
    ranked_lists: [],
    rx_frequency: [],
  };
}

/** The ms that have passed since a value came; a value whose socket is lost stands still
 * ('CL-010-16').
 * @param {Shown} shown
 * @param {string} name
 * @param {number} now */
export function passedSince(shown, name, now) {
  return Math.max(0, (shown.lost_at ?? now) - (shown.came.get(name) ?? now));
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
 * @param {() => number} with_.now the time that passes, in ms
 * @param {(change: {ownStation: string|null, names: string[], item?: object}) => void}
 *   with_.changed
 * @param {(ownStation: string) => void} with_.ended the OwnStation of that letter has ended, and
 *   nothing of it is kept; one that comes later under the letter begins empty
 * @param {(connected: boolean) => void} with_.connected true once the whole opening has come, before
 *   its values are given to `changed`; false when the socket is lost
 * @param {(status: {version: string, build: string}) => void} with_.opened the whole opening has
 *   come and its values have been given
 * @returns {{shown(ownStation: string|null): Shown,
 *   spectrum(ownStation: string, detail: "off"|"thin"|"detail"): void,
 *   settings(section: string|null): void, close(): void}} spectrum asks for the rows of the
 *   OwnStation of that letter ('CL-006-08'), off until it is called; settings asks for the values
 *   of a tab of Settings by its section, in place of those of the one before, and closes it at null
 *   ('CL-003-08'). Each new socket asks again what was last asked */
export function openLink({ openSocket, after, now, changed, ended, connected, opened }) {
  let uis = new Map();
  /** What the new socket has given before its values.whole; null once they are shown. */
  let opening = null;
  /** The station.status of `socket`; null until it has come. */
  let status = null;
  /** The whole opening of the open socket has come. */
  let isConnected = false;
  let saidLost = false;
  let closed = false;
  let socket = null;
  let attempts = 0;
  /** Cancels the link's one timer: the silence of `socket`, or without one the wait before the next. */
  let cancelTimer = () => {};
  let nextId = 0;
  /** The rows last asked for, by the letter of the OwnStation. */
  const details = new Map();
  /** The letters of the OwnStations this socket has given something of and has not said ended. */
  const there = new Set();
  /** The open tab of Settings, and the id under which it was asked for last. */
  let tab = null;
  let tabId = null;
  /** The names of the values given with each tab on this socket. */
  let ofTabs = new Map();
  /** How many values have been given, over all sockets. */
  let turns = 0;

  function uiOf(all, ownStation) {
    let ui = all.get(ownStation);
    if (!ui) {
      ui = nothingShown();
      all.set(ownStation, ui);
    }
    return ui;
  }

  function ask(type, of = {}) {
    const id = nextId;
    nextId += 1;
    socket.send(JSON.stringify({ v: VERSION, type, id, ...of }));
    return id;
  }

  const askRows = (ownStation, detail) => ask(`spectrum.${detail}`, { station: ownStation });
  const askTab = () => {
    tabId = ask(`settings.${tab ?? "off"}`);
  };

  /** Something of the OwnStation has come. The socket gives no row of an OwnStation that begins:
   * what was asked for before counts for the one that had the letter then, or was refused without
   * one. */
  function comes(letter) {
    if (letter === null || there.has(letter)) return;
    there.add(letter);
    const detail = details.get(letter) ?? "off";
    if (detail !== "off") askRows(letter, detail);
  }

  /** Takes the values of the tab that is open now; an answer for a tab left meanwhile is none. */
  function takeTab({ id, section, values }) {
    if (id !== tabId || section !== tab) return;
    const ui = uiOf(uis, null);
    const before = ofTabs.get(section) ?? [];
    for (const name of before) ui.values.delete(name);
    ui.stale.clear();
    const names = takeValues(ui, values);
    ofTabs.set(section, names);
    changed({ ownStation: null, names: [...new Set([...before, ...names])] });
  }

  /** Shows the values of the new socket in place of all before, but for those of the open tab. */
  function takeOpening() {
    const before = uis;
    uis = opening;
    opening = null;
    const given = [...uis.keys()];
    for (const letter of before.keys()) uiOf(uis, letter);
    const shack = uiOf(uis, null);
    const kept = before.get(null);
    const ofTab = tab === null ? [] : (ofTabs.get(tab) ?? []);
    for (const name of ofTab) {
      if (!kept?.values.has(name) || shack.values.has(name)) continue;
      shack.values.set(name, kept.values.get(name));
      shack.turns.set(name, kept.turns.get(name));
      shack.stale.add(name);
    }
    ofTabs = new Map(ofTab.length > 0 ? [[tab, ofTab]] : []);
    isConnected = true;
    saidLost = false;
    connected(true);
    there.clear();
    given.forEach(comes);
    if (tab !== null) askTab();
    // The ShackUI first: the OwnStations read the settings there.
    const letters = [...uis.keys()].sort((a, b) => (a ?? "").localeCompare(b ?? ""));
    for (const letter of letters) {
      const ui = uis.get(letter);
      const names = [...ui.values.keys()];
      if (ui.messages.size > 0) names.push("ranked_message");
      if (ui.ranked_lists.length > 0) names.push("ranked_list");
      if (ui.rx_frequency.length > 0) names.push("decoded_message", "sent_message");
      changed({ ownStation: letter, names });
    }
    opened(status);
  }

  /** Sets a value that goes apart from `values`. */
  function set(ui, name, value) {
    ui.values.set(name, value);
    ui.came.set(name, now());
    turns += 1;
    ui.turns.set(name, turns);
  }

  function takeValues(ui, values) {
    if (values === null || typeof values !== "object") return [];
    const names = Object.keys(values);
    for (const name of names) set(ui, name, values[name]);
    return names;
  }

  function take(message) {
    const ownStation = typeof message.station === "string" ? message.station : null;
    const into = opening ?? uis;
    switch (message.type) {
      case "station.status":
        attempts = 0;
        opening = new Map();
        status = { version: String(message.version), build: String(message.build) };
        awaitMessage();
        break;
      case "values": {
        const names = takeValues(uiOf(into, ownStation), message.values);
        if (opening) break;
        comes(ownStation);
        if (names.length > 0) changed({ ownStation, names });
        break;
      }
      case "item": {
        if (ownStation === null || message.item === null || typeof message.item !== "object") break;
        takeItem(uiOf(into, ownStation), message.name, message.item);
        if (opening) break;
        comes(ownStation);
        changed({ ownStation, names: [message.name], item: message.item });
        break;
      }
      case "station.ended":
        if (ownStation === null) break;
        into.delete(ownStation);
        if (opening) break;
        there.delete(ownStation);
        ended(ownStation);
        break;
      case "values.whole":
        if (opening) takeOpening();
        break;
      case "settings.subscription":
        if (!opening) takeTab(message);
        break;
      case "station.tick": {
        if (Number.isFinite(message.current_time_ms)) {
          set(uiOf(into, null), "current_time_ms", message.current_time_ms);
          if (!opening) changed({ ownStation: null, names: ["current_time_ms"] });
        }
        for (const [letter, gone] of byLetter(message.period_gone_pct)) {
          set(uiOf(into, letter), "period_gone_pct", gone);
          if (!opening) changed({ ownStation: letter, names: ["period_gone_pct"] });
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
      // Lost first: its own close event, also one fired at once, then finds another socket or none.
      lost(silent);
      silent.close();
    }, SILENT_MS);
  }

  function lost(of) {
    if (of !== socket || closed) return;
    cancelTimer();
    socket = null;
    status = null;
    isConnected = false;
    opening = null;
    if (!saidLost) {
      saidLost = true;
      for (const ui of uis.values()) ui.lost_at = now();
      connected(false);
    }
    const wait = RETRY_MS[Math.min(attempts, RETRY_MS.length - 1)];
    attempts += 1;
    cancelTimer = after(attempt, wait);
  }

  function attempt() {
    if (closed || socket) return;
    let next;
    try {
      next = openSocket();
    } catch {
      socket = undefined;
      lost(undefined);
      return;
    }
    socket = next;
    listen(next, "message", (event) => {
      if (next !== socket) return;
      // Until station.status the time runs from the beginning of the attempt.
      if (status !== null) awaitMessage();
      const message = objectOf(event.data);
      if (message && message.v === VERSION) take(message);
    });
    listen(next, "close", () => lost(next));
    awaitMessage();
  }

  attempt();
  return {
    shown: (ownStation) => uiOf(uis, ownStation),
    spectrum(ownStation, detail) {
      if (details.get(ownStation) === detail) return;
      if (!details.has(ownStation) && detail === "off") return;
      details.set(ownStation, detail);
      if (isConnected && there.has(ownStation)) askRows(ownStation, detail);
    },
    settings(section) {
      tab = section;
      const shack = uiOf(uis, null);
      shack.stale = new Set(section === null ? [] : ofTabs.get(section));
      if (isConnected) askTab();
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

function takeItem(ui, name, item) {
  switch (name) {
    case "decoded_message":
      ui.rx_frequency.push(keepMessage(ui, item.source, item));
      break;
    case "sent_message":
      ui.rx_frequency.push(item);
      break;
    case "rx_frequency_emptied":
      ui.rx_frequency = [];
      break;
    case "ranked_message": {
      const { decoded_message: decoded, source, ...facts } = item;
      if (!decoded) break;
      const ranked = keepMessage(ui, source, decoded).ranked_messages;
      const at = placeOfSame(ranked, facts);
      if (at < 0) ranked.push(facts);
      else ranked[at] = facts;
      break;
    }
    case "ranked_list":
      takeRankedList(ui, item);
      break;
    default:
      // A row of the spectrum, a QSOKept and a QSOInLogAlready go to the UI as they come and are not kept.
      break;
  }
}

/** The place among the RankedMessages of a decoded message of the one for the same addressee; -1 for
 * none. */
function placeOfSame(ranked, { dxpedition_addressee: addressee }) {
  return ranked.findIndex((one) => one.dxpedition_addressee === addressee);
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

/** Takes the decoded message out of a RankedMessage of a list that has it whole: a caller waits longer
 * than the page keeps what no row shows. */
function takeListed(ui, listed) {
  const { decoded_message: decoded, ...ranked } = listed;
  if (!decoded) return listed;
  const { source, rank, result_kind, why, contest_result, ...facts } = ranked;
  const known = keepMessage(ui, source, decoded).ranked_messages;
  if (placeOfSame(known, facts) < 0) known.push(facts);
  return { ...ranked, message_number: decoded.message_number };
}

function takeRankedList(ui, given) {
  const start = given.period_decoded?.period_start_ms;
  if (!Number.isFinite(start) || !Array.isArray(given.ranked_messages)) return;
  const list = { ...given, ranked_messages: given.ranked_messages.map((one) => takeListed(ui, one)) };
  if (list.hidden) {
    // Its period is hidden and every one before it: Band Activity begins empty.
    ui.ranked_lists = [list];
    return;
  }
  ui.ranked_lists = ui.ranked_lists.filter((one) => !one.hidden);
  // Ranking gives a RankedList again when a worked set or the highlights change, and after a change
  // of a worked set without its messages once their source has ended: the period then stays as it
  // stands.
  const isEmpty = list.ranked_messages.length === 0;
  const again = listedPeriod(ui, start, list.source, isEmpty);
  if (again) {
    // Whole in place of the one before: what it lacks, such as a tally, is gone.
    const { source } = again;
    // Those with their own source are callers of other periods, who wait no more.
    const ranked_messages = again.ranked_messages.filter((one) => one.source === undefined);
    const isKept = isEmpty && ranked_messages.length > 0;
    ui.ranked_lists[ui.ranked_lists.indexOf(again)] = isKept ? { ...list, ranked_messages, source } : list;
    keepLastReceived(ui);
    return;
  }
  ui.ranked_lists.push(list);
  keepLastReceived(ui);
  forget(ui, start);
}

/** Keeps the last RankedList, and where this OwnStation transmitted in its period the last received
 * one before it, which Band Activity still shows. One given again can have become the other kind:
 * the shack time was set back into its period. */
function keepLastReceived(ui) {
  const isTransmit = (one) => one.period_decoded.transmit_period === true;
  ui.ranked_lists = ui.ranked_lists.filter((one, at, all) =>
    all.slice(at + 1).every((later) => isTransmit(later) && !isTransmit(one)),
  );
}

/** The RankedList kept of the period a RankedList of this start and source is of ('CL-057-03');
 * undefined where the period comes with it. */
function listedPeriod(ui, start, source, isEmpty) {
  const ofStart = ui.ranked_lists.filter((one) => one.period_decoded.period_start_ms === start);
  const own = ofStart.find((one) => one.source === source);
  if (own || !isEmpty) return own;
  const isOfOwnPeriod = (message) =>
    message.source === source && message.period_start_ms === start && message.ranked_messages.length > 0;
  return [...ui.messages.values()].some(isOfOwnPeriod) ? undefined : ofStart.at(-1);
}

/** Drops the decoded messages no list, no row and no recent period shows. */
function forget(ui, start) {
  const shown = new Set(ui.rx_frequency);
  for (const list of ui.ranked_lists) {
    for (const ranked of list.ranked_messages) {
      shown.add(ui.messages.get(messageKey(ranked.source ?? list.source, ranked.message_number)));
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
    message: message ?? `The server refused the request (${response.status}). Load the page again.`,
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
 * @param {string|null} ownStation the letter; null for the ShackUI
 * @param {string} name
 * @param {object} features
 * @returns {Promise<{taken: boolean, features: object, code?: string, field?: string,
 *   message?: string}>} it rejects only where no answer came */
export function giveAct(fetch, ownStation, name, features) {
  const path = ownStation === null ? `/shack/${name}` : `/stations/${ownStation}/${name}`;
  return post(fetch, path, features);
}

/** The radios the operator chooses from: the GET of /shack/radio_list, at each opening of the tab
 * radio of Settings ('CL-003-08').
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
