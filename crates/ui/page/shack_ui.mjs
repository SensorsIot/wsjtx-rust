// WsjtRustUI::ShackUI on the page: the bar, the tabs and the shack's overlays.

import { buildAsking, buildKnown, buildProblems, buildRefusals, haltButton, isSame, NO_ANSWER, openQuestion, revisionNameOf, STOPPING, withLinkEntries } from "./asking.mjs";
import {
  answerTo,
  ask,
  button,
  countPresses,
  dropTypedText,
  hasTypedText,
  hear,
  keepField,
  keepRows,
  make,
  NOT_KNOWN,
  openOverlay,
  pressHaltBehind,
  setDisabled,
  setHeld,
  setHelp,
  setHighlight,
  setMark,
  setRows,
  setText,
  showChoice,
} from "./dom.mjs";
import { passedSince } from "./link.mjs";
import { ERROR_ENTRIES, EXPORT_FILES, filled, megahertz, utc, words } from "./words.mjs";

/** The letters of the stations, in the order of their tabs. */
const LETTERS = Object.freeze(["A", "B", "C", "D", "E", "F"]);

/** WsjtRustSettings::BuiltinOperatingStrategies, Default first. */
const BUILT_INS = Object.freeze(["Default", "DXCC all", "New DXCC on band", "New DXCC", "Casual", "POTA/SOTA"]);

/** The tabs of the ShackUI's Settings, in their order (ShackSettingsSection). */
const SECTIONS = Object.freeze([
  ["shack", "Shack"],
  ["radio", "Radio"],
  ["operating", "Operating"],
  ["wanted_and_contests", "Wanted and contests"],
  ["files", "Files"],
  ["psk_reporter", "PSK Reporter"],
  ["strategies", "Operating strategies"],
  ["display", "Display"],
]);

/** The section of Settings that clears a problem of the shack ('CL-010-31'), by the name of its entry. */
const ENTRY_SECTIONS = Object.freeze({
  lotw_upload_failed: "files",
  lotw_qs_os_not_signed: "files",
  lotw_station_location_missing: "files",
  settings_directory_missing: "files",
  radio_not_ready: "radio",
  other_radio_found: "radio",
  alc_high: "radio",
  po_low: "radio",
  power_not_reached: "radio",
  swr_high: "radio",
  swr_fault: "radio",
});

/** Why a control whose value is not known takes no change ('CL-227-01'). */
const VALUE_NOT_KNOWN = "Its value is not known yet";

/** The line above Settings while the shack has no radio ('CL-010-32'). */
const CHOOSE_RADIO = "Choose the radio";

/** The overlays of the ShackUI that are held while the server stops, and their controls that stay
 * usable ('CL-227-01'). */
const HELD_OVERLAYS = "[data-overlay=settings], [data-overlay=factory_reset]";
const NEVER_HELD = "[data-act=emergency_halt_request], [data-control=section], [data-control=close], [data-control=cancel]";

/** The values of Settings' tab files that one request gives whole ('CL-073-01'). */
const WHOLE_VALUES = Object.freeze(["cabrillo_header", "udp_targets", "lotw_station_locations"]);

/** The entries of a log import that are laid out together, and about how high one of them is. */
const FAULTS_IN_A_BLOCK = 500;
const FAULT_LINE_PX = 18;

const CONTINENTS = Object.freeze(["af", "an", "as", "eu", "na", "oc", "sa"]);
const SOUNDS = Object.freeze(["old_phone", "bell", "chime", "beep"]);
const UDP_MESSAGES = Object.freeze(["heartbeat", "status", "decode", "clear", "qso_logged", "logged_adif", "close"]);
const CABRILLO_FIELDS = Object.freeze([
  ["location", "Location"],
  ["contest_name", "Contest"],
  ["header_callsign", "Callsign"],
  ["category_operator", "Category operator"],
  ["category_transmitter", "Category transmitter"],
  ["category_power", "Category power"],
  ["category_assisted", "Category assisted"],
  ["category_band", "Category band"],
  ["claimed_score", "Claimed score"],
  ["operators", "Operators"],
  ["club", "Club"],
  ["operator_name", "Name"],
  ["address1", "Address"],
  ["address2", "Address, second line"],
]);

/** The keys of an operating strategy, in their order, with their labels and their kinds. A key of
 * `contest` counts for a contest too (Contest::rankingKeys). */
const RANKING_KEYS = Object.freeze([
  { key: "bands", label: "Bands", kind: "bands", contest: true },
  { key: "skip_worked", label: "Skip stations worked on this band and mode", kind: "check?" },
  {
    key: "worked_before_thing",
    label: "Not worked before: what",
    kind: "many",
    choices: ["dxcc", "callsign_key", "grid_key", "cq_zone", "itu_zone", "continent", "prefix"],
  },
  { key: "worked_before_scope", label: "Not worked before: where", kind: "one?", choices: ["ever", "this_band", "band_operating_mode"] },
  { key: "worked_before_basis", label: "Not worked before: by", kind: "one?", choices: ["not_worked", "not_confirmed"] },
  { key: "region", label: "Region", kind: "one?", choices: ["all", "dx", "selected"] },
  { key: "region_continents", label: "Region's continents", kind: "many", choices: CONTINENTS },
  { key: "minimum_snr_db", label: "Minimum SNR (dB)", kind: "number" },
  { key: "worked_since", label: "Worked since", kind: "since" },
  { key: "treat73_as_cq", label: "Treat 73 as CQ", kind: "check?" },
  { key: "dxcc_entities", label: "DXCC entities (JSON)", kind: "json", contest: true },
  { key: "states", label: "States", kind: "inout", contest: true },
  { key: "cq_directives", label: "CQ directives", kind: "inout", contest: true },
  { key: "order", label: "Order", kind: "list" },
]);
const AUTO_KEYS = Object.freeze([
  { key: "leave_mode", label: "Leave", kind: "one", choices: ["calls", "contest"] },
  { key: "leave_calls", label: "Leave after calls", kind: "number?" },
  { key: "tx_changes", label: "Tx offset changes", kind: "number?" },
  { key: "leave_when_working_another", label: "Leave when working another station", kind: "check" },
  { key: "move_every_psk_heard", label: "Move every, PSK heard", kind: "number" },
  { key: "move_every_psk_not_heard", label: "Move every, PSK not heard", kind: "number" },
  { key: "move_every_no_psk_spots", label: "Move every, no PSK spots", kind: "number" },
  { key: "cq_when_idle", label: "CQ when idle", kind: "check" },
  { key: "cq_wait_periods", label: "CQ after periods", kind: "number" },
  { key: "retry_minutes", label: "Retry after minutes", kind: "number" },
  { key: "cq_quiet_periods", label: "CQ pause (periods)", kind: "number" },
  { key: "cq_calls", label: "CQ calls without an answer", kind: "number" },
]);

/** The values of an operating strategy that are valid only together: a choice, the others, and which
 * of these each of its values has. They are one group of the editor, and every other value is a group
 * of its own ('CL-097-12'). */
const TOGETHER = Object.freeze([
  { choice: "ranking_keys.region", others: ["ranking_keys.region_continents"], has: { selected: ["ranking_keys.region_continents"] } },
  {
    choice: "auto_keys.leave_mode",
    others: ["auto_keys.leave_calls", "auto_keys.tx_changes"],
    has: {
      calls: ["auto_keys.leave_calls"],
      contest: ["auto_keys.tx_changes"],
    },
  },
  {
    choice: "ranking_keys.worked_since.kind",
    others: ["ranking_keys.worked_since.first_date", "ranking_keys.worked_since.last_date"],
    has: { from_to: ["ranking_keys.worked_since.first_date", "ranking_keys.worked_since.last_date"] },
  },
]);

/** The group of the value of a path, by the path of its choice or by its own. */
const groupOf = (path) => TOGETHER.find(({ choice, others }) => choice === path || others.includes(path))?.choice ?? path;

/** The paths of the values that a value given to this path takes away. */
function withoutOf(path, next) {
  const { others, has } = TOGETHER.find(({ choice }) => choice === path) ?? { others: [], has: {} };
  return others.filter((other) => !has[next]?.includes(other));
}

const valueAt = (whole, path) => path.split(".").reduce((inside, name) => inside?.[name], whole);

/** Sets the value of a path, or takes it away at undefined: a list is then empty, since the settings
 * know no strategy without it, and an object of which nothing is left goes too. */
function setAt(whole, path, next) {
  const names = path.split(".");
  const last = names.pop();
  const inside = names.reduce((outer, name) => (outer[name] ??= {}), whole);
  if (next !== undefined) inside[last] = next;
  else if (Array.isArray(inside[last])) inside[last] = [];
  else delete inside[last];
  if (names.length > 1 && Object.keys(inside).length === 0) setAt(whole, names.join("."), undefined);
}

/** The DXCCEntityList a text is as JSON; null where it has not that form. */
function entityListOf(text) {
  let read;
  try {
    read = JSON.parse(text);
  } catch {
    return null;
  }
  const isObject = (one) => one !== null && typeof one === "object" && !Array.isArray(one);
  const areTexts = (all) => Array.isArray(all) && all.every((one) => typeof one === "string");
  const isEntry = (one) =>
    isObject(one) &&
    ["prefix", "dxcc_entity"].includes(one.kind) &&
    typeof one.value === "string" &&
    (one.bands === undefined || (isObject(one.bands) && areTexts(one.bands.bands)));
  const isList = isObject(read) && [read.included, read.excluded].every((all) => Array.isArray(all) && all.every(isEntry));
  return isList ? read : null;
}

/** Follows the entries of a list of the settings through its changes: a row goes on with its entry, so
 * that a text typed in it and a change of it that waits are neither lost nor given to another entry.
 * @param {() => object[]|undefined} listNow the list as the settings give it
 * @param {(before: object, entry: object) => boolean} isAlike whether an entry is that of a row by
 *   what names it, though changed
 * @param {(before: object, entry: object) => boolean} isAlikeInPlace whether it is where it stands at
 *   the place of the row; asked only where the list has kept its length
 * @returns {{rows(): object[], newRow(): object, given(row: object, entry: object): void}}
 *   rows gives the rows in the order of the settings, each { key, at, entry, taken }, `taken` for its
 *   user and null once the settings give the entry changed; newRow one for an entry
 *   to be added, without it; given notes what an entry has been given as, by which its row is known when the
 *   settings give it so */
function followEntries(listNow, isAlike, isAlikeInPlace) {
  let rows = [];
  let listShown = null;
  let built = 0;
  const added = new Set();
  const newRow = () => {
    built += 1;
    return { key: String(built), at: 0, entry: null, sent: [], taken: null };
  };
  const place = (list) => {
    const left = new Set([...rows, ...added]);
    const isInPlace = (row, entry, at) => rows.length === list.length && rows[at] === row && isAlikeInPlace(row.entry, entry);
    const found = list.map(() => undefined);
    for (const isRowOf of [
      (row, entry, at) => rows[at] === row && isSame(row.entry, entry),
      (row, entry) => row.sent.some((one) => isSame(one, entry)),
      (row, entry) => !added.has(row) && isSame(row.entry, entry),
      (row, entry) => !added.has(row) && isAlike(row.entry, entry),
      (row, entry, at) => !added.has(row) && isInPlace(row, entry, at),
    ]) {
      list.forEach((entry, at) => {
        found[at] ??= [...left].find((row) => isRowOf(row, entry, at));
        left.delete(found[at]);
      });
    }
    return list.map((entry, at) => {
      const row = found[at] ?? newRow();
      added.delete(row);
      // What was given before it does not come again.
      row.sent.splice(0, row.sent.findIndex((one) => isSame(one, entry)) + 1);
      return Object.assign(row, { at, entry, taken: isSame(row.entry, entry) ? row.taken : null });
    });
  };
  return {
    rows() {
      const list = listNow();
      if (list !== undefined && list !== listShown) {
        rows = place(list);
        listShown = list;
      }
      return rows;
    },
    newRow,
    given(row, entry) {
      if (!rows.includes(row)) added.add(row);
      if (!isSame(row.entry, entry) || added.has(row)) row.sent.push(entry);
    },
  };
}

/** Builds the ShackUI.
 * @param {HTMLElement} place
 * @param {(name: string, features: object) => Promise<object>} act
 * @param {() => number} now the time that passes, in ms, as `came` of Shown counts it
 * @param {ReturnType<typeof import("./asking.mjs").buildOrders>} orders those of the page
 * @returns {{show(shown: import("./link.mjs").Shown, names: string[]): void, tick(): void,
 *   stale(stale: boolean): void, stationPlace(letter: string): HTMLElement,
 *   sharedProblems(): SharedProblem[], openSettings(section: string): void}} tick shows the seconds
 *   that have passed since the last value ('CL-010-16'); sharedProblems gives the present problems of
 *   the whole shack, which every StationUI tells ('CL-037-02')
 * @typedef {{name: string, text: string, radioNotReady?: string, levelWarning?: string,
 *   section?: string}} SharedProblem `name` is that of its entry in ERROR_ENTRIES; radioNotReady is the
 *   reason and levelWarning the warning of the transmitter twin it tells, absent for any other;
 *   section is the one of Settings that clears it, absent where none does */
export function buildShackUI(place, act, now, orders) {
  const document = place.ownerDocument;
  const view = document.defaultView;
  const el = (tag, attributes, ...children) => make(document, tag, attributes, ...children);

  const ui = el("div", { class: "shack", "data-ui": "shack" });
  place.append(ui);

  let shown = null;
  const link = { isStale: false, isUpdated: false };
  const value = (name) => shown?.values.get(name);
  /** The values of the settings of which the requests are made. */
  const known = buildKnown(() => shown);
  const presses = countPresses(document);

  /** Whether the server stops, also while a socket lost since has no successor. */
  const isStopping = () => value("shack_closing") === true;

  const { revisionOf } = orders;
  const isBehind = () => orders.isBehind("revision");
  /** Gives a SaveShack of one value with the newest revision, in the order of the revision. */
  const giveSetting = (request, name, given) => request("save_shack", { ...revisionOf("revision"), changes: [{ [name]: given }] });

  /** Gives a request; one taken raises the revision of the values given whole that were of the
   * revision it carried. */
  const actOnWholes = async (name, features) => {
    const answer = await act(name, features);
    const from = features.expected_revision;
    if (answer.taken && Number.isInteger(from) && revisionNameOf(features.collection) === "revision") {
      for (const whole of wholes.values()) if (whole.revision.expected_revision === from) whole.revision = { expected_revision: from + 1 };
    }
    return answer;
  };

  const asking = buildAsking(document, actOnWholes, orders, isStopping);
  const give = asking.give;

  // --- The values of Settings given whole, and its lists --------------------------------------------
  // They live as long as the ShackUI: a change that waits outlives the Settings it was made in.
  /** Each of WHOLE_VALUES as last known, with the revision it is of. The settings give no change of it
   * while its tab is closed, and nothing of it on a new socket until the tab is opened: a change made
   * elsewhere meanwhile then has them refuse the request instead of being overwritten. */
  const wholes = new Map();
  const noteWholes = () => {
    // While the socket is not asked for the tab, its values are those of an earlier opening.
    if (drawer?.sectionShown() !== "files" || nextSection !== undefined) return;
    for (const name of WHOLE_VALUES) {
      if (value(name) === undefined || shown.stale.has(name) || (isBehind() && wholes.has(name))) continue;
      wholes.set(name, { value: known.value(name), revision: revisionOf("revision") });
    }
  };
  const wholeOf = (name) => (value(name) === undefined || isBehind() ? wholes.get(name)?.value : known.value(name));
  const giveWhole = async (request, name, given) => {
    const { revision } = wholes.get(name);
    const answer = await request("save_shack", { ...revision, changes: [{ [name]: given }] });
    if (answer.taken) {
      known.took(name, given);
      wholes.get(name).value = given;
    }
    return answer;
  };

  /** A list of WHOLE_VALUES, whose changes are given together ('CL-073-01'): `rows` of followEntries,
   * and what adds, removes or changes one of them, each as a Change of the list for buildAsking. */
  const buildList = (name, isAlike, isAlikeInPlace) => {
    const followed = followEntries(() => value(name), isAlike, isAlikeInPlace);
    /** The list taken last, with its rows; only while the settings have not given it back. */
    let taken = null;
    const entriesKnown = () => {
      const rows = followed.rows();
      return taken !== null && wholeOf(name) === taken.list ? taken.entries : rows.map((row) => ({ row, entry: row.entry }));
    };
    /** The path a refusal names, by the place its entry has in the rows shown. */
    const placeOf = (field, entries) => {
      const [, at, member] = field?.match(/\[(\d+)\](.*)$/) ?? [];
      if (at === undefined) return field;
      const row = entries[Number(at) - 1]?.row;
      return followed.rows().includes(row) ? `${name}[${row.at + 1}]${member}` : undefined;
    };
    const giveList = async (changes, request) => {
      const before = entriesKnown();
      const entries = changes.reduce((all, one) => one.changed(all), before);
      if (entries === before) return null;
      for (const { row, entry } of entries) followed.given(row, entry);
      const list = entries.map(({ entry }) => entry);
      const answer = await giveWhole(request, name, list);
      if (answer.taken) taken = { list, entries };
      return { ...answer, field: placeOf(answer.field, entries) };
    };
    let deletedOrAdded = 0;
    const act = (changed) => {
      deletedOrAdded += 1;
      return { field: `${name}/${deletedOrAdded}`, order: "revision", changed, give: giveList };
    };
    const has = (entries, row) => entries.some((one) => one.row === row);
    return {
      name,
      rows: followed.rows,
      path: (row, member) => `${name}[${row.at + 1}].${member}`,
      added: (entry) => act((entries) => [...entries, { row: followed.newRow(), entry }]),
      removed: (row) => act((entries) => (has(entries, row) ? entries.filter((one) => one.row !== row) : entries)),
      /** The change of an entry; that of one deleted meanwhile changes nothing.
       * @param {object} row
       * @param {string} field what of the entry it changes
       * @param {(entry: object) => object} changedEntry */
      changed: (row, field, changedEntry) => ({
        field: `${row.key}.${field}`,
        order: "revision",
        changed: (entries) =>
          has(entries, row) ? entries.map((one) => (one.row === row ? { row, entry: changedEntry(one.entry) } : one)) : entries,
        give: giveList,
      }),
    };
  };
  const udpTargets = buildList(
    "udp_targets",
    () => false,
    (before, entry) => before.address === entry.address || before.port === entry.port,
  );
  const stationLocations = buildList(
    "lotw_station_locations",
    (before, entry) => before.callsign === entry.callsign,
    (before, entry) => before.name === entry.name,
  );
  const frequencies = followEntries(
    () => value("working_frequencies"),
    () => false,
    (before, entry) => before.operating_mode === entry.operating_mode && before.band === entry.band,
  );

  // --- The bar ----------------------------------------------------------------------------------
  const sliceCount = el("select", { "aria-label": "Slices", "data-act": "save_shack", "data-choice": "slice_count", "data-setting": "slice_count" });
  setHelp(sliceCount, "How many slices of the radio the shack opens, one station each.");
  sliceCount.addEventListener("change", () => {
    const count = Number(sliceCount.value);
    showBar();
    if (!Number.isInteger(count)) return;
    asking.change("slice_count", { order: "revision", give: (_, request) => giveSetting(request, "slice_count", count) });
  });
  const sliceLabel = el("label", { class: "field" }, "Slices ", sliceCount);
  const time = el("span", { class: "time mono", "data-value": "current_time_ms" });
  const timeCondition = el("span", { class: "time-condition", "data-value": "time_condition" });
  const swr = el("span", { class: "meter" });
  const alc = el("span", { class: "meter" });
  const po = el("span", { class: "meter" });
  const meters = el("span", { class: "meters mono", "data-value": "meters" }, swr, alc, po);
  const settingsButton = button(document, "Settings", "Opens the shack's settings; the stations keep running.", { "data-control": "settings" }, () =>
    openSettings("shack"),
  );
  const halt = haltButton(document, give);
  const closing = button(
    document,
    "Stop server",
    "Stops the server: every station shuts down. It asks first.",
    { "data-control": "close" },
    () => askClose(),
  );
  const barLine = el("span", { class: "bar-line", "data-value": "shack_closing" });
  const bar = el(
    "header",
    { class: "bar" },
    el("strong", { class: "brand", text: "wsjt-rust" }),
    sliceLabel,
    el("span", { class: "clock" }, time, timeCondition),
    meters,
    el("span", { class: "spacer" }),
    settingsButton,
    halt,
    closing,
    barLine,
  );
  const topHalt = haltButton(document, give);
  topHalt.setAttribute("data-choice", "top");
  topHalt.classList.add("top-halt");
  topHalt.hidden = true;
  const problems = buildProblems(document);
  const tabs = el("nav", { class: "tabs", role: "tablist" });
  const panels = el("div", { class: "panels" });
  // The result line stands in the row of the tabs, which is there anyway: above the lists a row of its
  // own would move theirs ('CL-113-01').
  ui.append(bar, topHalt, el("div", { class: "tabs-row" }, tabs, asking.line), problems.element, panels);

  // A second Emergency halt while neither that of the bar nor one of an open overlay can be pressed
  // ('CL-037-03'): it is scrolled away, wholly or in part, or lies under an overlay without one.
  const isPressable = (one) => {
    const { left, right, top, bottom, height } = one.getBoundingClientRect();
    if (height === 0 || top < 0 || bottom > view.innerHeight) return false;
    const inside = Math.min(2, height / 4);
    return [top + inside, bottom - inside].every((y) => {
      // The second one may itself lie over it.
      const met = document.elementsFromPoint((left + right) / 2, y).find((element) => !topHalt.contains(element));
      return one.contains(met ?? null);
    });
  };
  const showTopHalt = () => {
    const others = [halt, ...document.querySelectorAll("[data-overlay] [data-act=emergency_halt_request]")];
    const isHidden = others.some(isPressable);
    if (topHalt.hidden !== isHidden) topHalt.hidden = isHidden;
  };
  if (view?.MutationObserver) {
    new view.MutationObserver(showTopHalt).observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    // Also the scrolling of a part of the page, which does not bubble.
    view.addEventListener("scroll", showTopHalt, { capture: true, passive: true });
    view.addEventListener("resize", showTopHalt);
  }

  // --- The tabs ---------------------------------------------------------------------------------
  /** Each letter's tab, panel and place. */
  const stations = new Map();
  let chosen = "A";
  /** Whether the operator or stationUIShown has chosen a tab; until then the kept one waits for its
   * station ('CL-045-04'). */
  let isChosen = false;
  const windows = new Set();

  function stationOf(letter) {
    let station = stations.get(letter);
    if (station) return station;
    const label = el("span", { class: "tab-label", text: letter });
    const tab = button(document, "", `Shows the StationUI of station ${letter}.`, { role: "tab", "data-control": "tab", "data-station": letter }, () =>
      chooseTab(letter, true),
    );
    tab.append(label);
    const detach = button(
      document,
      "Detach",
      `Shows the StationUI of station ${letter} in its own window.`,
      { "data-control": "detach", "data-station": letter },
      () => detachStation(letter),
    );
    const openWindow = button(
      document,
      "Open its window",
      `Opens the window of the StationUI of station ${letter} at its kept place.`,
      { "data-control": "open_window", "data-station": letter },
      () => ask(ui, "open_window", { letter, place: placeOf(letter)?.window_place ?? null }),
    );
    const note = el("p", { class: "note" });
    const stationPlace = el("div", { class: "station-place", "data-station": letter });
    const panel = el("section", { class: "panel", role: "tabpanel", "data-station": letter, hidden: true }, el("div", { class: "panel-head" }, note, openWindow), stationPlace);
    station = { letter, tab: el("span", { class: "tab", "data-station": letter }, tab, detach), button: tab, label, detach, openWindow, note, stationPlace, panel };
    stations.set(letter, station);
    panels.append(panel);
    return station;
  }

  answerTo(ui, "label", ({ letter, text }) => {
    const station = stationOf(letter);
    setText(station.label, text);
    station.labelText = text;
  });

  const placeOf = (letter) => (value("station_ui_places") ?? []).find((one) => one.station_letter === letter);
  const isDetached = (letter) => placeOf(letter)?.detached === true;
  const isActive = (letter) => (value("attached_letters") ?? []).includes(letter);

  function chooseTab(letter, isOperator) {
    if (isOperator && isDetached(letter) && windows.has(letter)) {
      ask(ui, "open_window", { letter, place: placeOf(letter)?.window_place ?? null });
    }
    const isOther = letter !== chosen;
    chosen = letter;
    isChosen = true;
    showTabs();
    if (isOperator && isOther) give("save_shack", { changes: [{ station_ui_shown: letter }] });
    if (isOther) ask(ui, "tab_chosen");
  }

  /** Gives the places of the StationUIs with one member of that of a station changed. */
  function savePlace(letter, member, given) {
    const name = "station_ui_places";
    return asking.change(name, {
      field: `${letter}.${member}`,
      place: { station_letter: letter, [member]: given },
      async give(changes, request) {
        const places = new Map((known.value(name) ?? []).map((one) => [one.station_letter, one]));
        for (const { place: changed } of changes) {
          const before = places.get(changed.station_letter) ?? { detached: false };
          places.set(changed.station_letter, { ...before, ...changed });
        }
        // An absent place is none at all on the link.
        const given = [...places.values()].map(({ window_place: at, ...one }) => (at ? { ...one, window_place: at } : one));
        const answer = await request("save_shack", { changes: [{ [name]: given }] });
        if (answer.taken) known.took(name, given);
        return answer;
      },
    });
  }

  async function detachStation(letter) {
    const answer = await savePlace(letter, "detached", true);
    if (answer.taken) ask(ui, "open_window", { letter, place: placeOf(letter)?.window_place ?? null });
  }

  hear(place, "window", ({ letter, isOpen }) => {
    if (isOpen) windows.add(letter);
    else windows.delete(letter);
    showTabs();
  });
  hear(place, "window_back", ({ letter }) => savePlace(letter, "detached", false));
  hear(place, "window_moved", ({ letter, place: windowPlace }) => savePlace(letter, "window_place", windowPlace));
  hear(place, "updated", ({ isUpdated }) => {
    link.isUpdated = isUpdated;
    showProblems();
  });

  /** Whether the place of a station in the panels shows its StationUI. */
  const isInPage = (letter) => isActive(letter) && !(isDetached(letter) && windows.has(letter));

  function showTabs() {
    const letters = LETTERS.filter((letter) => letter === "A" || isActive(letter));
    const kept = value("station_ui_shown");
    if (!isChosen && kept && isActive(kept)) {
      chosen = kept;
      isChosen = true;
      ask(ui, "tab_chosen");
    }
    if (!letters.includes(chosen)) chosen = "A";
    setRows(
      tabs,
      letters.map((letter) => ({ key: letter, content: letter, build: () => stationOf(letter).tab })),
    );
    for (const letter of LETTERS) {
      const station = stations.get(letter);
      if (!station) continue;
      const isShown = letter === chosen && letters.includes(letter);
      station.panel.hidden = !isShown;
      setMark(station.button, "aria-selected", isShown ? "true" : "false");
      if (!station.labelText) setText(station.label, letter);
      const active = isActive(letter);
      const detached = isDetached(letter);
      const open = windows.has(letter);
      station.detach.hidden = detached || !active;
      station.openWindow.hidden = !(active && detached && !open);
      station.stationPlace.hidden = !isInPage(letter);
      let note = "";
      if (!active) note = `Station ${letter} is not active.`;
      else if (detached && open) note = `Station ${letter} shows in its own window; its tab brings it to the front.`;
      else if (detached) note = `Station ${letter} has its own window, not open on this page.`;
      setText(station.note, note);
    }
    showProblems();
  }

  // --- The values -------------------------------------------------------------------------------
  function showTime() {
    const ms = value("current_time_ms");
    // The shack time runs on between two values.
    setText(time, Number.isFinite(ms) ? utc(ms + passedSince(shown, "current_time_ms", now())) : `Shack time ${NOT_KNOWN}`);
  }

  function showBar() {
    const offered = value("slices_offered");
    sliceLabel.hidden = !(Number.isInteger(offered) && offered > 1);
    const choices = Number.isInteger(offered)
      ? Array.from({ length: Math.max(0, offered) }, (_, at) => ({ value: String(at + 1), text: String(at + 1) }))
      : [];
    const count = value("slice_count");
    showChoice(sliceCount, choices, count === undefined ? undefined : String(count));
    showTime();
    const condition = value("time_condition");
    setText(timeCondition, condition ? words("time_condition", condition) : NOT_KNOWN);
    setMark(timeCondition, "data-state", condition === "unsynchronized" ? "error" : null);
    const readings = value("meters");
    const warnings = value("warnings") ?? [];
    if (readings === undefined || readings === null) {
      setText(swr, `SWR ${NOT_KNOWN}`);
      setText(alc, "");
      setText(po, "");
    } else {
      const number = (one, text) => (Number.isFinite(one) ? text(one) : "—");
      setText(swr, `SWR ${number(readings?.swr_times_ten, (one) => (one / 10).toFixed(1))}`);
      setText(alc, `ALC ${number(readings?.alc, String)}`);
      setText(po, `Po ${number(readings?.po_pct, (one) => `${one} %`)}`);
    }
    const isSwrBad = warnings.includes("swr_high") || warnings.includes("swr_fault");
    setMark(swr, "data-state", isSwrBad ? "error" : null);
    const read = value("log_file_read");
    const isClosing = value("shack_closing") === true;
    const isStarting = read === undefined || read === null;
    closing.hidden = isClosing || isStarting;
    setText(barLine, isClosing ? "Stopping" : isStarting ? "Starting" : "");
    if (isClosing) closeQuestion?.close();
    newSettings?.showClosing();
  }

  /** @returns {SharedProblem[]} */
  function sharedProblems() {
    const found = [];
    const add = (name, text, of = {}) => found.push({ name, text, section: ENTRY_SECTIONS[name], ...of });
    for (const reason of value("radio_not_ready") ?? []) {
      let text = filled(ERROR_ENTRIES.radio_not_ready.text, words("radio_not_ready", reason));
      const retry = value("retry_after_ms");
      if (reason === "link_missing" && Number.isFinite(retry)) text += ` · next attempt in ${Math.ceil(retry / 1000)} s`;
      add("radio_not_ready", text, { radioNotReady: reason });
    }
    const condition = value("time_condition");
    if (condition === "unsynchronized") add("shack_time_off", filled(ERROR_ENTRIES.shack_time_off.text, words("time_condition", condition)));
    if (value("radio_differs") === true) {
      add("other_radio_found", filled(ERROR_ENTRIES.other_radio_found.text, value("radio_found")?.model ?? NOT_KNOWN, value("radio")?.model ?? "none"));
    }
    const warnings = value("warnings") ?? [];
    for (const name of ["alc_high", "po_low", "power_not_reached", "swr_high", "swr_fault"]) {
      if (warnings.includes(name)) add(name, ERROR_ENTRIES[name].text, { levelWarning: name });
    }
    if (value("log_file_read") === "no_log_file") add("no_log_file", ERROR_ENTRIES.no_log_file.text);
    for (const path of value("unreadable_callsign_logs") ?? []) {
      add("callsign_log_unreadable", filled(ERROR_ENTRIES.callsign_log_unreadable.text, path));
    }
    // WSJT-X warns about a failed log write in a dismissible dialog. Keep each reported loss
    // visible for the run so the operator can recover the missing contact after the next QSO.
    for (const qso of value("not_logged_qs_os") ?? []) {
      add("log_write_error", filled(ERROR_ENTRIES.log_write_error.text, qso.station_letter, qso.call, qso.qso_date, qso.time_on));
    }
    const withoutLocation = value("logs_without_station_location") ?? [];
    for (const failure of value("lotw_upload_failures") ?? []) {
      const cause = words("lotw_upload_failure", failure.cause) + (Number.isFinite(failure.exit_code) ? ` (exit code ${failure.exit_code})` : "");
      const { text, with_location, without_location } = ERROR_ENTRIES.lotw_upload_failed;
      const whether = withoutLocation.some((log) => log.callsign === failure.callsign) ? without_location : with_location;
      add("lotw_upload_failed", filled(text, failure.callsign, failure.not_sent, cause, whether));
    }
    for (const log of value("lotw_not_signed") ?? []) {
      add("lotw_qs_os_not_signed", filled(ERROR_ENTRIES.lotw_qs_os_not_signed.text, log.count, log.callsign));
    }
    // An operator who uploads nothing to LoTW names no station location and is not warned.
    if ((value("lotw_station_locations") ?? []).length > 0) {
      for (const log of withoutLocation) {
        add("lotw_station_location_missing", filled(ERROR_ENTRIES.lotw_station_location_missing.text, log.callsign, log.not_sent));
      }
    }
    const run = value("run_directory");
    if (run?.missing) add("settings_directory_missing", filled(ERROR_ENTRIES.settings_directory_missing.text, run.path ?? "the data directory"));
    const unusable = value("unusable_saved") ?? [];
    if (unusable.length > 0 && run && !run.missing) {
      add("saved_not_usable", filled(ERROR_ENTRIES.saved_not_usable.text, unusable.map((one) => words("unusable_saved", one)).join(", ")));
    }
    return found;
  }

  /** The page tells the problems itself only while it shows no StationUI, which tells them else
   * ('CL-010-31'). */
  function showProblems() {
    const own = () => sharedProblems().map(({ name, text, section }) => ({ name, text, press: section && (() => openSettings(section)) }));
    problems.show(isInPage(chosen) ? [] : withLinkEntries(ui, link, own()));
  }

  // --- The questions ----------------------------------------------------------------------------
  const newSettingsPlace = el("div");
  const closingPlace = el("div");
  ui.append(newSettingsPlace, closingPlace);

  let closeQuestion = null;
  function askClose() {
    if (value("shack_closing") === true || closeQuestion?.isOpen()) return;
    closeQuestion = openQuestion(closingPlace, {
      name: "shack_close",
      text: "Stop the server? Every station shuts down.",
      halt: haltButton(document, giveInQuestion),
      answers: [
        { control: "yes", label: "Yes", help: "Stops the server.", press: () => giveInQuestion("shack_close_answer", {}) },
        { control: "no", label: "No", help: "Keeps the server running." },
      ],
    });
  }

  // The question for new settings ('CL-010-40'). Only the values open and close it, and what is
  // behind it takes nothing meanwhile.
  let newSettings = null;
  /** Whether an answer given in it waits for its own answer, so that each is given once. */
  let isAnswering = false;
  /** Whether the CreateSettings of this page was taken, and Settings waits for the question to go. */
  let isCreatedHere = false;

  /** The settings_question that shows; null where none does. */
  function questionShown() {
    const question = value("settings_question") ?? "none";
    return question === "none" || value("shack_closing") === true ? null : question;
  }

  /** Shows a refusal in the question, or in the result line where the question is gone or goes. */
  function refuseInQuestion(text) {
    if (newSettings?.isOpen() && questionShown() !== null) setText(newSettings.reason, text);
    else asking.say(text);
  }

  function giveInQuestion(name, features) {
    if (newSettings) setText(newSettings.reason, "");
    return give(name, features, refuseInQuestion);
  }

  /** Gives one of its answers, one at a time.
   * @param {() => Promise<object>} answer */
  async function answerOnce(answer) {
    if (isAnswering) return { taken: false };
    isAnswering = true;
    try {
      return await answer();
    } finally {
      isAnswering = false;
    }
  }

  function showNewSettings() {
    const question = questionShown();
    const setBehind = (isBehind) => {
      for (const child of ui.children) {
        if (child !== newSettingsPlace && child !== closingPlace) setMark(child, "inert", isBehind);
      }
    };
    // Free again before the question closes, which gives the focus back.
    if (question === null) setBehind(false);
    if ((newSettings?.question ?? null) !== question) {
      // Before the question takes the focus: a field left gives its text.
      if (newSettings === null) ask(ui, "drop_typed");
      newSettings?.close();
      newSettings = question === null ? null : buildNewSettings(question);
    }
    newSettings?.show();
    openCreated();
    showNoRadio();
    // Last, so that a Settings opened just now is behind the question too.
    if (question !== null) setBehind(true);
  }

  /** Opens Settings at shack once the settings this page asked for are there. */
  function openCreated() {
    if (!isCreatedHere || value("settings_question") !== "none") return;
    isCreatedHere = false;
    if (value("shack_closing") !== true) openSettings("shack");
  }

  function buildNewSettings(question) {
    const text = el("p", { "data-value": "settings_question" });
    const reason = el("output", { class: "refusal path", "data-refusal": "settings_question" });
    const stop = button(document, "Stop server", "Stops the server: every station shuts down. It asks first.", { "data-control": "close" }, () => askClose());
    const answers = question === "open" ? newSettingsAnswers() : [];
    const handle = openOverlay(
      newSettingsPlace,
      {
        name: "settings_question",
        question: true,
        halt: haltButton(document, giveInQuestion),
        stays: () => questionShown() === question,
      },
      [text, ...answers, reason, stop],
    );
    return Object.assign(handle, {
      question,
      reason,
      show() {
        const directory = value("question_directory") ?? NOT_KNOWN;
        setText(
          text,
          question === "open"
            ? `No settings found in ${directory}. Create new settings?`
            : `Settings directory ${directory} is used from the next start. Stop the server and start it again.`,
        );
        handle.showClosing();
      },
      showClosing() {
        stop.hidden = closing.hidden;
      },
    });
  }

  function newSettingsAnswers() {
    const create = button(document, "Create new settings", "Writes new settings into this directory and opens them.", { "data-act": "create_settings" }, async () => {
      const answer = await answerOnce(() => giveInQuestion("create_settings", {}));
      if (!answer.taken) return;
      isCreatedHere = true;
      openCreated();
    });
    const field = el("input", { type: "text", size: "40", "data-setting": "settings_directory", "aria-label": "Settings directory" });
    setHelp(field, "The path of a directory on the server's PC; it must exist.");
    /** The text the field holds without a path still to be given: the one given last, or blanks. */
    let settled = "";
    field.addEventListener("input", () => {
      if (field.value.trim() === "") settled = field.value;
      field.wsjtRustTyped = field.value !== settled;
    });
    const confirm = button(document, "Use this directory", "Names the directory for the next start of the server.", { "data-control": "save" }, () => {
      const path = field.value.trim();
      if (path === "") return;
      answerOnce(() => {
        settled = field.value;
        field.wsjtRustTyped = false;
        setText(newSettings.reason, "");
        return asking.change("settings_directory", {
          order: "revision",
          give: (_, request) => giveSetting(request, "settings_directory", path),
          refused: refuseInQuestion,
        });
      });
    });
    const row = el("div", { class: "row path", hidden: true }, field, confirm);
    const other = button(document, "Use another directory", "Asks for the directory the server uses from its next start.", { "data-control": "other_directory" }, () => {
      row.hidden = false;
      field.focus();
    });
    return [create, other, row];
  }

  const sliceQuestions = new Map();
  /** The questions of the slices lost stand in it one below the other ('CL-010-32'). */
  const sliceStack = el("div", { class: "question-stack" });
  sliceStack.addEventListener("click", (event) => {
    if (event.target === sliceStack) pressHaltBehind(event);
  });
  ui.append(sliceStack);
  function showSlicesLost() {
    const lost = value("slices_lost") ?? [];
    for (const [letter, question] of sliceQuestions) {
      if (!lost.includes(letter) || !question.isOpen()) {
        question.close();
        sliceQuestions.delete(letter);
      }
    }
    for (const letter of lost) {
      if (sliceQuestions.has(letter)) continue;
      const answer = (openNew) => () => give("slice_lost_answer", { letter, open_new: openNew });
      const question = openQuestion(sliceStack, {
        name: "slice_lost",
        text: `Slice ${letter} was closed outside the shack, perhaps by SmartSDR. Open a new slice?`,
        halt: haltButton(document, give),
        answers: [
          { control: "yes", label: "Yes", help: `Opens a new slice for station ${letter}.`, press: answer(true) },
          { control: "no", label: "No", help: `Opens no new slice for station ${letter}.`, press: answer(false) },
        ],
      });
      setMark(question.element, "data-station", letter);
      sliceQuestions.set(letter, question);
    }
  }

  /** Whether the last value of noRadio was true, also one of a socket lost since. */
  let wasNoRadio = false;
  /** Opens Settings at radio when noRadio comes ('CL-010-32'); an open Settings stays where it is. */
  function showNoRadio() {
    const noRadio = value("no_radio") === true;
    if (noRadio && !wasNoRadio && !drawer?.isOpen()) {
      // An open question for new settings keeps the focus.
      const focused = newSettings === null ? null : document.activeElement;
      openSettings("radio");
      focused?.focus();
    }
    wasNoRadio = noRadio;
  }

  // --- The import of a log ----------------------------------------------------------------------
  // They stand in Settings' tab files and outlive it: the result stays until the next import ('CL-227-01').
  const importFile = el("input", { type: "file", accept: ".adi,.adif,.txt", "data-control": "import_log", "aria-label": "Import a log" });
  setHelp(importFile, "Imports an ADIF log file into the shack log.");
  const importResult = el("p", { class: "value-line", "data-text": "import_result" });
  const importLogs = el("ul", { class: "entries", "data-text": "import_callsign_logs", "aria-label": "Counts of each callsign's log", hidden: true });
  const importFaults = el("div", { class: "import-faults mono", "data-text": "import_faults", role: "group", "aria-label": "Values corrected or left out", tabindex: "0", hidden: true });

  /** Where a fault of the file is, and what it is. */
  const faultText = ({ record_index: record, call, qso_date: date, field, code }) =>
    [`Record ${record}`, call, date, `${field}: ${words("import_fault", code)}`].filter(Boolean).join(" · ");

  /** The records added and present of each callsign log a record went to. */
  const showImportLogs = (counts) => {
    importLogs.replaceChildren(
      ...counts.map(({ callsign, added, present }) => el("li", { "data-callsign": callsign, text: `${callsign}: ${added} added · ${present} present` })),
    );
    importLogs.hidden = counts.length === 0;
  };
  let isImporting = false;
  /** Why the outcome of the last import holds the load of a new build ('CL-051-02'): "unread" until its
   * result has stood in the open tab files, "read" until Settings is closed after that; else null. */
  let importHold = null;
  /** The refusal of the last import. */
  let importRefusal = null;
  ui.wsjtRustHoldsLoad = () => isImporting || importHold !== null || importRefusal?.isShown() === true;
  const showImportControl = () => setDisabled(importFile, isImporting ? "A log is being imported." : null);

  importFile.addEventListener("change", async () => {
    const file = importFile.files?.[0];
    importFile.value = "";
    if (!file) return;
    drawer?.refusalsOf("files")?.clear();
    asking.say("");
    const press = presses();
    isImporting = true;
    importHold = null;
    importRefusal = null;
    showImportControl();
    setText(importResult, "Importing…");
    showImportLogs([]);
    importFaults.replaceChildren();
    importFaults.hidden = true;
    let answer;
    try {
      answer = await ask(ui, "upload_log", {
        file,
        progress: (taken) => setText(importResult, `Importing… ${Math.round((100 * taken) / Math.max(1, file.size))} %`),
      });
    } catch {
      answer = { taken: false, message: NO_ANSWER };
    }
    showImportLogs(answer.features?.callsign_log_counts ?? []);
    isImporting = false;
    showImportControl();
    if (!answer.taken) {
      const fault = answer.features?.fault;
      const refusal = [answer.message, fault && faultText(fault)].filter(Boolean).join(" ");
      setText(importResult, "");
      // The tab may be another than the one the file was chosen in: Settings closed and opened again.
      const refusals = drawer?.refusalsOf("files");
      importRefusal = refusals ? refusals.refuse(refusal, press, "log_import") : asking.say(refusal);
      return;
    }
    const { added, present, confirmed, values_corrected: corrected, values_left_out: leftOut, faults } = answer.features;
    setText(
      importResult,
      `Imported: ${added} added · ${present} present · ${confirmed} confirmed · ${corrected} values corrected · ${leftOut} values left out`,
    );
    // In blocks: the number of entries has no limit, and only the blocks in sight are laid out.
    const entries = faults ?? [];
    for (let start = 0; start < entries.length; start += FAULTS_IN_A_BLOCK) {
      const block = entries.slice(start, start + FAULTS_IN_A_BLOCK).map((fault) => {
        const taken = fault.taken_value;
        const end = taken === undefined || taken === null ? "left out" : `corrected to ${taken}`;
        return el("li", { text: `${faultText(fault)} · ${end}` });
      });
      const list = el("ul", {}, ...block);
      list.style.containIntrinsicSize = `auto ${block.length * FAULT_LINE_PX}px`;
      importFaults.append(list);
    }
    importFaults.hidden = entries.length === 0;
    importHold = "unread";
    showAll();
  });

  // --- Settings ('CL-227-01') -------------------------------------------------------------------
  let drawer = null;
  /** How many changes of a value or a member given in Settings wait for their answer. */
  let waiting = 0;

  /** The tab last asked for that the socket is not yet asked for; undefined where there is none, null
   * for none open. */
  let nextSection;
  /** Asks the socket for the values of a tab, or closes the one open at null; while a change waits in
   * the editor of the strategies, their tab stays open there ('CL-227-01'). */
  function askSection(section) {
    nextSection = section;
    releaseSection();
  }
  function releaseSection() {
    if (nextSection === undefined || (nextSection !== "strategies" && editor.isBusy())) return;
    const section = nextSection;
    nextSection = undefined;
    ask(ui, "settings_tab", { section });
  }

  /** Holds the controls of Settings and of its editor's question while the server stops, and lets
   * them go after it. A text typed stays in its field and is not given. */
  function holdSettings() {
    const reason = isStopping() ? STOPPING : null;
    for (const overlay of ui.children) {
      if (!overlay.matches(HELD_OVERLAYS)) continue;
      for (const control of overlay.querySelectorAll("button, input, select, textarea")) {
        if (control.matches(NEVER_HELD)) continue;
        // Before it is disabled: the browser takes the focus of a disabled field later.
        if (reason !== null && document.activeElement === control) {
          if (control.wsjtRustKeep) control.wsjtRustKeep();
          else control.blur();
        }
        setHeld(control, reason);
      }
    }
  }

  /** Opens Settings at a section, or asks for its tab where Settings is open. */
  function openSettings(section) {
    if (drawer?.isOpen()) drawer.open(section);
    else drawer = buildDrawer(section);
  }

  function buildDrawer(first) {
    const lineText = el("p", { class: "drawer-line", "data-text": "settings_line" });
    const nav = el("nav", { class: "sections", role: "tablist" });
    const place = el("div", { class: "section-place" });
    const buttons = new Map();
    /** The tabs opened since Settings opened, each with what stands in it. */
    const built = new Map();
    let shownTab = null;
    /** The tab asked for last, while it waits for the answers of the changes. */
    let asked = null;
    /** Whether a field has refused its text itself since it was left. */
    let isOwnRefused = false;
    /** The fields for a new member, which its Add alone gives. */
    const newMemberFields = [];
    /** Empties the fields of a member added, but for one in which something else has been typed since. */
    const emptyFields = (fields, typed) => {
      fields.forEach((field, at) => {
        if (field.value === typed[at]) field.value = "";
      });
    };
    for (const [name, title] of SECTIONS) {
      const control = button(document, title, `Shows ${title}.`, { role: "tab", "data-control": "section", "data-choice": name }, () => open(name, true));
      buttons.set(name, control);
      nav.append(control);
    }

    /** Leaves the field the operator is in, which gives its text; whether the field refused it. */
    const leaveField = () => {
      isOwnRefused = false;
      const active = document.activeElement;
      if (shownTab.element.contains(active)) active.blur();
      return isOwnRefused;
    };
    const proceed = () => {
      if (asked !== null && leaveField()) asked = null;
      if (asked !== null && waiting === 0 && !editor.isBusy()) showTab(asked);
      for (const [name, control] of buttons) {
        setMark(control, "aria-selected", name === shownTab.name ? "true" : "false");
        setMark(control, "data-waiting", name === asked);
      }
    };
    const open = (name, isPress = false) => {
      // A press on a tab leaves the field before it clicks: a refusal of that press keeps the tab.
      const isRefused = leaveField() || (isPress && shownTab.refusals.isOfPress());
      asked = isRefused || name === shownTab.name ? null : name;
      proceed();
    };
    function showTab(name) {
      asked = null;
      shownTab?.refusals.clear();
      if (!built.has(name)) built.set(name, buildTab(name));
      shownTab = built.get(name);
      place.replaceChildren(shownTab.element);
      askSection(name);
      shownTab.opened();
      handle.element.firstChild.scrollTop = 0;
      showValues();
      if (!handle.element.contains(document.activeElement)) buttons.get(name).focus();
    }
    function showValues() {
      setText(lineText, value("no_radio") === true ? CHOOSE_RADIO : "");
      shownTab.show();
      if (shownTab.name === "files" && importHold === "unread") importHold = "read";
      holdSettings();
    }

    /** What stands in a tab. Kept until Settings closes, so that what is typed for a new member and a
     * text kept over a stop of the server stay. */
    function buildTab(tabName) {
      const fields = [];
      const element = el("section", { "data-section": tabName, role: "tabpanel" });
      const tab = { name: tabName, element, opened() {} };
      const isTabShown = () => handle.isOpen() && shownTab === tab;
      tab.refusals = tabName === "strategies" ? editor.refusals : buildRefusals(asking.say, presses, element, isTabShown);
      tab.show = () => {
        for (const show of fields) show();
      };

      const refusalAt = (path) => el("div", { class: "refusal", "data-refusal": path });
      /** Shows a refusal of a request made now: at the field it names, else at `path`, a path or what
       * gives it as it is then. Settings may have been closed and opened again since. */
      const refusedAt = (path) => {
        const press = presses();
        return (text, refused) => {
          const refusals = drawer?.refusalsOf(tabName) ?? tab.refusals;
          return refusals.refuse(text, press, refused.field, typeof path === "function" ? path() : path);
        };
      };
      /** Gives a request of this tab. */
      const request = async (name, features, path) => {
        tab.refusals.clear();
        const answer = await give(name, features, refusedAt(path));
        showAll();
        return answer;
      };
      /** A change of a value or a member holds back the next tab until its answer. */
      const holdTab = async (answering) => {
        waiting += 1;
        const answer = await answering;
        waiting -= 1;
        drawer?.answered(answer.taken || answer.isHidden === true);
        showAll();
        return answer;
      };
      /** What every change made in this tab has, for buildAsking.
       * @param {string|(() => string)} path as of refusedAt
       * @param {{input: HTMLInputElement, text: string}} [typed] where it is a text the field takes back
       *   as the shack closes */
      const inTab = (path, typed) => ({
        isTypedWith: true,
        clear: tab.refusals.clear,
        refused: refusedAt(path),
        takeBack() {
          if (!typed || !drawer?.hasInTab(typed.input)) return false;
          typed.input.wsjtRustTakeBack(typed.text);
          return true;
        },
      });
      /** Gives a change of the value of this key, as the change `of` says, once those before it are
       * answered ('CL-073-01'); path and typed as of inTab. */
      const changeValue = (key, path, of, typed) => holdTab(asking.change(key, { ...inTab(path, typed), ...of }));
      /** Creates or deletes a member of a collection, whose list shows the refusal. */
      const changeMember = (name, collection, features) => holdTab(asking.changeMember(name, collection, features, inTab(collection)));
      const saveSetting = (name, given, typed) =>
        changeValue(name, name, { order: "revision", give: (_, request) => giveSetting(request, name, given) }, typed);

      /** Gives the changes of a list of buildList from this tab. */
      const listSetting = (list) => ({
        rows: list.rows,
        path: list.path,
        add: (entry) => changeValue(list.name, list.name, list.added(entry)),
        remove: (row) => changeValue(list.name, list.name, list.removed(row)),
        /** @param {object} row
         * @param {string} member that shows the refusal
         * @param {(entry: object) => object} changedEntry
         * @param {object} [typed] as of changeValue
         * @param {string} [field] what of the entry it changes, where that is not the whole member */
        change: (row, member, changedEntry, typed, field = member) =>
          changeValue(list.name, () => list.path(row, member), list.changed(row, field, changedEntry), typed),
      });
      /** The refusal of a field's own check. */
      const refuseOwn = (text, path) => {
        isOwnRefused = true;
        tab.refusals.refuse(text, presses(), path);
      };
      /** The number a text is; undefined, and refused, where it is none. */
      const numberOf = (text, label, path) => {
        const number = text === "" ? NaN : Number(text);
        if (Number.isFinite(number)) return number;
        refuseOwn(`${label} must be a number`, path);
        return undefined;
      };

      const isStale = (...names) => names.some((name) => shown?.stale.has(name));
      /** Marks what shows the values of these names; a control whose value is not known takes no
       * change, nor one that is held, for the reason `held`. */
      const markControl = (control, name, isKnown = value(name) !== undefined, held = null) => {
        setMark(control, "data-stale", isStale(name));
        setMark(control, "data-unknown", !isKnown);
        setDisabled(control, isKnown ? held : VALUE_NOT_KNOWN);
      };

      /** A control of one value. */
      const setting = (path, label, kind, options = {}) => {
        const [head, tail] = path.split(".");
        const read = () => (tail === undefined ? value(head) : value(head)?.[tail]);
        let control;
        let show;
        if (kind === "check") {
          control = el("input", { type: "checkbox", "data-setting": path });
          show = () => {
            control.checked = read() === true;
          };
        } else if (kind === "select") {
          control = el("select", { "data-setting": path });
          show = () => showChoice(control, options.choices(), read(), options.none ?? "none");
        } else {
          control = el("input", { type: "text", inputmode: kind === "number" ? "numeric" : undefined, "data-setting": path, size: options.size ?? "20" });
          const textOf = () => {
            const given = read();
            return given === undefined || given === null ? "" : Array.isArray(given) ? given.join(" ") : String(given);
          };
          const showText = keepField(control, textOf, (text) => {
            let given = text;
            if (kind === "list") given = text.split(/[\s,]+/).filter(Boolean).map((one) => one.toUpperCase());
            else if (text === "" && options.nullable) given = null;
            else if (kind === "number") given = numberOf(text, label, path);
            if (given === undefined) return false;
            saveSetting(path, given, { input: control, text });
            return true;
          });
          show = () => {
            showText();
            control.placeholder = read() === undefined ? NOT_KNOWN : read() === null ? "none" : "";
          };
        }
        if (kind === "check" || kind === "select") {
          control.addEventListener("change", () => {
            const given = kind === "check" ? control.checked : control.value === "" ? null : control.value;
            // It shows as changed once the settings give it.
            show();
            saveSetting(path, given);
          });
        }
        control.setAttribute("aria-label", label);
        setHelp(control, options.help ?? label);
        fields.push(() => {
          show();
          markControl(control, head, read() !== undefined);
        });
        return el("div", { class: "setting" }, el("label", { class: "field" }, `${label} `, control), refusalAt(path));
      };
      /** A line of text made of a value; of the value of `name` alone it says `label` not known. */
      const textOf = (name, label, text, ...others) => {
        const line = el("p", { class: "value-line", "data-value": name });
        fields.push(() => {
          const isKnown = value(name) !== undefined;
          setText(line, isKnown ? text(value(name)) : `${label} ${NOT_KNOWN}`);
          setMark(line, "data-stale", isStale(name, ...others));
          setMark(line, "data-unknown", !isKnown);
        });
        return line;
      };
      /** The rows of a list, of `membersNow` or of its entries, or that it is not known; `controls` make
       * a new member of it. */
      const listOf = (rows, name, label, membersNow, keyOf, build, ...controls) => {
        const unknown = el("p", { class: "value-line", text: `${label} ${NOT_KNOWN}` });
        fields.push(() => {
          const list = value(name);
          unknown.hidden = list !== undefined;
          setMark(rows, "data-stale", isStale(name));
          // A row with a text kept over a stop of the server waits for its list.
          const isWaiting = list === undefined && hasTypedText(rows);
          if (!isWaiting) keepRows(rows, list === undefined ? [] : membersNow(), keyOf, build);
          for (const control of rows.querySelectorAll("button, input")) setDisabled(control, isWaiting ? VALUE_NOT_KNOWN : null);
          for (const control of controls) markControl(control, name);
        });
        return el("div", {}, unknown, rows);
      };

      const contents = {
        shack: () => [
          setting("callsign", "Callsign", "text", { size: "12" }),
          el("p", { class: "note", text: "A change restarts the server" }),
          setting("grid_locator", "Grid locator", "text", { size: "8" }),
          setting("shack_continent", "Continent", "select", { choices: () => CONTINENTS.map((one) => ({ value: one, text: one.toUpperCase() })) }),
          setting("cq_words", "CQ words", "list", { help: "CQ words this station accepts although they name somebody else, such as TEST or NA, separated by spaces. A word that names nobody, such as POTA, needs no entry." }),
          setting("operator_callsign", "Operator", "text", { nullable: true, size: "12" }),
          setting("qso_comment", "Comments", "text", { nullable: true, size: "40" }),
          setting("retain_qso_comment", "Retain the comments", "check"),
          setting("retain_tx_power", "Retain Tx Power", "check"),
          setting("retain_propagation_mode", "Retain Propagation Mode", "check"),
        ],
        radio: radioContent,
        operating: () => [
          setting("answer_callers", "Answer callers", "select", { choices: () => [{ value: "after_cq", text: "After a CQ" }, { value: "always", text: "Always" }] }),
          setting("hold_tx", "Hold Tx Freq", "check"),
          setting("enable_ap", "Enable AP", "check"),
          setting("decode_depth", "Decode", "select", { choices: () => [{ value: "fast", text: "Fast" }, { value: "normal", text: "Normal" }, { value: "deep", text: "Deep" }] }),
          setting("super_fox_tolerance", "F Tol", "number"),
          setting("fox_verification_url", "OTP URL", "text", { size: "40" }),
          setting("display_settings.show_fox_codes", "Show OTP messages", "check"),
        ],
        wanted_and_contests: wantedContent,
        files: filesContent,
        psk_reporter: () => [
          setting("psk_spots_read", "Use PSK Reporter spots", "check"),
          setting("psk_spots_broker", "Broker", "text", { nullable: true }),
          setting("reception_reports_sent", "Enable PSK Reporter Spotting", "check"),
        ],
        strategies: () => {
          editor.openedAnew();
          fields.push(editor.show);
          return [el("p", { text: "The operating strategies and the contests' keys; a change of one selects nothing." }), editor.element];
        },
        display: () => [
          setting("display_settings.theme", "Theme", "select", { choices: () => ["dark", "day", "night"].map((one) => ({ value: one, text: one })) }),
          setting("display_settings.waterfall_rows", "Waterfall rows", "select", { choices: () => [{ value: "detailed", text: "Detailed" }, { value: "thin", text: "Thin" }, { value: "off", text: "Off" }] }),
          setting("display_settings.flatten", "Flatten", "check"),
          setting("display_settings.spectrum_line", "Spectrum line", "check"),
          setting("display_settings.distance_in_miles", "Distances in miles", "check"),
          setting("display_settings.tx_messages_to_rx_frequency", "Tx messages to Rx Frequency", "check"),
          setting("display_settings.alert_sound", "Alerts: sound", "check"),
          setting("display_settings.alert_notification", "Alerts: browser notification", "check"),
        ],
      };

      function radioContent() {
        const radioSelect = el("select", { "data-setting": "radio", "aria-label": "Radio" });
        setHelp(radioSelect, "The radio of the shack: Hamlib's rigs and the FlexRadio models.");
        const radioRefusal = refusalAt("radio");
        const NO_LIST = "The list of radios could not be read. Open another tab and then Radio again.";
        let radioList = null;
        let isListLost = false;
        let listsAsked = 0;
        // Each opening of the tab reads the list anew ('CL-003-08').
        tab.opened = async () => {
          listsAsked += 1;
          const mine = listsAsked;
          radioList = null;
          isListLost = false;
          setText(radioRefusal, "");
          let list = null;
          try {
            list = await ask(ui, "radio_list");
          } catch {
            // The field says so below.
          }
          if (mine !== listsAsked) return;
          radioList = list;
          isListLost = !list;
          if (isListLost) tab.refusals.refuse(NO_LIST, null, "radio");
          showAll();
        };
        const showRadio = () => {
          const named = value("radio");
          const list = radioList ?? (named ? [named] : []);
          const options = list.map((one) => ({
            value: `${one.kind}/${one.model}`,
            text: `${one.model} · ${one.slices_offered} slice${one.slices_offered === 1 ? "" : "s"}`,
            group: one.kind === "flex_radio" ? "FlexRadio" : "Hamlib",
          }));
          showChoice(radioSelect, options, named === undefined ? undefined : named ? `${named.kind}/${named.model}` : null, "Choose the radio");
          markControl(radioSelect, "radio");
          if (radioList === null) setDisabled(radioSelect, "The list of radios has not come");
          // It stays said while there is no list, also after the next request has cleared a refusal.
          if (isListLost && radioRefusal.textContent === "") setText(radioRefusal, NO_LIST);
        };
        fields.push(showRadio);
        radioSelect.addEventListener("change", () => {
          const entry = (radioList ?? []).find((one) => `${one.kind}/${one.model}` === radioSelect.value);
          showRadio();
          if (entry) saveSetting("radio", { model: entry.model, kind: entry.kind, slices_offered: entry.slices_offered });
        });

        const levelRows = el("div", { class: "table" });
        const levelsUnknown = el("p", { class: "value-line", text: `Levels ${NOT_KNOWN}` });
        const LEVEL_LISTS = ["audio_drives", "tx_powers", "tune_levels"];
        const DRIVE = Object.freeze({
          list: "audio_drives", member: "drive_db", act: "set_audio_drive", min: -40, max: 0,
          label: "Drive", name: "Audio drive (dB)", help: "below full scale",
        });
        const POWER = Object.freeze({
          list: "tx_powers", member: "power_pct", act: "set_tx_power", min: 1, max: 100,
          label: "Power", name: "Output power (%)", help: "of the radio's highest",
        });
        /** The field of the drive or the power of a band. After Enter and once left it shows the value
         * in use, never the text typed. */
        const levelField = (band, { list, member, act, min, max, label, name, help }) => {
          const path = `${list}.${band}`;
          const input = el("input", { type: "number", min: String(min), max: String(max), size: "5", "data-setting": path, "aria-label": `${name} on ${band}` });
          setHelp(input, `${name} on ${band}, ${help}.`);
          const own = () => String((value(list) ?? []).find((one) => one.band === band)?.[member] ?? "");
          // A text that is no number has the value "": where the field showed no value, the browser
          // tells of no change.
          const tellNoNumber = () => {
            if (input.validity.badInput) input.dispatchEvent(new document.defaultView.Event("change"));
          };
          input.addEventListener("keydown", (event) => {
            if (event.key === "Enter") tellNoNumber();
          });
          input.addEventListener("blur", tellNoNumber);
          const give = (text, isStep) => {
            const number = text === "" ? NaN : Number(text);
            const giveLevel = (_, request) => request(act, { band, [member]: number });
            if (Number.isInteger(number)) changeValue(path, path, { isAtOnce: isStep, give: giveLevel });
            else refuseOwn(`${label} must be a whole number`, path);
          };
          const show = keepField(input, own, give, true);
          return {
            label: el("label", {}, `${label} `, input),
            refusal: refusalAt(path),
            /** `held` is why the field takes no change, else null; a text typed is then not given.
             * While the server stops it stays: only after the new start does `held` count. */
            show(held) {
              if (held !== null && !isStopping()) input.wsjtRustDrop();
              show();
              markControl(input, list, undefined, held);
            },
          };
        };
        const levelRow = (band) => {
          const drive = levelField(band, DRIVE);
          const power = levelField(band, POWER);
          const tuneLevel = el("span");
          const element = el("div", { class: "table-row", "data-band": band }, el("span", { class: "mono", text: band }), drive.label, power.label, tuneLevel, drive.refusal, power.refusal);
          return {
            element,
            show() {
              const isAutomatic = value("level_mode") === "automatic";
              drive.show(isAutomatic ? `The shack sets the audio drive on ${band} itself while the levels are set automatically.` : null);
              power.show(null);
              const level = (value("tune_levels") ?? []).find((one) => one.band === band)?.drive_db;
              setText(tuneLevel, Number.isFinite(level) ? `Tune ${level} dB` : "");
            },
          };
        };
        fields.push(() => {
          const bandsOf = (name) => (value(name) ?? []).map((one) => one.band);
          // After a new start the twin gives its bands later than the settings theirs: a row with a
          // text or a reason kept over it stays.
          const hasReason = (row) => [...row.querySelectorAll("[data-refusal]")].some((one) => one.textContent !== "");
          const kept = [...levelRows.children].filter((row) => hasTypedText(row) || hasReason(row)).map((row) => row.dataset.band);
          const bands = [...new Set([...bandsOf("tx_powers"), ...bandsOf("audio_drives"), ...bandsOf("tune_levels"), ...kept])];
          levelsUnknown.hidden = LEVEL_LISTS.every((name) => value(name) !== undefined);
          setMark(levelRows, "data-stale", isStale(...LEVEL_LISTS));
          keepRows(levelRows, bands, (band) => band, levelRow);
        });

        const keyOf = (row) => `${row.operating_mode.toUpperCase()} ${row.band} ${row.dial_frequency}`;
        const NOT_A_FREQUENCY = "Frequency must be a number in MHz";
        /** The whole Hz of a text in MHz, rounded to the nearest; undefined, and refused, where the
         * text is no number. */
        const hzOf = (text, path) => {
          const mhz = text === "" ? NaN : Number(text);
          if (Number.isFinite(mhz)) return Math.round(mhz * 1e6);
          refuseOwn(NOT_A_FREQUENCY, path);
          return undefined;
        };
        /** The working frequency of a row as the settings have it, also while they have taken a change of
         * it and not given it back. */
        const frequencyOf = (row) => (row.taken && (row.taken.of === row.entry || isBehind()) ? row.taken.entry : row.entry);
        const giveDial = (row, dialFrequency) => async (_, request) => {
          const before = frequencyOf(row);
          const frequency = { ...before, dial_frequency: dialFrequency };
          const of = row.entry;
          frequencies.given(row, frequency);
          const answer = await request("update_entry", { collection: "working_frequencies", ...revisionOf("revision"), key: keyOf(before), frequency });
          if (answer.taken && isSame(row.entry, of)) row.taken = { of: row.entry, entry: frequency };
          return answer;
        };
        const frequencyRow = () => {
          let row = null;
          const path = () => `working_frequencies[${row.at + 1}].dial_frequency`;
          const text = el("span");
          const dialInput = el("input", { type: "text", size: "11" });
          const refusal = refusalAt("");
          const showDial = keepField(dialInput, () => (row ? megahertz(row.entry.dial_frequency) : ""), (typed) => {
            const dialFrequency = hzOf(typed, path());
            if (dialFrequency === undefined) return false;
            const change = { order: "revision", give: giveDial(row, dialFrequency) };
            changeValue(`working_frequencies/${row.key}`, path, change, { input: dialInput, text: typed });
            return true;
          });
          const remove = button(document, "Delete", "Deletes this working frequency.", { "data-act": "delete_entry", "data-choice": "working_frequencies" }, () => {
            changeMember("delete_entry", "working_frequencies", () => ({ key: keyOf(frequencyOf(row)) }));
          });
          return {
            element: el("div", { class: "table-row mono" }, text, dialInput, remove, refusal),
            show(next) {
              row = next;
              setText(text, `${words("operating_mode", row.entry.operating_mode)} ${row.entry.band}`);
              // Its place names the field.
              setMark(dialInput, "data-setting", path());
              setMark(dialInput, "aria-label", `Dial frequency of ${keyOf(row.entry)} in MHz`);
              setMark(refusal, "data-refusal", path());
              showDial();
            },
          };
        };
        const newMode = el("select", { "aria-label": "Mode of the new working frequency" });
        showChoice(newMode, [{ value: "ft8", text: "FT8" }, { value: "ft4", text: "FT4" }], "ft8");
        const newBand = el("input", { type: "text", size: "6", "aria-label": "Band of the new working frequency" });
        const newDial = el("input", { type: "text", size: "11", "aria-label": "Dial frequency in MHz" });
        newMemberFields.push(newBand, newDial);
        const addFrequency = button(document, "Add", "Adds the working frequency.", { "data-act": "create_entry", "data-choice": "working_frequencies" }, async () => {
          const typed = [newBand.value, newDial.value];
          const dialFrequency = hzOf(newDial.value.trim(), "working_frequencies");
          if (dialFrequency === undefined) return;
          const frequency = { operating_mode: newMode.value, band: newBand.value.trim().toLowerCase(), dial_frequency: dialFrequency };
          const answer = await changeMember("create_entry", "working_frequencies", () => ({ frequency }));
          if (answer.taken) emptyFields([newBand, newDial], typed);
        });
        const resetFrequencies = button(document, "Reset", "Puts WSJT-X's working frequencies in the place of these.", { "data-act": "reset_frequencies" }, async () => {
          const giveReset = (_, request) => request("reset_frequencies", revisionOf("revision"));
          await asking.change(null, { ...inTab("working_frequencies"), order: "revision", give: giveReset });
          showAll();
        });
        const frequencyRows = listOf(el("div", { class: "table" }), "working_frequencies", "Working frequencies", frequencies.rows, (row) => row.key, frequencyRow, addFrequency, resetFrequencies);
        const endpointChoices = (direction) => () =>
          (value("audio_endpoints") ?? [])
            .filter((one) => one.direction === direction)
            .map((one) => ({ value: one.id, text: `${one.label ?? one.name}${one.present ? "" : " · not present"}${one.radio_model ? ` · ${one.radio_model}` : ""}` }));
        return [
          el("div", { class: "setting" }, el("label", { class: "field" }, "Radio ", radioSelect), radioRefusal),
          setting("gui_client", "GUIClient", "text", { nullable: true }),
          setting("flex_radio_address", "FlexRadio address", "text", { nullable: true }),
          setting("flex_discovery_address", "Address of its announcements", "text", { nullable: true }),
          setting("flex_register_port", "Registration port", "number", { nullable: true }),
          setting("split", "Split operation", "select", { choices: () => [{ value: "no_split", text: "None" }, { value: "rig", text: "Rig" }, { value: "fake_it", text: "Fake It" }] }),
          el("h4", { text: "Levels" }),
          textOf("level_mode", "Level mode", (mode) => (mode ? `Levels set ${words("level_mode", mode)}` : "")),
          textOf("tone_level", "Tune tone", (tone) => (Number.isFinite(tone) ? `Tune tone ${tone} dB` : "")),
          textOf("result", "Last level finding", (result) => {
            const parts = [];
            if (value("finding") === true) parts.push("Finding the level");
            if (result) parts.push(`Last level finding: ${words("result", result)}`);
            const warnings = value("warnings") ?? [];
            if (warnings.length > 0) parts.push(`Warnings: ${warnings.map((one) => words("warnings", one)).join(", ")}`);
            return parts.join(" · ");
          }, "finding"),
          levelsUnknown,
          levelRows,
          setting("remember_tune_level", "Remember the Tune levels", "check"),
          el("h4", { text: "Working frequencies" }),
          frequencyRows,
          el("div", { class: "row" }, newMode, newBand, newDial, addFrequency, resetFrequencies),
          refusalAt("working_frequencies"),
          el("h4", { text: "Audio" }),
          setting("input_audio_endpoint", "Soundcard input", "select", { choices: endpointChoices("input") }),
          setting("output_audio_endpoint", "Soundcard output", "select", { choices: endpointChoices("output") }),
          textOf("audio_endpoint_failure", "Audio inputs and outputs", (failure) => (failure ? `The list failed: ${words("audio_endpoint_failure", failure)}` : "")),
          button(document, "Refresh", "Reads the audio inputs and outputs of the PC anew.", { "data-control": "refresh_audio", "data-act": "list_audio_endpoints" }, () =>
            request("list_audio_endpoints", {}, "audio_endpoints"),
          ),
          refusalAt("audio_endpoints"),
        ];
      }

      function wantedContent() {
        const newWanted = el("input", { type: "text", size: "14", "aria-label": "Wanted callsign or pattern", "data-act": "create_entry", "data-choice": "wanted_list" });
        newMemberFields.push(newWanted);
        const addWanted = button(document, "Add", "Adds the entry to the wanted list.", { "data-act": "create_entry", "data-choice": "wanted_list" }, async () => {
          const typed = newWanted.value;
          const pattern = typed.trim().toUpperCase();
          if (!pattern) return;
          const answer = await changeMember("create_entry", "wanted_list", () => ({ wanted: { pattern, added_utc_ms: 0 } }));
          if (answer.taken) emptyFields([newWanted], [typed]);
        });
        newWanted.addEventListener("keydown", (event) => {
          if (event.key === "Enter" && !event.repeat) addWanted.click();
        });
        const wantedRow = (pattern) => ({
          element: el(
            "li",
            {},
            el("span", { text: pattern }),
            button(document, "Delete", `Deletes ${pattern} from the wanted list.`, { "data-act": "delete_entry", "data-choice": "wanted_list" }, () =>
              changeMember("delete_entry", "wanted_list", () => ({ key: pattern })),
            ),
          ),
          show() {},
        });
        const wantedRows = listOf(el("ul", { class: "entries mono" }), "wanted_list", "Wanted list", () => value("wanted_list"), (entry) => entry.pattern, wantedRow, newWanted, addWanted);
        const contestFile = el("input", { type: "file", accept: ".json,application/json", "aria-label": "Contest file" });
        contestFile.addEventListener("change", async () => {
          const file = contestFile.files?.[0];
          contestFile.value = "";
          if (!file) return;
          const press = presses();
          let contests = null;
          try {
            const read = JSON.parse(await file.text());
            contests = Array.isArray(read) ? read : read.contests;
          } catch {
            // Refused below.
          }
          if (Array.isArray(contests)) request("replace_contest_file", { contests }, "contests");
          else tab.refusals.refuse("The file is no contest file: JSON of its contests.", press, "contests");
        });
        return [
          el("h4", { text: "Wanted list" }),
          wantedRows,
          el("div", { class: "row" }, newWanted, addWanted),
          refusalAt("wanted_list"),
          el("h4", { text: "Most-wanted list" }),
          textOf("most_wanted_list_in_use", "Most-wanted list", (list) =>
            [`Most-wanted list ${list ? `of ${list.date}` : "none"}`, value("most_wanted_attribution")].filter(Boolean).join(" · "),
            "most_wanted_attribution",
          ),
          button(document, "Update", "Fetches Club Log's most-wanted list anew.", { "data-act": "update_most_wanted" }, () =>
            request("update_most_wanted", {}, "most_wanted_list_in_use"),
          ),
          refusalAt("most_wanted_list_in_use"),
          el("h4", { text: "Contest file" }),
          textOf("contest_names", "Contests", (contests) => contests.map((one) => one.name).join(" · ") || "No contests"),
          el("label", { class: "field" }, "Replace ", contestFile),
          button(document, "Use the shipped file", "Puts the contest file the program ships with in use.", { "data-act": "use_shipped_contests" }, () =>
            request("use_shipped_contests", {}, "contests"),
          ),
          refusalAt("contests"),
        ];
      }

      function filesContent() {
        fields.push(showImportControl);
        /** Gives an export and its file; its refusal shows in the result line. */
        const exportFile = async (name, features, fileName) => {
          tab.refusals.clear();
          const answer = await give(name, features);
          if (answer.taken) ask(ui, "save_file", { name: fileName, text: answer.features.text });
        };
        const exportAdif = button(document, "Export ADIF", "Gives every record of the shack log as an ADIF file.", { "data-control": "export_adif", "data-act": "export_log" }, () =>
          exportFile("export_log", {}, EXPORT_FILES.ADIF),
        );
        const cabrilloContest = el("select", { "aria-label": "Contest of the Cabrillo file" });
        fields.push(() => {
          const contests = value("contest_names") ?? [];
          const kept = contests.find((one) => one.id === cabrilloContest.value) ?? contests[0];
          const options = contests.map((one) => ({ value: one.id, text: one.name }));
          showChoice(cabrilloContest, options, value("contest_names") === undefined ? undefined : (kept?.id ?? null));
          markControl(cabrilloContest, "contest_names");
        });
        const exportCabrillo = button(document, "Export Cabrillo", "Gives the Cabrillo file of the contest chosen.", { "data-control": "export_cabrillo", "data-act": "export_cabrillo" }, () => {
          if (cabrilloContest.value) exportFile("export_cabrillo", { contest_id: cabrilloContest.value }, EXPORT_FILES.CABRILLO);
        });
        const header = el("div", { class: "grid" });
        /** Gives the whole header with these changes, each the text of one field. */
        const giveHeader = (changes, request) => {
          const whole = { ...wholeOf("cabrillo_header") };
          for (const { field, text } of changes) {
            if (text === "") delete whole[field];
            else whole[field] = text;
          }
          return giveWhole(request, "cabrillo_header", whole);
        };
        for (const [name, label] of CABRILLO_FIELDS) {
          const path = `cabrillo_header.${name}`;
          const input = el("input", { type: "text", size: "18", "data-setting": path, "aria-label": label });
          const show = keepField(input, () => value("cabrillo_header")?.[name] ?? "", (text) => {
            changeValue("cabrillo_header", path, { field: name, text, order: "revision", give: giveHeader }, { input, text });
          });
          fields.push(() => {
            show();
            markControl(input, "cabrillo_header");
          });
          header.append(el("div", {}, el("label", { class: "field" }, `${label} `, input), refusalAt(path)));
        }
        const targets = listSetting(udpTargets);
        const targetRow = () => {
          let row = null;
          const path = (member) => targets.path(row, member);
          const shows = [];
          const text = (member, label, size, isNumber) => {
            const input = el("input", { type: "text", inputmode: isNumber ? "numeric" : undefined, size, "aria-label": label });
            const show = keepField(input, () => String(row?.entry[member] ?? ""), (typed) => {
              const given = isNumber ? numberOf(typed, label, path(member)) : typed === "" ? null : typed;
              if (given === undefined) return false;
              targets.change(row, member, (entry) => ({ ...entry, [member]: given }), { input, text: typed });
              return true;
            });
            shows.push(() => {
              setMark(input, "data-setting", path(member));
              show();
            });
            return el("label", {}, `${label} `, input);
          };
          const box = (attributes, isChecked, giveChecked) => {
            const control = el("input", { type: "checkbox", ...attributes });
            const show = () => {
              control.checked = isChecked();
            };
            control.addEventListener("change", () => {
              const checked = control.checked;
              show();
              giveChecked(checked);
            });
            shows.push(show);
            return control;
          };
          const enabled = box({ "aria-label": "Enabled" }, () => row.entry.enabled === true, (checked) =>
            targets.change(row, "enabled", (entry) => ({ ...entry, enabled: checked })),
          );
          shows.push(() => setMark(enabled, "data-setting", path("enabled")));
          const messages = el("span", { class: "messages" });
          for (const message of UDP_MESSAGES) {
            const isSent = (entry, one) => (entry.messages ?? []).includes(one);
            const withMessage = (entry, isOn) => ({ ...entry, messages: UDP_MESSAGES.filter((one) => (one === message ? isOn : isSent(entry, one))) });
            const control = box({ "aria-label": message }, () => isSent(row.entry, message), (checked) =>
              targets.change(row, "messages", (entry) => withMessage(entry, checked), undefined, `messages.${message}`),
            );
            messages.append(el("label", {}, control, ` ${message.replaceAll("_", " ")}`));
          }
          const remove = button(document, "Delete", "Deletes this external log.", { "data-control": "delete" }, () => targets.remove(row));
          const refusals = ["address", "port", "enabled", "messages", "multicast_ttl", "multicast_interface"].map((member) => {
            const refusal = refusalAt("");
            shows.push(() => setMark(refusal, "data-refusal", path(member)));
            return refusal;
          });
          return {
            element: el(
              "div",
              { class: "table-row" },
              text("address", "Address", "16"),
              text("port", "Port", "6", true),
              el("label", {}, enabled, " enabled"),
              messages,
              text("multicast_ttl", "TTL", "4", true),
              text("multicast_interface", "Interface", "12"),
              remove,
              ...refusals,
            ),
            show(next) {
              row = next;
              for (const show of shows) show();
            },
          };
        };
        const addTarget = button(document, "Add an external log", "Adds an external log at 127.0.0.1:2237.", { "data-control": "save" }, () =>
          targets.add({ address: "127.0.0.1", port: 2237, enabled: true, messages: ["heartbeat", "status", "decode", "qso_logged", "logged_adif", "close"], multicast_ttl: 1 }),
        );
        const udpRows = listOf(el("div", { class: "table" }), "udp_targets", "External logs", targets.rows, (row) => row.key, targetRow, addTarget);

        const LOCATIONS = "lotw_station_locations";
        const LOCATION_MEMBERS = [
          { member: "callsign", label: "Callsign", size: "12", given: (text) => text.trim().toUpperCase() },
          { member: "name", label: "Station location", size: "24", given: (text) => text.trim() },
        ];
        const locations = listSetting(stationLocations);
        const locationRow = () => {
          let row = null;
          const path = (member) => locations.path(row, member);
          const fieldsOfRow = LOCATION_MEMBERS.map(({ member, label, size, given }) => {
            const input = el("input", { type: "text", size, "aria-label": label });
            const refusal = refusalAt("");
            const show = keepField(input, () => row?.entry[member] ?? "", (text) => {
              locations.change(row, member, (entry) => ({ ...entry, [member]: given(text) }), { input, text });
            });
            return { member, label: el("label", {}, `${label} `, input), input, refusal, show };
          });
          const remove = button(document, "Delete", "Deletes this station location.", { "data-act": "save_shack", "data-control": "delete", "data-choice": LOCATIONS }, () =>
            locations.remove(row),
          );
          return {
            element: el("div", { class: "table-row" }, ...fieldsOfRow.map((one) => one.label), remove, ...fieldsOfRow.map((one) => one.refusal)),
            show(next) {
              row = next;
              for (const { member, input, refusal, show } of fieldsOfRow) {
                setMark(input, "data-setting", path(member));
                setMark(refusal, "data-refusal", path(member));
                show();
              }
            },
          };
        };
        const newLocationFields = [
          el("input", { type: "text", size: "12", "aria-label": "Callsign of the new station location" }),
          el("input", { type: "text", size: "24", "aria-label": "Name of the new station location" }),
        ];
        setHelp(newLocationFields[1], "The name of the station location as TQSL lists it.");
        newMemberFields.push(...newLocationFields);
        const addLocation = button(document, "Add", "Adds the station location of a callsign.", { "data-act": "save_shack", "data-control": "add", "data-choice": LOCATIONS }, async () => {
          const typed = newLocationFields.map((field) => field.value);
          const answer = await locations.add(Object.fromEntries(LOCATION_MEMBERS.map(({ member, given }, at) => [member, given(typed[at])])));
          if (answer.taken) emptyFields(newLocationFields, typed);
        });
        const locationRows = listOf(el("div", { class: "table" }), LOCATIONS, "Station locations", locations.rows, (row) => row.key, locationRow, ...newLocationFields, addLocation);
        const logsWithoutLocation = el("ul", { class: "entries", "data-value": "logs_without_station_location" });
        fields.push(() => {
          setRows(
            logsWithoutLocation,
            (value("logs_without_station_location") ?? []).map((log) => ({
              key: log.callsign,
              content: log,
              build: () => el("li", { "data-callsign": log.callsign, text: `${log.callsign}: no station location · ${log.not_sent} QSOs not uploaded` }),
            })),
          );
        });
        // WSJT-X has no log record list here. Show the contacts TQSL cannot sign so the operator
        // can check the certificate, station location, band and mode for the affected contacts.
        const logsNotSigned = el("div", { "data-value": "lotw_not_signed" });
        const notSigned = el(
          "div",
          {},
          el("h5", { text: "QSOs TQSL cannot sign" }),
          logsNotSigned,
          el("p", {
            class: "note",
            "data-text": "lotw_not_signed_checks",
            text:
              "The shack does not know which of these is the reason. Check in TQSL: that the callsign certificate of the callsign is there, " +
              "and that its dates cover the QSO; that TQSL knows the band and the mode; and the callsign and the locator of the station location.",
          }),
        );
        /** The lines of one callsign log: its QSOs given, then how many more it has. */
        const notSignedLines = ({ count }, qsos) => {
          if (qsos === null) return [`QSOs ${NOT_KNOWN}`];
          const lines = qsos.map((qso) => [qso.call, qso.qso_date, qso.time_on, qso.band ?? "no band", qso.mode].join(" · "));
          return count > qsos.length ? [...lines, `and ${count - qsos.length} more`] : lines;
        };
        fields.push(() => {
          const logs = value("lotw_not_signed") ?? [];
          const given = value("lotw_not_signed_qs_os");
          notSigned.hidden = logs.length === 0;
          setRows(
            logsNotSigned,
            logs.map((log) => {
              const lines = notSignedLines(log, given?.filter((qso) => qso.callsign === log.callsign) ?? null);
              return {
                key: log.callsign,
                content: lines,
                build: () => el("div", { "data-callsign": log.callsign }, el("p", { text: log.callsign }), el("ul", { class: "entries mono" }, ...lines.map((text) => el("li", { text })))),
              };
            }),
          );
        });
        return [
          el("h4", { text: "Log" }),
          el("label", { class: "field" }, "Import a log ", importFile),
          importResult,
          importLogs,
          importFaults,
          refusalAt("log_import"),
          exportAdif,
          el("div", { class: "row" }, cabrilloContest, exportCabrillo),
          el("h4", { text: "Cabrillo header" }),
          header,
          el("h4", { text: "Country file" }),
          textOf("country_file_status", "Country file", (status) =>
            status ? `Country file ${status.version ?? ""} · ${words("country_file_status", status.source)} · ${status.dxcc_entity_count} DXCC entities` : `Country file ${NOT_KNOWN}`,
          ),
          button(document, "Update", "Fetches AD1C's country file anew.", { "data-act": "update_country_file" }, () =>
            request("update_country_file", {}, "country_file_status"),
          ),
          refusalAt("country_file_status"),
          el("h4", { text: "External logs" }),
          udpRows,
          addTarget,
          refusalAt("udp_targets"),
          el("h4", { text: "Operator link" }),
          textOf("web_bind", "Listener", (bind) => `Listens at ${bind ?? NOT_KNOWN}`),
          textOf("web_origin", "Origin", (origin) => `Origin ${origin ?? "that of the listener"}`),
          el("h4", { text: "Settings directory" }),
          setting("settings_directory", "Settings directory", "text", { nullable: true, size: "40" }),
          el("p", { class: "note", text: "Takes effect at the next start of the server." }),
          el("h4", { text: "Upload to LoTW" }),
          setting("tqsl_path", "TQSL path", "text", { nullable: true, size: "40" }),
          el("h5", { text: "Station locations" }),
          locationRows,
          el("div", { class: "row" }, el("label", {}, "Callsign ", newLocationFields[0]), el("label", {}, "Station location ", newLocationFields[1]), addLocation),
          refusalAt(LOCATIONS),
          el("p", { class: "note", text: "The QSOs of a callsign without a station location are not uploaded." }),
          logsWithoutLocation,
          notSigned,
        ];
      }

      const [, title] = SECTIONS.find(([name]) => name === tabName);
      element.append(el("h3", { text: title }), ...contents[tabName]());
      return tab;
    }

    const closing = () => {
      asked = null;
      if (importHold === "read") importHold = null;
      shownTab.refusals.leave();
      editor.closed();
      askSection(null);
    };
    const handle = openOverlay(ui, { name: "settings", title: "Settings", halt: haltButton(document, give), closing }, [lineText, nav, place]);
    // A text kept over a stop of the server may stand in a tab that is not shown.
    handle.element.wsjtRustIsEdited = () => [...built.values()].some((tab) => hasTypedText(tab.element));
    handle.element.wsjtRustHoldsLoad = () => newMemberFields.some((field) => field.value.trim() !== "");
    /** Whether a field stands in one of its tabs. */
    handle.hasInTab = (input) => handle.isOpen() && [...built.values()].some((tab) => tab.element.contains(input));
    handle.element.wsjtRustDrop = () => {
      for (const { element } of built.values()) dropTypedText(element);
      for (const field of newMemberFields) field.value = "";
    };
    handle.open = open;
    handle.shows = (name) => handle.isOpen() && shownTab?.name === name;
    /** A field of the editor has refused its text itself. */
    handle.refusedOwn = () => {
      isOwnRefused = true;
    };
    handle.show = showValues;
    /** The section of the tab shown; null once Settings is closed. */
    handle.sectionShown = () => (handle.isOpen() ? shownTab.name : null);
    /** The refusals of a tab; undefined where it has not been opened since Settings opened. */
    handle.refusalsOf = (name) => built.get(name)?.refusals;
    /** The answer to a change has come. */
    handle.answered = (isTaken) => {
      if (!handle.isOpen()) return;
      if (!isTaken) asked = null;
      proceed();
    };
    handle.connected = () => shownTab.opened();
    showTab(first);
    proceed();
    buttons.get(first).focus();
    return handle;
  }

  // --- The editor of the operating strategies ('CL-097-12'), in Settings' tab strategies ---------
  /** Builds the editor. It is there from the start, not only while Settings shows it: what waits in it
   * is given also after Settings has closed. */
  function buildEditor() {
    const LIST = "operating_strategies";
    const KINDS = Object.freeze({
      strategy: { values: "operating_strategies", revision: "strategies_revision", collection: "operating_strategies", keyOf: (one) => one.name },
      contest: { values: "contests", revision: "revision", collection: "contest_keys", keyOf: (one) => one.id },
    });
    const list = el("div", { class: "strategy-list", role: "list" });
    const form = el("div", { class: "strategy-form" });
    const listReason = el("div", { class: "refusal", "data-refusal": LIST });
    const element = el("div", { class: "editor-place" }, listReason, el("div", { class: "editor" }, list, form));

    const isBuiltIn = (name) => BUILT_INS.includes(name);
    const firstEntry = () => ({ kind: "strategy", key: "Default" });
    /** The entry shown, { kind, key, last }: a rename taken gives it its new key, and `last` is what
     * the settings gave of it last. */
    let entry = firstEntry();

    /** What waits to be given, in order: { act: "change"|"copy"|"delete"|"reset", entry, press, order }.
     * A change has beside these its path, its group, the `next` value, undefined for none, the text it
     * was typed as, the paths of the values it takes away, and its state: waiting, given, taken or
     * refused, which a failure is too. */
    const steps = [];
    let stepsMade = 0;
    /** The place of the first step in the order of its revision, while it waits there. */
    let place = null;
    /** The step whose answer is awaited. */
    let given = null;
    /** The request taken whose values the settings have not given yet. */
    let awaited = null;
    /** What stands at the controls of the entry shown beside the settings' values, by path in the order
     * it was made: the changes, and the texts a field refused itself. */
    const edits = new Map();
    const faults = new Map();
    /** The one reason of each group: { text, at, path, order } with the place it shows at. */
    const reasons = new Map();
    let listText = "";
    /** The refusal that came last, and the press it is of. */
    let lastRefused = null;
    /** The reason the result line shows while Settings does not show the editor. */
    let said = null;
    /** The entry or the copy asked for last, { isCopy, isThere, open }, while a change waits. */
    let wanted = null;

    const isKnown = () => value("operating_strategies") !== undefined && value("contests") !== undefined;
    const isStale = () => link.isStale || ["operating_strategies", "contests"].some((name) => shown?.stale.has(name));
    const isFresh = () => isKnown() && !isStale();
    const isBusy = () => given !== null || steps.length > 0;
    const isShown = () => drawer?.shows("strategies") === true;

    const inSettings = ({ kind, key }) => (value(KINDS[kind].values) ?? []).find((one) => KINDS[kind].keyOf(one) === key);
    /** An entry as the settings hold it. One that was renamed is not among their values until those
     * after the answer have come: it is then as it was last. */
    function currentOf(one) {
      const found = inSettings(one);
      if (found) one.last = found;
      const isAwaited = isKnown() && (isBusy() || awaited !== null || !isFresh());
      return found ?? (isAwaited ? one.last : undefined);
    }
    /** An entry with these changes; null where it is not there. */
    function draftOf(one, changes) {
      const current = currentOf(one);
      if (!current) return null;
      const draft = structuredClone(current);
      for (const { path, next, without } of changes) {
        for (const taken of without) setAt(draft, taken, undefined);
        setAt(draft, path, next);
      }
      return draft;
    }

    // --- What is given, one after the other ---
    /** Whether the values after the last request taken are there. */
    function hasCome() {
      if (!isFresh()) return false;
      const { kind, revision, values, isLost } = awaited;
      return isLost || (revision === undefined ? value(kind.values) !== values : value(kind.revision) > revision);
    }

    /** Goes on with what can go on now. */
    function goOn() {
      if (awaited !== null && hasCome()) {
        awaited = null;
        for (const [path, { state }] of edits) if (state === "taken") edits.delete(path);
      }
      followRename();
      if (isStopping()) giveUp();
      if (given === null && awaited === null && place === null && isFresh() && steps.length > 0) {
        place = { give: giveNext };
        orders.enter(revisionOfStep(steps[0]), place);
      }
      if (!isBusy() && wanted?.isThere()) {
        const { open } = wanted;
        wanted = null;
        open();
      }
      if (isBusy()) return;
      if (!isShown()) dropRefused();
      releaseSection();
    }

    const revisionOfStep = (step) => KINDS[step.entry.kind].revision;
    /** The turn of the first step has come. Where the socket was lost meanwhile the step takes a place
     * anew once the settings' values are there again. */
    function giveNext() {
      place = null;
      return isFresh() ? giveStep(steps.shift()) : undefined;
    }
    /** Drops the steps that wait, and gives them. */
    function dropSteps() {
      if (place !== null) orders.leave(place);
      place = null;
      return steps.splice(0);
    }

    function enqueue(step) {
      // One that waits is no next request for a reason that shows, but for that of its own group
      // ('CL-073-01').
      if (!isBusy() && awaited === null && isFresh() && orders.isFree(revisionOfStep(step))) {
        asking.say("");
        said = null;
        listText = "";
      } else if (step.act === "change") clearSaid(step.group);
      steps.push(step);
      goOn();
      show();
    }
    const stepOf = (act, of = entry) => ({ act, entry: of, press: presses(), order: (stepsMade += 1) });

    async function giveStep(step) {
      given = step;
      const kind = KINDS[step.entry.kind];
      const features = { collection: kind.collection, ...revisionOf(kind.revision) };
      const sent = { kind, revision: features.expected_revision, values: value(kind.values) };
      let name = "delete_entry";
      let carried = [];
      if (step.act === "change") {
        name = "update_entry";
        carried = [...edits.values()].filter((one) => one.state === "refused" && one.group === step.group);
        step.state = "given";
        const whole = draftOf(step.entry, [...carried, step]);
        features.key = step.entry.key;
        if (step.entry.kind === "strategy") features.operating_strategy = whole;
        else {
          const { ranking_keys, auto_keys, highlights, operator_alert_sound } = whole;
          features.contest_keys = { ranking_keys, auto_keys, highlights, ...(operator_alert_sound ? { operator_alert_sound } : {}) };
        }
      } else if (step.act === "copy") {
        name = "create_entry";
        features.operating_strategy = { ...structuredClone(currentOf(step.entry)), name: `${step.entry.key} copy` };
      } else {
        features.key = step.entry.key;
        if (step.act === "reset" && step.entry === entry) dropRefused();
      }
      let refusal = null;
      const answer = await give(name, features, (text, { field, code }) => {
        refusal = { text, field, isUnanswered: code === "noAnswer" };
      }, true);
      given = null;
      let isHidden = false;
      if (answer.taken) {
        awaited = { ...sent, isLost: link.isStale };
        take(step, carried, features.operating_strategy?.name);
      } else isHidden = refuse(step, refusal);
      goOn();
      drawer?.answered(answer.taken || isHidden);
      showAll();
    }

    function take(step, carried, name) {
      if (step.act === "copy") {
        const copy = { kind: "strategy", key: name };
        wanted ??= { isCopy: false, isThere: () => inSettings(copy) !== undefined, open: () => openEntry(copy) };
      }
      if (step.act === "delete") {
        // A change made after the Delete goes with the strategy, and so does a Copy of it.
        steps.splice(0, steps.length, ...steps.filter((one) => one.entry !== step.entry));
        if (entry === step.entry) {
          if (wanted?.isCopy) wanted = null;
          openEntry(firstEntry());
        }
      }
      if (step.act !== "change") return;
      for (const one of [...carried, step]) one.state = "taken";
      if (reasons.get(step.group)?.order <= step.order) reasons.delete(step.group);
      clearSaid(step.group);
      if (step.path === "name") {
        step.entry.last = { ...step.entry.last, name };
        step.entry.key = name;
      }
    }

    /** Whether the refusal of this step shows nowhere, and so holds back no tab ('CL-227-01'). */
    function refuse(step, { text, field, isUnanswered }) {
      wanted = null;
      lastRefused = { press: step.press, text };
      if (step.act !== "change") {
        refuseAtList(text);
        return false;
      }
      step.state = "refused";
      step.isUnanswered = isUnanswered;
      if (step.isDropped) asking.say(text);
      followRename();
      // Changed again, or taken away by a choice, meanwhile: the reason is of a value that is gone.
      if (edits.get(step.path) !== step) return step.isDropped !== true;
      if (isFresh() && !inSettings(step.entry)) {
        edits.delete(step.path);
        refuseAtList(text);
        return false;
      }
      if (!(reasons.get(step.group)?.order > step.order)) {
        reasons.set(step.group, { text, at: placeOf(field, step.path), path: step.path, order: step.order });
      }
      if (!isShown()) said = { group: step.group, shown: asking.say(text) };
      return false;
    }
    /** The reason of this group in the result line goes. */
    function clearSaid(group) {
      if (said?.group !== group) return;
      said.shown.clear();
      said = null;
    }
    function refuseAtList(text) {
      if (isShown()) listText = text;
      else asking.say(text);
    }

    /** What still waits when the server stops is never given ('CL-097-12'). */
    function giveUp() {
      const isCopyWanted = wanted?.isCopy === true;
      if (steps.length === 0 && !isCopyWanted) return;
      for (const step of dropSteps()) refuse(step, { text: NO_ANSWER, isUnanswered: false });
      if (isCopyWanted) {
        wanted = null;
        refuseAtList(NO_ANSWER);
      }
      drawer?.answered(false);
    }

    /** Goes on under the new name where a rename left without an answer was taken all the same. */
    function followRename() {
      const rename = edits.get("name");
      if (!rename?.isUnanswered || !isFresh() || inSettings(entry) || !inSettings({ ...entry, key: rename.next })) return;
      entry.key = rename.next;
      edits.delete("name");
      reasons.delete("name");
    }

    // --- What the operator does ---
    /** The operator has changed the value of a path; `text` is what it was typed as. */
    function change(path, next, text) {
      const step = { ...stepOf("change"), path, group: groupOf(path), next, text, without: withoutOf(path, next), state: "waiting" };
      for (const gone of [path, ...step.without]) {
        edits.delete(gone);
        faults.delete(gone);
      }
      for (const [group, { at }] of reasons) if (step.without.includes(at)) reasons.delete(group);
      edits.set(path, step);
      enqueue(step);
    }

    /** A field refuses its text itself. */
    function refuseOwn(path, text, reason) {
      wanted = null;
      lastRefused = { press: presses(), text: reason };
      drawer?.refusedOwn();
      if (!isShown()) {
        asking.say(reason);
        return;
      }
      edits.delete(path);
      if (reasons.get(groupOf(path))?.path === path) reasons.delete(groupOf(path));
      faults.set(path, { text, reason });
      show();
    }

    /** Leaves the field the operator is in, and opens what he asks for once no change waits; not after
     * a refusal that this very press brought. */
    function want(next) {
      const active = document.activeElement;
      if (form.contains(active)) active.blur();
      if (lastRefused?.press === presses()) return;
      wanted = next;
      goOn();
      show();
    }
    function choose(kind, key) {
      if (entry.kind === kind && entry.key === key) wanted = null;
      else want({ isCopy: false, isThere: () => true, open: () => openEntry({ kind, key }) });
    }

    function openEntry(next) {
      entry = next;
      edits.clear();
      dropRefused();
      show();
    }

    /** The values that stand refused go, and with them every reason. */
    function dropRefused() {
      for (const [path, { state }] of edits) if (state === "refused") edits.delete(path);
      faults.clear();
      reasons.clear();
      listText = "";
    }

    // --- What shows ---
    /** The entry the form is built for, with the changes at its controls; null without a form. */
    let drawn = null;
    let drawnEntry = null;
    let shows = [];
    /** The places of the reasons, by path. */
    const places = new Map();

    /** The place of the field a refusal names, or of the nearest value it stands in; that of the
     * control the change was made in where the form shows neither. */
    function placeOf(field, path) {
      const parts = (field ?? "").split(/(?=[.[])/);
      for (let count = parts.length; count > 0; count -= 1) {
        const at = parts.slice(0, count).join("");
        if (places.has(at)) return at;
      }
      return path;
    }
    function placeAt(path) {
      const place = el("div", { class: "refusal", "data-refusal": path });
      places.set(path, place);
      return place;
    }

    function show() {
      setMark(list, "data-stale", isStale());
      showList();
      drawn = draftOf(entry, edits.values());
      if (drawn === null) {
        drawnEntry = null;
        shows = [];
        places.clear();
        form.replaceChildren();
        if (isKnown()) form.append(el("p", { text: "Choose an operating strategy or a contest." }));
      } else if (drawnEntry !== entry) buildForm();
      for (const showOne of shows) showOne();
      showReasons();
    }

    /** Whether the operator holds a button of the pointer down. */
    let isPressing = false;
    const released = () =>
      view.setTimeout(() => {
        isPressing = false;
        showReasons();
      }, 0);
    document.addEventListener("pointerdown", () => {
      isPressing = true;
    }, true);
    document.addEventListener("pointerup", released, true);
    document.addEventListener("pointercancel", released, true);

    /** Shows the reasons; while a button is held down they wait until its click has come, since a
     * reason that comes or goes moves the control under the pointer away, and the click is lost. */
    function showReasons() {
      if (isPressing) return;
      setText(listReason, listText);
      for (const [path, place] of places) {
        const ofGroups = [...reasons.values()].filter(({ at }) => at === path).map(({ text }) => text);
        const texts = new Set([faults.get(path)?.reason, ...ofGroups]);
        setText(place, [...texts].filter(Boolean).join(" · "));
      }
    }

    function showList() {
      const entries = [
        ...(value("operating_strategies") ?? []).map((one) => ({ kind: "strategy", key: one.name, text: one.name, note: isBuiltIn(one.name) ? "built-in" : "" })),
        ...(value("contests") ?? []).map((one) => ({ kind: "contest", key: one.id, text: one.name, note: "contest" })),
      ];
      // Default first, then the built-ins, then the operator's own, then the contests.
      const order = ({ kind, key }) => {
        if (kind === "contest") return 3;
        if (key === "Default") return 0;
        return isBuiltIn(key) ? 1 : 2;
      };
      entries.sort((one, other) => order(one) - order(other));
      const unknown = { key: "-", content: "", build: () => el("p", { text: `Operating strategies ${NOT_KNOWN}` }) };
      const rows = isKnown() ? [] : [unknown];
      setRows(
        list,
        rows.concat(entries.map(({ kind, key, text, note }) => {
          const isCurrent = entry.kind === kind && entry.key === key;
          return {
            key: `${kind}/${key}`,
            content: [text, note, isCurrent],
            build: () => {
              const pick = button(document, "", `Edits ${text}.`, { role: "listitem", "data-entry": key, "data-kind": kind }, () => choose(kind, key));
              pick.append(el("span", { text }));
              if (isCurrent) pick.setAttribute("aria-current", "true");
              if (note) pick.append(el("span", { class: "note", text: ` · ${note}` }));
              return pick;
            },
          };
        })),
      );
    }

    /** A field of text of one value: `format` gives the text of the value, and `read` the value of a
     * text, { next }, or why it is none, { fault }. What was typed stays while its change or its
     * refusal stands. */
    function textField(field, path, format, read) {
      const own = () => faults.get(path)?.text ?? edits.get(path)?.text ?? format(valueAt(drawn, path));
      shows.push(
        keepField(field, own, (text) => {
          const { next, fault } = read(text);
          if (fault !== undefined) refuseOwn(path, text, fault);
          else change(path, next, text);
          return fault === undefined;
        }),
      );
      return field;
    }

    function buildForm() {
      const mine = entry;
      drawnEntry = mine;
      shows = [];
      places.clear();
      const isContest = mine.kind === "contest";
      const isShipped = isContest || isBuiltIn(mine.key);
      const name = el("input", { type: "text", size: "24", "data-setting": "name", "aria-label": "Name" });
      textField(name, "name", (text) => text ?? "",(text) => ({ next: text }));
      if (isShipped) setDisabled(name, isContest ? "A contest's name is not edited." : "A built-in's name is not edited.");
      const keyRows = (keys, group) => keys.map((spec) => keyControl(spec, `${group}.${spec.key}`));

      const sound = el("select", { "data-setting": "operator_alert_sound", "aria-label": "OperatorAlert" });
      setHelp(sound, "The sound of this strategy's OperatorAlerts; Off: they are listed and not heard.");
      const sounds = [{ value: "", text: "Off" }, ...SOUNDS.map((one) => ({ value: one, text: one.replaceAll("_", " ") }))];
      shows.push(() => showChoice(sound, sounds, drawn.operator_alert_sound ?? ""));
      sound.addEventListener("change", () => {
        if (sound.value !== "") ask(ui, "play_sound", { name: sound.value });
        change("operator_alert_sound", sound.value === "" ? undefined : sound.value);
      });

      const actions = el("div", { class: "row" });
      if (!isContest) {
        const copy = button(document, "Copy", "", { "data-control": "copy" }, () =>
          want({ isCopy: true, isThere: () => true, open: () => enqueue(stepOf("copy")) }),
        );
        shows.push(() => setHelp(copy, `Makes a new operating strategy as a copy of ${mine.key}.`));
        actions.append(copy);
      }
      if (!isShipped) {
        const remove = button(document, "Delete", "", { "data-control": "delete", "data-act": "delete_entry" }, () => enqueue(stepOf("delete", mine)));
        shows.push(() => setHelp(remove, `Deletes ${mine.key}.`));
        actions.append(remove);
      } else {
        const title = drawn.name;
        actions.append(
          button(document, "Factory reset", `Sets ${title} back to the values it ships with.`, { "data-control": "factory_reset" }, () =>
            openQuestion(ui, {
              name: "factory_reset",
              text: `Set ${title} back to the values it ships with? Your changes to it are lost.`,
              halt: haltButton(document, give),
              answers: [
                { control: "factory_reset", label: "Factory reset", help: "Sets it back.", press: () => enqueue(stepOf("reset", mine)) },
                { control: "cancel", label: "Cancel", help: "Keeps it as it is." },
              ],
            }),
          ),
        );
      }

      form.replaceChildren(
        el("label", { class: "field" }, "Name ", name),
        placeAt("name"),
        el("h4", { text: "Ranking" }),
        ...keyRows(RANKING_KEYS.filter((spec) => !isContest || spec.contest), "ranking_keys"),
        el("h4", { text: "Auto" }),
        ...keyRows(AUTO_KEYS, "auto_keys"),
        el("label", { class: "field" }, "OperatorAlert ", sound),
        placeAt("operator_alert_sound"),
        el("h4", { text: "Highlights" }),
        el("p", { class: "note", text: "A message has the colour of the first line that is on and applies to it." }),
        highlightLines(),
        placeAt("highlights"),
        actions,
      );
      // An answer can draw it while the server stops.
      holdSettings();
    }

    /** The lines of the highlights, one for each entry in the order of the list. Each change gives the
     * whole list. */
    function highlightLines() {
      const lines = el("div", { role: "list", "aria-label": "Highlights", "data-setting": "highlights" });
      const setLine = (key, changed) => change("highlights", drawn.highlights.map((one) => (one.highlight_class === key ? { ...one, ...changed } : one)));
      const line = (key) => {
        let at = 0;
        const text = words("highlight_class", key);
        const name = el("span", { class: "highlight-name", text });
        const on = el("input", { type: "checkbox", "data-control": "highlight_on", "aria-label": `${text} on` });
        setHelp(on, "Whether a message of this kind gets the colour.");
        on.addEventListener("change", () => setLine(key, { on: on.checked }));
        const background = el("input", { type: "color", "data-control": "highlight_background", "aria-label": `${text} colour` });
        setHelp(background, "The colour of the row; its text is black or white, whichever reads better.");
        /** Whether a colour is being chosen: the line shows it, and only the one chosen in the end is
         * given. */
        let isChoosing = false;
        background.addEventListener("input", () => {
          isChoosing = true;
          setHighlight(name, background.value.toLowerCase());
        });
        background.addEventListener("change", () => {
          isChoosing = false;
          setLine(key, { background: background.value.toLowerCase() });
        });
        background.addEventListener("blur", () => {
          // The window alone loses the focus where the control keeps it.
          if (!isChoosing || document.activeElement === background) return;
          isChoosing = false;
          show();
        });
        const move = (by, control) => {
          const next = [...drawn.highlights];
          next.splice(at + by, 0, ...next.splice(at, 1));
          change("highlights", next);
          // The focus goes with the line, to its other button where it has come to an end of the list.
          (control.disabled ? [up, down].find((one) => !one.disabled) : control)?.focus();
        };
        const up = button(document, "↑", "Moves this one place up.", { "data-control": "highlight_up", "aria-label": `${text} up` }, () => move(-1, up));
        const down = button(document, "↓", "Moves this one place down.", { "data-control": "highlight_down", "aria-label": `${text} down` }, () => move(1, down));
        return {
          element: el("div", { class: "highlight-line", role: "listitem", "data-highlight-class": key }, on, name, background, up, down),
          show(one, place) {
            at = place;
            on.checked = one.on;
            if (!isChoosing) {
              setHighlight(name, one.background);
              if (background.value !== one.background) background.value = one.background;
            }
            setDisabled(up, at === 0 ? "This is the first." : null);
            setDisabled(down, at === drawn.highlights.length - 1 ? "This is the last." : null);
          },
        };
      };
      shows.push(() => keepRows(lines, drawn.highlights, (one) => one.highlight_class, line));
      return lines;
    }

    /** The control of one key of an operating strategy or a contest. */
    function keyControl(spec, path) {
      const given = () => valueAt(drawn, path);
      const wordsOf = (text) => text.split(/[\s,]+/).filter(Boolean);
      const line = (size) => el("input", { type: "text", size });
      const under = [placeAt(path)];
      let control;
      switch (spec.kind) {
        case "check":
        case "check?":
          control = el("input", { type: "checkbox" });
          shows.push(() => {
            control.checked = given() === true;
          });
          control.addEventListener("change", () => change(path, control.checked));
          break;
        case "number":
        case "number?":
          control = el("input", { type: "text", inputmode: "numeric", size: "6" });
          textField(control, path, (number) => String(number ?? ""), (text) => {
            if (text === "" && spec.kind === "number?") return { next: undefined };
            const number = text === "" ? NaN : Number(text);
            return Number.isFinite(number) ? { next: number } : { fault: `${spec.label} must be a number` };
          });
          break;
        case "one":
        case "one?": {
          control = el("select");
          const options = spec.choices.map((one) => ({ value: one, text: one.replaceAll("_", " ") }));
          if (spec.kind === "one?") options.unshift({ value: "", text: "none" });
          shows.push(() => showChoice(control, options, given() ?? ""));
          control.addEventListener("change", () => change(path, control.value === "" ? undefined : control.value));
          break;
        }
        case "many": {
          control = el("span", { class: "many" });
          const boxes = spec.choices.map((choice) => {
            const box = el("input", { type: "checkbox", "aria-label": choice });
            box.addEventListener("change", () => change(path, spec.choices.filter((_, at) => boxes[at].checked)));
            control.append(el("label", {}, box, ` ${choice.replaceAll("_", " ")}`));
            return box;
          });
          shows.push(() => {
            for (const [at, box] of boxes.entries()) box.checked = (given() ?? []).includes(spec.choices[at]);
          });
          break;
        }
        case "bands":
          control = textField(line("30"), path, (bands) => bands?.bands?.join(" ") ?? "", (text) => {
            const bands = wordsOf(text);
            return { next: bands.length > 0 ? { bands } : undefined };
          });
          break;
        case "list":
          control = textField(line("40"), path, (all) => (all ?? []).join(" "), (text) => ({ next: wordsOf(text) }));
          break;
        case "inout": {
          control = el("span", { class: "inout" });
          for (const which of ["included", "excluded"]) {
            const field = line("20");
            field.setAttribute("aria-label", `${spec.label} ${which}`);
            const own = () => (given()?.[which] ?? []).join(" ");
            shows.push(
              keepField(field, own, (text) => {
                change(path, { included: [], excluded: [], ...given(), [which]: wordsOf(text).map((one) => one.toUpperCase()) });
              }),
            );
            control.append(el("label", {}, `${which} `, field));
          }
          break;
        }
        case "since": {
          control = el("span", { class: "since" });
          const kind = el("select", { "aria-label": "Worked since", "data-setting": `${path}.kind` });
          const kinds = [{ value: "", text: "none" }, { value: "all", text: "all" }, { value: "today", text: "today" }, { value: "from_to", text: "from … to" }];
          shows.push(() => showChoice(kind, kinds, given()?.kind ?? ""));
          kind.addEventListener("change", () => change(`${path}.kind`, kind.value === "" ? undefined : kind.value));
          control.append(kind);
          under.push(placeAt(`${path}.kind`));
          for (const [member, label] of [["first_date", "First date"], ["last_date", "Last date"]]) {
            const at = `${path}.${member}`;
            const date = el("input", { type: "date", "aria-label": label, "data-setting": at });
            control.append(textField(date, at, (day) => day ?? "", (text) => ({ next: text === "" ? undefined : text })));
            under.push(placeAt(at));
          }
          break;
        }
        default:
          control = el("textarea", { rows: "3", cols: "40" });
          textField(control, path, (all) => JSON.stringify(all ?? { included: [], excluded: [] }), (text) => {
            const next = entityListOf(text);
            return next === null ? { fault: "This is no list of DXCC entities: { \"included\": [...], \"excluded\": [...] }" } : { next };
          });
      }
      control.setAttribute("data-setting", path);
      if (!control.hasAttribute("aria-label")) control.setAttribute("aria-label", spec.label);
      return el("div", { class: "setting" }, el("label", { class: "field" }, `${spec.label} `, control), ...under);
    }

    return {
      element,
      show,
      isBusy,
      goOn,
      /** Whether a change waits for the one before it, and is so a typed change not given. */
      hasWaiting: () => steps.length > 0 || wanted?.isCopy === true,
      /** Settings has opened anew: at the first entry, but at the one whose changes still wait. */
      openedAnew() {
        if (!isBusy()) openEntry(firstEntry());
      },
      /** Settings closes: what stands refused goes, and a text kept over a stop of the server; what
       * waits does not. */
      closed() {
        if (wanted?.isCopy === false) wanted = null;
        dropRefused();
        dropTypedText(form);
      },
      /** Drops everything that is not given ('CL-010-40'). */
      drop() {
        dropSteps();
        wanted = null;
        if (given !== null) given.isDropped = true;
        edits.clear();
        dropRefused();
        dropTypedText(form);
        goOn();
        show();
      },
      /** The socket is lost: the next values of the settings are those after every answer before. */
      lost() {
        if (awaited !== null) awaited.isLost = true;
      },
      /** As those of buildRefusals, for the tab the editor stands in; clear is called as another tab is
       * opened, where a text kept over a stop of the server stays. */
      refusals: {
        clear: dropRefused,
        isOfPress: () => lastRefused !== null && lastRefused.press === presses(),
        leave() {
          if (lastRefused !== null && lastRefused.press === presses()) asking.say(lastRefused.text);
        },
      },
    };
  }
  const editor = buildEditor();
  ui.wsjtRustIsWaiting = () => asking.isWaiting() || editor.hasWaiting();
  ui.wsjtRustDrop = () => {
    asking.drop();
    editor.drop();
  };

  // --- Showing it all ----------------------------------------------------------------------------
  function showAll() {
    if (!shown) return;
    noteWholes();
    if (isStopping()) asking.close();
    showBar();
    showTabs();
    showSlicesLost();
    showNewSettings();
    editor.goOn();
    if (drawer?.isOpen()) drawer.show();
  }

  // The browser's own question while a change has not been given, but not while the shack closes, which
  // closes the window itself ('CL-227-01').
  view?.addEventListener("beforeunload", (event) => {
    if (isStopping() || !ask(ui, "has_typed")) return;
    event.preventDefault();
    event.returnValue = "";
  });

  return {
    show(nextShown, names) {
      shown = nextShown;
      showAll(names);
    },
    tick() {
      if (shown) showTime();
    },
    stale(stale) {
      link.isStale = stale;
      if (stale) editor.lost();
      setMark(ui, "data-stale", stale);
      showProblems();
      if (!stale && drawer?.isOpen()) drawer.connected();
    },
    stationPlace(letter) {
      const station = stationOf(letter);
      showTabs();
      return station.stationPlace;
    },
    sharedProblems,
    openSettings,
  };
}
