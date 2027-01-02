// WsjtRustUI::BandActivity and WsjtRustUI::RxFrequency on the page. The functions without a DOM stand first,
// so that node runs them alone.

import { make, setHighlight, setMark, setRows, setText, sizeOf } from "./dom.mjs";
import { messageKey } from "./link.mjs";
import { utc, words } from "./words.mjs";

/** How long after the first click or tap a second one makes a double one, in ms, where the browser
 * does not count them itself. */
const DOUBLE_MS = 500;

/** The columns, left to right, with their headers; Rx Frequency has those of `rx`. */
const COLUMNS = Object.freeze([
  { name: "utc", header: "UTC", rx: true },
  { name: "db", header: "dB", rx: true },
  { name: "dt", header: "DT", rx: true },
  { name: "freq", header: "Freq", rx: true },
  { name: "message", header: "Message", rx: true },
  { name: "dxcc", header: "DXCC", rx: false },
  { name: "distance", header: "Dist", rx: false },
  { name: "heard_mark", header: "Heard", rx: false },
]);

/** The callsign that transmitted a decoded message, else null.
 * @param {object} message
 * @returns {string|null} */
export function senderOf(message) {
  const fields = message.fields;
  if (!fields) return null;
  let sender = fields.from_callsign;
  if (message.family === "dxpedition") sender = fields.hashed_callsign;
  if (message.family === "nonstandard") {
    sender = fields.hash_second && !fields.cq ? fields.hashed_callsign : fields.full_callsign;
  }
  if (!sender || sender.callsign_kind === "is_token") return null;
  // A hash receive has not resolved has no text, or "<...>".
  const name = (sender.text ?? "").trim().replace(/^<+|>+$/g, "");
  return name === "" || name.includes("...") ? null : name;
}

/** The code of a Fox in a decoded message ('CL-024-07'), else null.
 * @param {object} message
 * @returns {string|null} its six digits */
export function foxCodeOf(message) {
  const text = (message.content ?? "").trim();
  const found =
    /^[A-Z0-9]{2,6}\.(\d{6})$/.exec(text) ?? /^\$VERIFY\$\s*[A-Z0-9/]{2,13}[\s.]+(\d{6})$/.exec(text);
  return found ? found[1] : null;
}

/** The distance column: to the grid locator of the message, else to the DXCC entity. */
export function distanceText(ranked) {
  const { grid_distance: grid, dxcc_entity: entity } = ranked;
  if (grid) {
    const distance = Number.isFinite(grid.miles) ? `${grid.miles} mi` : `${grid.km} km`;
    return `${distance} ${grid.azimuth_deg}°`;
  }
  if (Number.isFinite(entity?.miles)) return `~${entity.miles} mi`;
  return Number.isFinite(entity?.km) ? `~${entity.km} km` : "";
}

/** What can be new about an OtherStation, the most valuable first, by the name of the flag for what
 * is new at all, with its value; the flag for the band has `_band` behind it. A HighlightClass has
 * the name of its flag. */
const NEW_THINGS = Object.freeze({
  not_worked_before_dxcc_entity: (ranked) => ranked.dxcc_entity?.shown_name,
  not_worked_before_cq_zone: (ranked) => ranked.dxcc_entity?.cq_zone,
  not_worked_before_continent: (ranked) => ranked.dxcc_entity?.continent.toUpperCase(),
  not_worked_before_itu_zone: (ranked) => ranked.dxcc_entity?.itu_zone,
  not_worked_before_grid: (ranked) => ranked.grid_square,
  not_worked_before_callsign: (_, message) => senderOf(message),
});

/** The tip of a received row ('CL-010-16'): why it has its highlight, what else is new about its
 * OtherStation, and the reason ranking gives.
 * @param {object} message
 * @param {object|null|undefined} ranked
 * @returns {string} empty where there is nothing to say */
export function tipOf(message, ranked) {
  if (!ranked) return "";
  const thingOf = (name) => name.replace(/_band$/, "");
  const things = Object.keys(NEW_THINGS);
  const names = [...things, ...things.map((thing) => `${thing}_band`)].filter((name) => ranked.flags?.includes(name));
  if (ranked.highlight_class) names.unshift(ranked.highlight_class);
  // The first name of a thing is the one said: that of the highlight, else new at all before new on the band.
  const isFirst = (name, at) => names.findIndex((one) => thingOf(one) === thingOf(name)) === at;
  const said = names.filter(isFirst).map((name) => {
    const value = NEW_THINGS[thingOf(name)]?.(ranked, message);
    return `${words("highlight_class", name)}${value ? `: ${value}` : ""}`;
  });
  return [...said, ranked.why].filter(Boolean).join(" · ");
}

/** The help of the mark of who heard the OwnStation ('CL-010-49'). */
export const HEARD_HELP =
  "Who heard us a short time ago, by PSK Reporter. A ring: a receiver in the grid square of the row's station or in " +
  "the eight squares around it. A filled disc: the row's station itself. Point at the mark or tap it to see why. It " +
  "is an aid only: a row without a mark says nothing about its region.";

/** How many squares lie around the earth. */
const SQUARES_AROUND = 180;

/** The place of a grid square, counted from 180° west and from the south pole; null for none.
 * @param {string|null|undefined} square
 * @returns {{east: number, north: number}|null} */
function placeOf(square) {
  if (!/^[A-R]{2}[0-9]{2}$/.test(square ?? "")) return null;
  const field = (at) => square.charCodeAt(at) - "A".charCodeAt(0);
  return { east: field(0) * 10 + Number(square[2]), north: field(1) * 10 + Number(square[3]) };
}

/** Whether a grid square is another one or one of the eight around it, also across the 180th
 * meridian; beyond a pole there is none.
 * @param {string|null|undefined} square
 * @param {string|null|undefined} other */
export function isInSurroundings(square, other) {
  const [one, two] = [placeOf(square), placeOf(other)];
  if (!one || !two) return false;
  const apart = Math.abs(one.east - two.east);
  return Math.min(apart, SQUARES_AROUND - apart) <= 1 && Math.abs(one.north - two.north) <= 1;
}

/** Who heard the OwnStation, for the row of an OtherStation ('CL-010-49').
 * @param {{callsign: string, grid_square?: string, spot_seconds: number, snr_db?: number}[]} receivers
 *   heard_by_receivers
 * @param {string|null} callsign the row's OtherStation
 * @param {string|null|undefined} square its grid square
 * @returns {{kind: "station"|"surroundings", receivers: object[]}|null} */
export function heardFor(receivers, callsign, square) {
  const own = receivers.find((one) => one.callsign === callsign?.toUpperCase());
  if (own) return { kind: "station", receivers: [own] };
  const near = receivers.filter((one) => isInSurroundings(one.grid_square, square));
  return near.length > 0 ? { kind: "surroundings", receivers: near } : null;
}

/** How long ago a receiver heard the OwnStation, in whole minutes.
 * @param {number|undefined} spotSeconds
 * @param {unknown} timeMs the shack time as last given
 * @returns {string} empty while one of the two is not given */
function agoText(spotSeconds, timeMs) {
  if (!Number.isFinite(spotSeconds) || !Number.isFinite(timeMs)) return "";
  return `${Math.max(0, Math.floor((timeMs / 1000 - spotSeconds) / 60))} min ago`;
}

/** Why a row has its mark.
 * @param {{kind: string, receivers: object[]}} heard
 * @param {string|null|undefined} square the grid square of the row's OtherStation
 * @param {unknown} timeMs the shack time as last given */
export function heardText({ kind, receivers }, square, timeMs) {
  const levels = receivers.map((one) => one.snr_db).filter(Number.isFinite);
  const best = levels.length > 0 ? Math.max(...levels) : null;
  const parts = [];
  if (kind === "station") {
    parts.push("Hears us");
    if (best !== null) parts.push(`${best} dB`);
  } else {
    parts.push(`Around ${square}: heard by ${receivers.length}`);
    if (best !== null) parts.push(`best ${best} dB`);
  }
  parts.push(agoText(Math.max(...receivers.map((one) => one.spot_seconds)), timeMs));
  return parts.filter(Boolean).join(", ");
}

/** The time offset: signed, one decimal, +0.0 for zero. */
export function dtText(seconds) {
  const text = Math.abs(seconds).toFixed(1);
  return `${seconds < 0 && text !== "0.0" ? "-" : "+"}${text}`;
}

/** What Band Activity shows: on top the callers of the newest RankedList, who wait for an answer,
 * also from earlier periods ('CL-010-09'); below them the last period received, and above that the
 * period this OwnStation has transmitted in since, which takes nothing away. A period counts from
 * its RankedList on, and none whose RankedList is marked hidden. Deliberately no running list as in
 * WSJT-X: every other row is fresh, and the top line is the OtherStation Auto calls.
 * @param {import("./link.mjs").Shown} shown
 * @param {{start: number, source: number}|null} erased the latest period that was erased; it and
 *   those before it do not show again
 * @returns {{callers: Met[], received: Period|null, sent: Period|null}} a caller of the period
 *   received stands in its messages too
 * @typedef {{message: object, ranked: object}} Met
 * @typedef {{start: number, source: number, transmit: boolean, list: object, messages: Met[]}} Period */
export function periodsOf(shown, erased) {
  const isErased = (start, source) => erased && start <= erased.start && source <= erased.source;
  const found = [];
  let callers = [];
  for (const list of shown.ranked_lists) {
    const start = list.period_decoded.period_start_ms;
    // The newest list comes last and says who waits now.
    callers = [];
    if (list.hidden || isErased(start, list.source)) continue;
    const listed = metOf(shown, list);
    callers = listed.filter(isCaller);
    found.push({
      start,
      source: list.source,
      transmit: list.period_decoded.transmit_period === true,
      list,
      messages: listed.filter(({ message }) => message.period_start_ms === start),
    });
  }
  found.sort((one, other) => other.start - one.start || other.source - one.source);
  const received = found.find((one) => !one.transmit) ?? null;
  if (received) received.messages = withoutLeft(received.messages, callers);
  return { callers, received, sent: found[0]?.transmit ? found[0] : null };
}

/** The decoded messages of a RankedList in its order, each with its RankedMessage. */
function metOf(shown, list) {
  const messages = new Map();
  for (const own of list.ranked_messages) {
    const message = shown.messages.get(messageKey(own.source ?? list.source, own.message_number));
    // A DXpedition message has one row, in the place of the first of its two.
    if (!message || messages.has(message)) continue;
    const isSame = (one) => one.dxpedition_addressee === own.dxpedition_addressee;
    // The place, the class and the reason are the RankedList's, also where that has none ('CL-010-09').
    const { ranking_class, rank, result_kind, why, ...facts } = message.ranked_messages.find(isSame) ?? {};
    const { source, ...listed } = own;
    // One with its own source has all its facts in the list.
    messages.set(message, { message, ranked: source === undefined ? { ...facts, ...listed } : listed });
  }
  return [...messages.values()];
}

const isCaller = ({ ranked }) => ranked.result_kind === "calls_own_callsign";

/** Whether Auto may call the OtherStation of a message: its class is 0 to 2 ('FR-046'). */
const mayBeCalled = ({ ranked }) => Number.isFinite(ranked.ranking_class) && ranked.ranking_class <= 2;

/** The messages of a period with each caller who waits no more behind those Auto may call; he keeps his
 * class and its reason. */
function withoutLeft(messages, callers) {
  const waiting = new Set(callers.map(({ message }) => message));
  const hasLeft = (met) => isCaller(met) && !waiting.has(met.message);
  if (!messages.some(hasLeft)) return messages;
  const left = messages.filter(hasLeft).map(({ message, ranked }) => {
    const { rank, result_kind, ...others } = ranked;
    return { message, ranked: others };
  });
  const others = messages.filter((met) => !hasLeft(met));
  others.splice(others.findLastIndex(mayBeCalled) + 1, 0, ...left);
  return others;
}

/** The latest period erased, by which Erase hides those up to it: every one whose RankedList has
 * come.
 * @param {import("./link.mjs").Shown} shown
 * @param {{start: number, source: number}|null} erased the latest period erased so far
 * @returns {{start: number, source: number}|null} */
function erasedUpTo(shown, erased) {
  let latest = erased;
  for (const { period_decoded: { period_start_ms: start }, source } of shown.ranked_lists) {
    latest = {
      start: Math.max(start, latest?.start ?? start),
      source: Math.max(source, latest?.source ?? source),
    };
  }
  return latest;
}

/** The ContestTally of the latest RankedList, also of a hidden one: it counts the log, not the period
 * ('CL-039-04').
 * @param {import("./link.mjs").Shown} shown
 * @returns {object|null} */
export function tallyOf(shown) {
  return shown.ranked_lists.at(-1)?.tally ?? null;
}

/** Whether decoding fell behind in a period shown ('CL-057-03').
 * @param {import("./link.mjs").Shown} shown
 * @returns {boolean} */
export function isLate(shown) {
  return shown.ranked_lists.some((list) => !list.hidden && list.period_decoded.decoded_late === true);
}

function buildHeader(document, isRx) {
  const header = make(document, "div", { class: "row head", "aria-hidden": "true" });
  for (const column of COLUMNS) {
    if (isRx && !column.rx) continue;
    const title = column.name === "heard_mark" ? HEARD_HELP : undefined;
    header.append(make(document, "span", { class: `cell ${column.name}`, title, text: column.header }));
  }
  return header;
}

/** Builds a row of cells.
 * @param {Document} document
 * @param {Record<string, unknown>} marks of the row
 * @param {Record<string, string>} texts by column */
function buildRow(document, marks, texts) {
  const row = make(document, "div", { class: "row", role: "listitem", ...marks });
  for (const { name } of COLUMNS) {
    if (texts[name] === undefined) continue;
    row.append(make(document, "span", { class: `cell ${name}`, "data-column": name, text: texts[name] }));
  }
  return row;
}

/** Builds the row of a decoded message; `isEarlier`: a caller heard before the period shown. */
function receivedRow(document, { message, ranked }, mode, { isRx, isEarlier = false }) {
  const texts = {
    utc: utc(message.period_start_ms, mode === "ft4"),
    db: String(message.snr_db),
    dt: dtText(message.dt),
    freq: String(Math.round(message.frequency)),
    message: "",
  };
  if (!isRx) {
    texts.dxcc = ranked?.dxcc_entity?.shown_name ?? "";
    texts.distance = distanceText(ranked ?? {});
    texts.heard_mark = "";
  }
  const since = isEarlier ? `Called at ${texts.utc} and waits for an answer` : "";
  const tip = [since, tipOf(message, ranked)].filter(Boolean).join(" · ");
  const row = buildRow(
    document,
    {
      tabindex: isRx ? undefined : "0",
      title: tip || undefined,
      "data-row": "received",
      "data-source": message.source,
      "data-message": message.message_number,
      "data-dxpedition-addressee": ranked?.dxpedition_addressee,
      "data-grey": ranked?.grey === true,
      "data-earlier": isEarlier,
    },
    texts,
  );
  setHighlight(row, ranked?.highlight);
  const cell = row.querySelector("[data-column=message]");
  cell.append(make(document, "span", { text: message.content }));
  const apart = [];
  if (Number.isFinite(message.a_priori)) apart.push(`a${message.a_priori}`);
  if (message.low_confidence) apart.push("?");
  if (apart.length > 0) cell.append(make(document, "span", { class: "apart", text: ` ${apart.join(" ")}` }));
  const entity = ranked?.dxcc_entity;
  if (entity && !isRx) {
    const zones = `${entity.continent.toUpperCase()} · CQ zone ${entity.cq_zone} · ITU zone ${entity.itu_zone}`;
    // Over the cell the browser shows the cell's title alone, so the row's stands in it too.
    const lines = [tip, `${entity.shown_name} · ${zones}`];
    row.querySelector("[data-column=dxcc]").title = lines.filter(Boolean).join("\n");
  }
  row.wsjtRustMessage = { message, ranked };
  return row;
}

/** Hears the clicks of a list: the second of a DoubleClick or a double tap goes with the row the
 * first met, also when that row has moved or is drawn again between the two.
 * @param {HTMLElement} list
 * @param {(met: object) => void} first
 * @param {(met: object) => void} second */
function hearClicks(list, first, second) {
  let last = null;
  const metBy = (event) => event.target.closest?.("[data-row=received]")?.wsjtRustMessage ?? null;
  list.addEventListener("click", (event) => {
    if (event.button !== 0) return;
    const now = performance.now();
    const isCounted = event.detail > 0 && event.detail % 2 === 0;
    // Some browsers count every tap as the first.
    const isTapped = event.detail === 1 && event.pointerType === "touch";
    const isSoon = last !== null && now - last.at < DOUBLE_MS;
    if (last && !last.isDone && (isCounted || (isTapped && isSoon))) {
      last.isDone = true;
      second(last.met);
      return;
    }
    const met = metBy(event);
    last = met && { met, at: now, isDone: false };
    if (met) first(met);
  });
  list.addEventListener("dblclick", (event) => {
    const met = last?.met ?? metBy(event);
    if (!met || last?.isDone) return;
    last = { met, at: performance.now(), isDone: true };
    second(met);
  });
}

/** Shows the reason of a mark beside it on a click or a tap, since a touch screen shows no title. It
 * goes with the next press, key or scroll.
 * @param {HTMLElement} place where it is built
 * @returns {{open(cell: HTMLElement): void, renew(): void}} renew shows what the title of the cell says
 *   now, and nothing once the cell has no mark */
function buildReason(place) {
  const document = place.ownerDocument;
  const view = document.defaultView;
  const tip = make(document, "div", { class: "focus-help", role: "status", "data-text": "heard_reason", hidden: true });
  place.append(tip);
  let of = null;
  const close = () => {
    of = null;
    tip.hidden = true;
    for (const name of ["pointerdown", "keydown"]) view.removeEventListener(name, close, true);
    view.removeEventListener("scroll", scrolled, true);
  };
  // Another list that scrolls, as Rx Frequency does by itself, moves no mark.
  const scrolled = (event) => {
    if (event.target.contains(of)) close();
  };
  const renew = () => {
    if (!of) return;
    if (of.isConnected && of.title) setText(tip, of.title);
    else close();
  };
  return {
    renew,
    open(cell) {
      close();
      if (!cell.title) return;
      of = cell;
      renew();
      tip.hidden = false;
      const size = sizeOf(document);
      const by = cell.getBoundingClientRect();
      const own = tip.getBoundingClientRect();
      const left = Math.max(4, Math.min(by.left, view.innerWidth - own.width - 4));
      const isRoom = by.bottom + 4 + own.height < view.innerHeight;
      const top = isRoom ? by.bottom + 4 : Math.max(4, by.top - own.height - 4);
      tip.style.left = `${left / size}px`;
      tip.style.top = `${top / size}px`;
      for (const name of ["pointerdown", "keydown"]) view.addEventListener(name, close, true);
      view.addEventListener("scroll", scrolled, true);
    },
  };
}

/** Builds BandActivity.
 * @param {HTMLElement} place
 * @param {object} with_
 * @param {(callsign: string) => void} with_.giveDxCall
 * @param {(met: object) => void} with_.call
 * @param {(callsign: string, country: string|undefined, event: MouseEvent) => void} with_.offerChoices
 *   country: the ignore_entry of the OtherStation's DXCC entity, where that is known
 * @returns {{show(shown: object, shack: object): void, showTime(shack: object): void, erase(): void}}
 *   showTime shows the ages of the marks anew at a tick of the shack time */
export function buildBandActivity(place, { giveDxCall, call, offerChoices }) {
  const document = place.ownerDocument;
  const header = make(document, "div", { class: "list-title", "data-text": "header" });
  const list = make(document, "div", { class: "list", role: "list", "aria-label": "Band Activity" });
  const columns = buildHeader(document, false);
  list.append(columns);
  const rows = make(document, "div", { class: "rows", role: "presentation" });
  list.append(rows);
  place.append(header, list);
  const reason = buildReason(place);

  let shown = null;
  /** The shack time as last given. */
  let timeMs;
  let erased = null;
  let topKey = null;
  let mode;

  // WSJT-X selects a call on double-click. A single click here gives the DXCall to the log
  // so the operator can look up an OtherStation without interrupting a QSO.
  const giveSender = ({ message }) => {
    const callsign = senderOf(message);
    if (callsign) giveDxCall(callsign);
  };
  hearClicks(list, giveSender, call);
  // Beside what a click on the row does.
  list.addEventListener("click", (event) => {
    const cell = event.target.closest("[data-row=received] [data-column=heard_mark]");
    if (cell && event.button === 0) reason.open(cell);
  });
  list.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.repeat) return;
    const met = event.target.wsjtRustMessage;
    if (met) giveSender(met);
  });
  list.addEventListener("contextmenu", (event) => {
    // A key for a menu is no act of the pointer ('CL-010-08'). Some browsers name the mouse as its
    // pointer, but with no button. A long press by touch is one, also where it names no button
    // ('CL-037-05').
    const isLongPress = event.pointerType === "touch";
    if (!isLongPress && (event.button === -1 || (event.pointerType === "" && event.button !== 2))) return;
    event.preventDefault();
    const met = event.target.closest("[data-row=received]")?.wsjtRustMessage;
    const callsign = met && senderOf(met.message);
    if (callsign) offerChoices(callsign, met.ranked?.dxcc_entity?.ignore_entry, event);
  });

  /** A row for each decoded message; `period`: the one shown. */
  function messageRows(messages, period, values, display) {
    const isHound = values.get("activity_in_force") === "hound";
    const areCodesShown = isHound && display?.show_fox_codes === true;
    const built = [];
    for (const met of messages) {
      const code = foxCodeOf(met.message);
      if (code !== null && !(areCodesShown && code !== "000000")) continue;
      const isEarlier = met.message.period_start_ms !== period?.start;
      built.push({
        key: messageKey(met.message.source, met.message.message_number),
        content: [met.message, met.ranked, mode, isEarlier],
        build: () => receivedRow(document, met, mode, { isRx: false, isEarlier }),
      });
    }
    return built;
  }

  /** The rows of a period but for those of the callers, which stand on top. */
  function periodRows(period, callers, values, display) {
    const isHound = values.get("activity_in_force") === "hound";
    const onTop = new Set(callers.map(({ message }) => message));
    const others = period.messages.filter(({ message }) => !onTop.has(message));
    const built = messageRows(others, period, values, display);
    if (period.messages.length === 0) {
      const isWhole = period.list.period_decoded.complete !== false;
      const text = isWhole ? "No stations decoded" : "No stations decoded in partial attempt";
      built.push(emptyLine(`${utc(period.start, mode === "ft4")} · ${text}`, `empty/${period.start}`));
    }
    const results = isHound ? (values.get("fox_verification_result") ?? []) : [];
    results.forEach((result, at) => {
      if (result.period_start_ms !== period.start) return;
      const marks = { "data-row": "fox_result" };
      const texts = {
        utc: utc(result.period_start_ms, mode === "ft4"),
        freq: String(result.offset_hz),
        message: `${result.fox_callsign} ${result.result === "verified" ? "verified" : "invalid"}`,
      };
      built.push({
        key: `fox/${period.start}/${at}`,
        content: texts,
        build: () => buildRow(document, marks, texts),
      });
    });
    return built;
  }

  const emptyLine = (text, key = "empty") => ({
    key,
    content: text,
    build: () => make(document, "div", { class: "empty", "data-empty": true, text }),
  });

  /** Shows the marks of the rows in place, so that no row is built again for a spot or an age. */
  function showMarks() {
    const receivers = shown.values.get("heard_by_receivers") ?? [];
    for (const row of rows.children) {
      const cell = row.querySelector("[data-column=heard_mark]");
      if (!cell) continue;
      const { message, ranked } = row.wsjtRustMessage;
      const heard = heardFor(receivers, senderOf(message), ranked?.grid_square);
      const text = heard && heardText(heard, ranked?.grid_square, timeMs);
      setMark(cell, "data-heard", heard?.kind);
      setMark(cell, "role", heard && "img");
      setMark(cell, "aria-label", text);
      setMark(cell, "title", text);
    }
    reason.renew();
  }

  function draw(values, display) {
    const modeText = mode ? words("operating_mode", mode) : "";
    const time = (period) => utc(period.start, mode === "ft4");
    const { callers, received, sent } = periodsOf(shown, erased);
    const built = [];
    if (!received && !sent) {
      setText(header, modeText ? `${modeText} · no period yet` : "");
      built.push(emptyLine(`Listening for ${modeText}`.trim()));
    }
    if (received) {
      setText(header, `${modeText} period ${time(received)} UTC`.trim());
      built.push(...periodRows(received, callers, values, display));
    }
    if (sent) {
      const text = `Tx ${time(sent)} · this station transmitted · no decode`;
      setText(header, `Tx · ${modeText} period ${time(sent)} UTC · this station transmitted, no decode`);
      built.unshift({
        key: `tx/${sent.start}`,
        content: text,
        build: () => make(document, "div", { class: "row tx-period", "data-row": "tx_period", text }),
      });
    }
    built.unshift(...messageRows(callers, received, values, display));
    setRows(rows, built);
    showMarks();
    // At each new period to the top, wherever the operator had scrolled it ('CL-113-01').
    const top = sent ?? received;
    const key = top ? `${top.start}/${top.source}` : null;
    if (key !== topKey) list.scrollTop = 0;
    topKey = key;
  }

  let redraw = () => {};
  return {
    show(nextShown, shack) {
      const values = nextShown.values;
      if (nextShown !== shown) erased = null;
      shown = nextShown;
      mode = values.get("operating_mode");
      timeMs = shack.values.get("current_time_ms");
      redraw = () => draw(values, shack.values.get("display_settings"));
      redraw();
    },
    showTime(shack) {
      timeMs = shack.values.get("current_time_ms");
      if (shown) showMarks();
    },
    erase() {
      if (!shown) return;
      erased = erasedUpTo(shown, erased);
      redraw();
    },
  };
}

/** Keeps a list at its end through every change of its height and of its rows, until the operator
 * scrolls it up, and again from the next new row on or once its end is in sight.
 * @param {HTMLElement} list the element that scrolls
 * @param {HTMLElement} rows what it scrolls
 * @returns {{look(): void, settle(isNewRow?: boolean): void}} look takes note of where the operator has
 *   scrolled it, before its rows change; settle puts it to its end where it is kept there, after a
 *   change, and wherever it was scrolled at a new row */
function keepAtEnd(list, rows) {
  let isKept = true;
  /** The heights at the last settle. */
  let settled = "";
  const heights = () => `${list.clientHeight}/${list.scrollHeight}`;
  const look = () => {
    // A list that is not shown has no height and no end. At other heights than the last ones it is not
    // the operator who left the end: settle follows.
    if (list.clientHeight === 0 || heights() !== settled) return;
    isKept = list.scrollHeight - list.scrollTop - list.clientHeight < 4;
  };
  const settle = (isNewRow = false) => {
    // Also while the list is not shown: it is at its end when it shows again.
    if (isNewRow) isKept = true;
    if (isKept) list.scrollTop = list.scrollHeight;
    settled = heights();
    look();
  };
  list.addEventListener("scroll", look, { passive: true });
  // A lower list gives no event `scroll`.
  const changes = new list.ownerDocument.defaultView.ResizeObserver(() => settle());
  changes.observe(list);
  changes.observe(rows);
  return { look, settle };
}

/** Builds RxFrequency.
 * @param {HTMLElement} place
 * @param {(met: object) => void} call
 * @returns {{show(shown: object, shack: object): void, showTime(shack: object): void, erase(): void}}
 *   showTime shows the age of the OtherStation's report anew at a tick of the shack time */
export function buildRxFrequency(place, call) {
  const document = place.ownerDocument;
  const span = (name) => make(document, "span", { "data-value": name });
  const feed = span("feed_condition");
  const count = span("heard_by_count");
  const hearing = span("other_station_hearing");
  const lost = make(document, "span", { class: "lost", "data-value": "reception_report_lost" });
  const heard = make(document, "div", { class: "heard", "data-text": "heard" }, feed, count, hearing, lost);
  const list = make(document, "div", { class: "scroll", role: "list", "aria-label": "Rx Frequency" });
  const rows = make(document, "div", { class: "rows", role: "presentation" });
  list.append(rows);
  // The header stands outside what scrolls: over it, at a size that is no whole number of pixels, a
  // strip of a row would show above it.
  const table = make(document, "div", { class: "list" }, buildHeader(document, true), list);
  place.append(make(document, "div", { class: "list-title" }, make(document, "span", { text: "Rx Frequency" }), heard), table);
  const end = keepAtEnd(list, rows);

  let shown = null;
  /** The rows in which `erased` and `last` count. */
  let counted = null;
  /** How many of them Erase has taken away. */
  let erased = 0;
  /** The place of the last row among them; -1 for none. */
  let last = -1;
  hearClicks(list, () => {}, call);
  table.addEventListener("contextmenu", (event) => event.preventDefault());

  // WSJT-X sends spots to PSK Reporter without listing who hears us in Rx Frequency.
  // Here the band picture supplies those reports so the operator can judge the return path.
  function showHeard(values, timeMs) {
    const condition = values.get("feed_condition");
    const known = { off: "off", connecting: "connecting", connected: "connected", error: "error" };
    setText(feed, `PSK Reporter: ${known[condition] ?? "not known"}`);
    const by = values.get("heard_by_count");
    setText(count, `Heard by ${by ?? "—"}`);
    const callsigns = values.get("heard_by") ?? [];
    setMark(count, "title", callsigns.length > 0 ? callsigns.join(" ") : null);
    showHearing(values, timeMs);
    setText(lost, values.get("reception_report_lost") === true ? "Reception report lost" : "");
  }

  function showHearing(values, timeMs) {
    setText(hearing, hearingText(values.get("other_station_hearing"), timeMs));
  }

  let redraw = () => {};
  function draw(values, display) {
    const mode = values.get("operating_mode");
    const isTxShown = display?.tx_messages_to_rx_frequency !== false;
    const built = [];
    const lastBefore = last;
    last = -1;
    // WSJT-X erases both lists at a change of band only with its option erase_BandActivity, off at
    // first (widgets/mainwindow.cpp, Configuration.cpp). Here both always show nothing of the former
    // band, so that no OtherStation of it is taken for one heard now ('CL-057-04').
    shown.rx_frequency.forEach((message, at) => {
      if (at < erased) return;
      // A message transmit gave has no RankedMessages.
      if (!message.ranked_messages) {
        if (!isTxShown) return;
        last = at;
        const texts = {
          utc: utc(message.period_start_ms, mode === "ft4"),
          db: "Tx",
          dt: "",
          freq: String(Math.round(message.frequency)),
          message: message.content,
        };
        built.push({
          key: `sent/${at}`,
          content: texts,
          build: () => buildRow(document, { "data-row": "sent" }, texts),
        });
        return;
      }
      last = at;
      const met = { message, ranked: message.ranked_messages[0] };
      built.push({
        key: `received/${at}`,
        content: [message, mode],
        build: () => receivedRow(document, met, mode, { isRx: true }),
      });
    });
    end.look();
    setRows(rows, built);
    end.settle(last > lastBefore);
  }

  return {
    show(nextShown, shack) {
      shown = nextShown;
      if (shown.rx_frequency !== counted) {
        // Those of another socket, or of another band.
        counted = shown.rx_frequency;
        erased = 0;
        last = -1;
      }
      const values = shown.values;
      showHeard(values, shack.values.get("current_time_ms"));
      redraw = () => draw(values, shack.values.get("display_settings"));
      redraw();
    },
    showTime(shack) {
      if (shown) showHearing(shown.values, shack.values.get("current_time_ms"));
    },
    erase() {
      if (!shown) return;
      erased = shown.rx_frequency.length;
      redraw();
    },
  };
}

/** Missing hearing information is unknown, even when no QSO is in progress ('CL-050-09').
 * @param {object|null|undefined} hearing other_station_hearing
 * @param {unknown} timeMs the shack time as last given */
export function hearingText(hearing, timeMs) {
  if (!hearing) return "Hears us: unknown";
  const snr = Number.isFinite(hearing.snr_db) ? ` · ${hearing.snr_db} dB` : "";
  switch (hearing.condition) {
    case "heard": {
      const ago = agoText(hearing.spot_seconds, timeMs);
      return `Hears us${ago && ` ${ago}`}${snr}`;
    }
    case "no":
      return "Hears us: no";
    case "not_reporting":
      return "Does not report";
    default:
      return "Hears us: unknown";
  }
}
