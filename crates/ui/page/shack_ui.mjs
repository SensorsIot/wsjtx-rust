// WsjtRustUI::ShackUI on the page: the bar, the tabs and the shack's overlays.

import { buildAsking, buildProblems, buildRefusals, haltButton, NO_ANSWER, openQuestion, withLinkEntries } from "./asking.mjs";
import {
  answerTo,
  ask,
  button,
  countPresses,
  hasTyped,
  hasTypedText,
  hear,
  keepField,
  keepRows,
  make,
  NOT_KNOWN,
  openOverlay,
  setDisabled,
  setHeld,
  setHelp,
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

/** Where a click on an entry of the shack's problems opens Settings ('CL-010-31'). */
const ENTRY_SECTIONS = Object.freeze({
  lotw_upload_failed: "files",
  lotw_station_location_missing: "files",
  settings_directory_missing: "files",
  strategy_renamed: "strategies",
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
const HELD_OVERLAYS = "[data-overlay=settings], [data-overlay=leave_edited], [data-overlay=factory_reset]";
const NEVER_HELD = "[data-act=emergency_halt_request], [data-control=section], [data-control=close], [data-control=cancel]";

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
  { key: "calling_stations_first", label: "Calling stations first", kind: "check", contest: true },
]);
const AUTO_KEYS = Object.freeze([
  { key: "leave_mode", label: "Leave", kind: "one", choices: ["calls", "until_logged", "contest"] },
  { key: "leave_calls", label: "Leave after calls", kind: "number?" },
  { key: "leave_calls_heard", label: "Leave after calls while heard", kind: "number?" },
  { key: "gone_minutes", label: "Gone after minutes", kind: "number?" },
  { key: "tx_changes", label: "Tx offset changes", kind: "number?" },
  { key: "leave_for_calling_stations", label: "Leave at once for a calling station", kind: "check" },
  { key: "move_every_heard", label: "Move every, heard", kind: "number" },
  { key: "move_every_not_heard", label: "Move every, not heard", kind: "number" },
  { key: "move_every_no_reports", label: "Move every, no reports", kind: "number" },
  { key: "cq_when_idle", label: "CQ when idle", kind: "check" },
  { key: "cq_wait_periods", label: "CQ after periods", kind: "number" },
  { key: "retry_minutes", label: "Retry after minutes", kind: "number" },
  { key: "cq_quiet_periods", label: "CQ pause (periods)", kind: "number" },
  { key: "cq_calls", label: "CQ calls without an answer", kind: "number" },
]);

/** Builds the ShackUI.
 * @param {HTMLElement} place
 * @param {(name: string, features: object) => Promise<object>} act
 * @param {() => number} now the time that passes, in ms, as `came` of Shown counts it
 * @returns {{show(shown: import("./link.mjs").Shown, names: string[]): void, tick(): void,
 *   stale(stale: boolean): void, stationPlace(letter: string): HTMLElement}} tick shows the seconds
 *   that have passed since the last value ('CL-010-16') */
export function buildShackUI(place, act, now) {
  const document = place.ownerDocument;
  const view = document.defaultView;
  const el = (tag, attributes, ...children) => make(document, tag, attributes, ...children);
  const asking = buildAsking(document, act);
  const give = asking.give;

  const ui = el("div", { class: "shack", "data-ui": "shack" });
  place.append(ui);

  let shown = null;
  const link = { isStale: false, isUpdated: false };
  const value = (name) => shown?.values.get(name);
  const presses = countPresses(document);

  // --- The bar ----------------------------------------------------------------------------------
  const sliceCount = el("select", { "aria-label": "Slices", "data-act": "save_shack", "data-choice": "slice_count", "data-setting": "slice_count" });
  setHelp(sliceCount, "How many slices of the radio the shack opens, one station each.");
  sliceCount.addEventListener("change", () => {
    const count = Number(sliceCount.value);
    showBar();
    if (Number.isInteger(count)) save("slice_count", count, true);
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
  ui.append(bar, topHalt, el("div", { class: "below-bar" }, problems.element, asking.line), tabs, panels);

  // A second Emergency halt while the bar is scrolled away ('CL-037-03'); an overlay that covers the
  // bar carries its own.
  let isBarSeen = true;
  const showTopHalt = () => {
    const isCovered = document.querySelector("[data-overlay]") !== null;
    topHalt.hidden = isBarSeen || isCovered;
  };
  if (view?.IntersectionObserver) {
    new view.IntersectionObserver((seen) => {
      isBarSeen = seen.at(-1).isIntersecting;
      showTopHalt();
    }).observe(bar);
  }
  if (view?.MutationObserver) new view.MutationObserver(showTopHalt).observe(document.body, { childList: true, subtree: true });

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
    if (isOperator && isOther) save("station_ui_shown", letter, false);
    if (isOther) ask(ui, "tab_chosen");
  }

  function savePlaces(letter, change) {
    const places = [...(value("station_ui_places") ?? [])].map((one) => ({ ...one }));
    let mine = places.find((one) => one.station_letter === letter);
    if (!mine) {
      mine = { station_letter: letter, detached: false };
      places.push(mine);
    }
    Object.assign(mine, change);
    if (mine.window_place === null) delete mine.window_place;
    return save("station_ui_places", places, false);
  }

  async function detachStation(letter) {
    const answer = await savePlaces(letter, { detached: true });
    if (answer.taken) ask(ui, "open_window", { letter, place: placeOf(letter)?.window_place ?? null });
  }

  hear(place, "window", ({ letter, isOpen }) => {
    if (isOpen) windows.add(letter);
    else windows.delete(letter);
    showTabs();
  });
  hear(place, "window_back", ({ letter }) => savePlaces(letter, { detached: false }));
  hear(place, "window_moved", ({ letter, place: windowPlace }) => savePlaces(letter, { window_place: windowPlace }));
  hear(place, "updated", ({ isUpdated }) => {
    link.isUpdated = isUpdated;
    showProblems();
  });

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
      station.stationPlace.hidden = !active || (detached && open);
      let note = "";
      if (!active) note = `Station ${letter} is not active.`;
      else if (detached && open) note = `Station ${letter} shows in its own window; its tab brings it to the front.`;
      else if (detached) note = `Station ${letter} has its own window, not open on this page.`;
      setText(station.note, note);
    }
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

  function showProblems() {
    const entries = [];
    const add = (name, text) => {
      const section = ENTRY_SECTIONS[name];
      entries.push({ name, text, press: section ? () => openSettings(section) : undefined });
    };
    const reasons = value("radio_not_ready") ?? [];
    if (reasons.length > 0) {
      let text = filled(ERROR_ENTRIES.radio_not_ready.text, reasons.map((one) => words("radio_not_ready", one)).join(", "));
      const retry = value("retry_after_ms");
      if (Number.isFinite(retry)) text += ` · next attempt in ${Math.ceil(retry / 1000)} s`;
      add("radio_not_ready", text);
    }
    const condition = value("time_condition");
    if (condition === "unsynchronized") add("shack_time_off", filled(ERROR_ENTRIES.shack_time_off.text, words("time_condition", condition)));
    if (value("radio_differs") === true) {
      add("other_radio_found", filled(ERROR_ENTRIES.other_radio_found.text, value("radio_found")?.model ?? NOT_KNOWN, value("radio")?.model ?? "none"));
    }
    const warnings = value("warnings") ?? [];
    for (const name of ["alc_high", "po_low", "power_not_reached", "swr_high", "swr_fault"]) if (warnings.includes(name)) add(name, ERROR_ENTRIES[name].text);
    if (value("log_file_read") === "no_log_file") add("no_log_file", ERROR_ENTRIES.no_log_file.text);
    for (const path of value("unreadable_callsign_logs") ?? []) {
      add("callsign_log_unreadable", filled(ERROR_ENTRIES.callsign_log_unreadable.text, path));
    }
    for (const qso of value("not_logged_qs_os") ?? []) {
      add("log_write_error", filled(ERROR_ENTRIES.log_write_error.text, qso.station_letter, qso.call, qso.qso_date, qso.time_on));
    }
    for (const failure of value("lotw_upload_failures") ?? []) {
      const cause = words("lotw_upload_failure", failure.cause) + (Number.isFinite(failure.exit_code) ? ` (exit code ${failure.exit_code})` : "");
      add("lotw_upload_failed", filled(ERROR_ENTRIES.lotw_upload_failed.text, failure.callsign, failure.not_sent, cause));
    }
    // An operator who uploads nothing to LoTW names no station location and is not warned.
    if ((value("lotw_station_locations") ?? []).length > 0) {
      for (const log of value("logs_without_station_location") ?? []) {
        add("lotw_station_location_missing", filled(ERROR_ENTRIES.lotw_station_location_missing.text, log.callsign, log.not_sent));
      }
    }
    const run = value("run_directory");
    if (run?.missing) add("settings_directory_missing", filled(ERROR_ENTRIES.settings_directory_missing.text, run.path ?? "the data directory"));
    const unusable = value("unusable_saved") ?? [];
    if (unusable.length > 0 && run && !run.missing) {
      add("saved_not_usable", filled(ERROR_ENTRIES.saved_not_usable.text, unusable.map((one) => words("unusable_saved", one)).join(", ")));
    }
    for (const renamed of value("renamed_strategies") ?? []) {
      add("strategy_renamed", filled(ERROR_ENTRIES.strategy_renamed.text, renamed.saved_name, renamed.read_name));
    }
    problems.show(withLinkEntries(ui, link, entries));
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

  /** Shows a refusal in the question, or in the result line where the question is gone. */
  function refuseInQuestion(text) {
    if (newSettings?.isOpen()) setText(newSettings.reason, text);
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
        return giveInQuestion("save_shack", { ...revisionOf("revision"), changes: [{ settings_directory: path }] });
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

  // --- Requests to the settings -----------------------------------------------------------------
  const revisionOf = (name) => (Number.isInteger(value(name)) ? { expected_revision: value(name) } : {});

  /** Gives a SaveShack of one value; a view change has no revision ('CL-005-07'). */
  function save(path, given, isOperators) {
    const features = { ...(isOperators ? revisionOf("revision") : {}), changes: [{ [path]: given }] };
    return give("save_shack", features);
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
  const showImportControl = () => setDisabled(importFile, isImporting ? "A log is being imported." : null);

  importFile.addEventListener("change", async () => {
    const file = importFile.files?.[0];
    importFile.value = "";
    if (!file) return;
    drawer?.refusalsOf("files")?.clear();
    asking.say("");
    const press = presses();
    isImporting = true;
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
      if (refusals) refusals.refuse(refusal, press, "log_import");
      else asking.say(refusal);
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
  });

  // --- Settings ('CL-227-01') -------------------------------------------------------------------
  let drawer = null;
  /** How many changes of a value or a member given in Settings wait for their answer. */
  let waiting = 0;

  /** Whether the server stops, also while a socket lost since has no successor. */
  const isStopping = () => value("shack_closing") === true;

  /** Holds the controls of Settings and of its editor's questions while the server stops, and lets
   * them go after it. A text typed stays in its field and is not given. */
  function holdSettings() {
    const reason = isStopping() ? "The server is stopping" : null;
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
<<<<<<< HEAD
    const refusals = new Map();
    const refusalAt = (path) => {
      let at = refusals.get(path);
      if (!at) {
        at = el("div", { class: "refusal", "data-refusal": path });
        refusals.set(path, at);
      }
      return at;
    };
    const clearRefusals = () => {
      for (const at of refusals.values()) setText(at, "");
    };
    const showRefusal = (field, path) => (text) => {
      const at = (field && refusals.get(field)) || refusals.get(path);
      if (at) setText(at, text);
      else asking.say(text);
    };
    const giveSetting = async (path, given) => {
      clearRefusals();
      typed.delete(path);
      let refusedText = null;
      await save(path, given, true, (text, answer) => {
        refusedText = text;
        showRefusal(answer.field, path.split(".")[0] === "display_settings" ? path : path.split(/[.[]/)[0])(text);
      });
      showAll();
      return refusedText === null;
    };
    const giveRequest = async (name, features, path) => {
      clearRefusals();
      return give(name, features, (text, answer) => showRefusal(answer.field, path)(text));
    };

    /** A control of one value. */
    const setting = (path, label, kind, options = {}) => {
      const read = () => {
        const [head, tail] = path.split(".");
        const whole = value(head);
        return tail === undefined ? whole : whole === undefined ? undefined : whole?.[tail];
      };
      let control;
      if (kind === "check") {
        control = el("input", { type: "checkbox", "data-setting": path });
        control.addEventListener("change", () => giveSetting(path, control.checked));
      } else if (kind === "select") {
        control = el("select", { "data-setting": path });
        control.addEventListener("change", () => {
          const chosenValue = control.value === "" ? null : control.value;
          giveSetting(path, chosenValue);
        });
      } else {
        control = el("input", { type: kind === "number" ? "number" : "text", "data-setting": path, size: options.size ?? "20" });
        control.addEventListener("input", () => typed.add(path));
        control.addEventListener("change", () => {
          const text = control.value.trim();
          control.wsjtRustShown = undefined;
          let given = text;
          if (kind === "number") given = text === "" ? null : Number(text);
          else if (kind === "list") given = text === "" ? [] : text.split(/[\s,]+/).filter(Boolean).map((one) => one.toUpperCase());
          else if (text === "" && options.nullable) given = null;
          giveSetting(path, given);
        });
      }
      control.setAttribute("aria-label", label);
      setHelp(control, options.help ?? label);
      if (options.readOnly) control.disabled = true;
      const show = () => {
        const given = read();
        if (kind === "check") control.checked = given === true;
        else if (kind === "select") showChoice(control, options.choices(), given, options.none ?? "none");
        else {
          const text = given === undefined || given === null ? "" : Array.isArray(given) ? given.join(" ") : String(given);
          const isTyping = document.activeElement === control && control.value !== control.wsjtRustShown;
          if (!isTyping) {
            control.value = text;
            control.wsjtRustShown = text;
          }
          control.placeholder = given === undefined ? NOT_KNOWN : given === null ? "none" : "";
        }
        if (kind === "check") setMark(control, "data-unknown", given === undefined);
      };
      fields.push(show);
      return el("div", { class: "setting" }, el("label", { class: "field" }, `${label} `, control), refusalAt(path));
    };
    const textOf = (name, text) => {
      const line = el("p", { class: "value-line", "data-value": name });
      fields.push(() => setText(line, text()));
      return line;
    };
    const section = (name, title, ...children) => el("section", { "data-section": name }, el("h3", { text: title }), ...children);
    const choices = (list, kindName) => () => list.map((one) => ({ value: one, text: kindName ? words(kindName, one) : one }));

    // shack
    const shackSection = section(
      "shack",
      "Shack",
      setting("callsign", "Callsign", "text", { size: "12" }),
      setting("grid_locator", "Grid locator", "text", { size: "8" }),
      setting("shack_continent", "Continent", "select", { choices: () => CONTINENTS.map((one) => ({ value: one, text: one.toUpperCase() })) }),
      setting("cq_words", "CQ words", "list", { help: "The shack's own CQ words, separated by spaces: a CQ with one of them is for the station." }),
      setting("operator_callsign", "Operator", "text", { nullable: true, size: "12" }),
      setting("qso_comment", "Comments", "text", { nullable: true, size: "40" }),
      setting("retain_qso_comment", "Retain the comments", "check"),
      setting("retain_tx_power", "Retain Tx Power", "check"),
      setting("retain_propagation_mode", "Retain Propagation Mode", "check"),
    );

    // radio
    const radioSelect = el("select", { "data-setting": "radio", "aria-label": "Radio" });
    setHelp(radioSelect, "The radio of the shack: Hamlib's rigs and the FlexRadio models.");
    let radioList = null;
    let isLoading = false;
    const loadRadios = async () => {
      if (isLoading) return;
      isLoading = true;
      try {
        radioList = await ask(ui, "radio_list");
      } catch {
        radioList = [];
        asking.say("The list of radios could not be read. Open Settings again.");
      }
      showAll();
    };
    radioSelect.addEventListener("change", () => {
      const entry = (radioList ?? []).find((one) => `${one.kind}/${one.model}` === radioSelect.value);
      if (entry) giveSetting("radio", { model: entry.model, kind: entry.kind, slices_offered: entry.slices_offered });
    });
    fields.push(() => {
      const named = value("radio");
      const list = radioList ?? (named ? [named] : []);
      const options = list.map((one) => ({
        value: `${one.kind}/${one.model}`,
        text: `${one.model} · ${one.slices_offered} slice${one.slices_offered === 1 ? "" : "s"}`,
        group: one.kind === "flex_radio" ? "FlexRadio" : "Hamlib",
      }));
      showChoice(radioSelect, options, named === undefined ? undefined : named ? `${named.kind}/${named.model}` : null, "Choose the radio");
    });
    loadRadios();
    const levelRows = el("div", { class: "table" });
    /** The field of a level or a power of a band. It stays while its value changes, so that what the
     * operator types is not lost; what he gives shows only once the transmitter twin gives it. */
    const levelField = (name, band, label, help, [min, max], request) => {
      const path = `${name}.${band}`;
      const input = el("input", { type: "number", min: String(min), max: String(max), size: "5", "data-setting": path, "aria-label": `${label} on ${band}` });
      setHelp(input, help);
      let inUse = "";
      input.addEventListener("change", () => {
        const text = input.value;
        input.value = inUse;
        input.wsjtRustShown = inUse;
        const number = Number(text);
        if (text === "" || !Number.isInteger(number) || input.disabled) return;
        const [act, features] = request(number);
        giveRequest(act, features, path);
      });
      return {
        input,
        /** Shows the value in use; `held` is why the field cannot be changed, else null. */
        show(given, held) {
          inUse = given === undefined ? "" : String(given);
          const isTyping = document.activeElement === input && input.value !== input.wsjtRustShown;
          setDisabled(input, held);
          if (isTyping && held === null) return;
          input.wsjtRustShown = inUse;
          if (input.value !== inUse) input.value = inUse;
        },
      };
    };
    /** What shows the values of each band's row, by the band. */
    const levelShows = new Map();
    const levelRow = (band) => {
      const drive = levelField("audio_drives", band, "Audio drive (dB)", `The audio drive on ${band}, in dB below full scale.`, [-40, 0], (driveDb) => [
        "set_audio_drive",
        { band, drive_db: driveDb },
      ]);
      const power = levelField("tx_powers", band, "Output power (%)", `The output power on ${band}, in % of the radio's highest.`, [1, 100], (powerPct) => [
        "set_tx_power",
        { band, power_pct: powerPct },
      ]);
      const tune = el("span");
      levelShows.set(band, (driveDb, powerPct, tuneDb) => {
        const isAutomatic = value("level_mode") === "automatic";
        drive.show(driveDb, isAutomatic ? `The shack sets the audio drive on ${band} itself while the levels are set automatically.` : null);
        power.show(powerPct, null);
        setText(tune, Number.isFinite(tuneDb) ? `Tune ${tuneDb} dB` : "");
      });
      return el(
        "div",
        { class: "table-row", "data-band": band },
        el("span", { class: "mono", text: band }),
        el("label", {}, "Drive ", drive.input),
        el("label", {}, "Power ", power.input),
        tune,
        refusalAt(`audio_drives.${band}`),
        refusalAt(`tx_powers.${band}`),
      );
    };
    fields.push(() => {
      const levels = value("audio_drives") ?? [];
      const powers = value("tx_powers") ?? [];
      const tunes = value("tune_levels") ?? [];
      const bands = [...new Set([...powers.map((one) => one.band), ...levels.map((one) => one.band), ...tunes.map((one) => one.band)])];
      setRows(
        levelRows,
        bands.map((band) => ({ key: band, content: band, build: () => levelRow(band) })),
      );
      for (const band of bands) {
        const of = (list) => list.find((one) => one.band === band);
        levelShows.get(band)(of(levels)?.drive_db, of(powers)?.power_pct, of(tunes)?.drive_db);
      }
    });
    const frequencyRows = el("div", { class: "table" });
    const keyOf = (row) => `${row.operating_mode.toUpperCase()} ${row.band} ${row.dial_frequency}`;
    const newMode = el("select", { "aria-label": "Mode of the new working frequency" });
    showChoice(newMode, [{ value: "ft8", text: "FT8" }, { value: "ft4", text: "FT4" }], "ft8");
    const newBand = el("input", { type: "text", size: "6", "aria-label": "Band of the new working frequency" });
    const newDial = el("input", { type: "text", size: "11", "aria-label": "Dial frequency in MHz" });
    /** The whole Hz of a text in MHz, rounded to the nearest; null where the text is no number. */
    const hzOf = (text) => {
      const trimmed = text.trim();
      const mhz = trimmed === "" ? NaN : Number(trimmed);
      return Number.isFinite(mhz) ? Math.round(mhz * 1e6) : null;
    };
    const NOT_A_FREQUENCY = "Frequency must be a number in MHz";
    const addFrequency = button(document, "Add", "Adds the working frequency.", { "data-act": "create_entry", "data-choice": "working_frequencies" }, async () => {
      const dialFrequency = hzOf(newDial.value);
      if (dialFrequency === null) {
        clearRefusals();
        setText(refusalAt("working_frequencies"), NOT_A_FREQUENCY);
        return;
      }
      const frequency = { operating_mode: newMode.value, band: newBand.value.trim().toLowerCase(), dial_frequency: dialFrequency };
      const answer = await giveRequest("create_entry", { collection: "working_frequencies", ...revisionOf("revision"), frequency }, "working_frequencies");
      if (answer.taken) {
        newBand.value = "";
        newDial.value = "";
      }
    });
    fields.push(() => {
      const rows = value("working_frequencies") ?? [];
      setRows(
        frequencyRows,
        rows.map((row, index) => ({
          key: keyOf(row),
          // The place counts too: it names the field.
          content: { row, index },
          build: () => {
            const path = `working_frequencies[${index + 1}].dial_frequency`;
            const dialInput = el("input", { type: "text", size: "11", "data-setting": path, "aria-label": `Dial frequency of ${keyOf(row)} in MHz` });
            dialInput.value = megahertz(row.dial_frequency);
            dialInput.addEventListener("change", () => {
              const dialFrequency = hzOf(dialInput.value);
              if (dialFrequency === null) {
                clearRefusals();
                setText(refusalAt(path), NOT_A_FREQUENCY);
                return;
              }
              giveRequest(
                "update_entry",
                { collection: "working_frequencies", ...revisionOf("revision"), key: keyOf(row), frequency: { ...row, dial_frequency: dialFrequency } },
                "working_frequencies",
              );
            });
            const remove = button(document, "Delete", `Deletes the working frequency ${keyOf(row)}.`, { "data-act": "delete_entry", "data-choice": "working_frequencies" }, () =>
              giveRequest("delete_entry", { collection: "working_frequencies", ...revisionOf("revision"), key: keyOf(row) }, "working_frequencies"),
            );
            return el(
              "div",
              { class: "table-row mono" },
              el("span", { text: `${words("operating_mode", row.operating_mode)} ${row.band}` }),
              dialInput,
              remove,
              refusalAt(path),
            );
          },
        })),
      );
    });
    const resetFrequencies = button(document, "Reset", "Puts WSJT-X's working frequencies in the place of these.", { "data-act": "reset_frequencies" }, () =>
      giveRequest("reset_frequencies", revisionOf("revision"), "working_frequencies"),
    );
    const endpointChoices = (direction) => () =>
      (value("audio_endpoints") ?? [])
        .filter((one) => one.direction === direction)
        .map((one) => ({ value: one.id, text: `${one.label ?? one.name}${one.present ? "" : " · not present"}${one.radio_model ? ` · ${one.radio_model}` : ""}` }));
    const radioSection = section(
      "radio",
      "Radio",
      el("div", { class: "setting" }, el("label", { class: "field" }, "Radio ", radioSelect), refusalAt("radio")),
      setting("gui_client", "GUIClient", "text", { nullable: true }),
      setting("flex_radio_address", "FlexRadio address", "text", { nullable: true }),
      setting("flex_discovery_address", "Address of its announcements", "text", { nullable: true }),
      setting("flex_register_port", "Registration port", "number"),
      setting("split", "Split operation", "select", { choices: () => [{ value: "no_split", text: "None" }, { value: "rig", text: "Rig" }, { value: "fake_it", text: "Fake It" }] }),
      el("h4", { text: "Levels" }),
      textOf("level_mode", () => {
        const mode = value("level_mode");
        return `Levels set ${mode ? words("level_mode", mode) : NOT_KNOWN}`;
      }),
      textOf("tone_level", () => {
        const tone = value("tone_level");
        return Number.isFinite(tone) ? `Tune tone ${tone} dB` : "";
      }),
      textOf("result", () => {
        const parts = [];
        if (value("finding") === true) parts.push("Finding the level");
        const result = value("result");
        if (result) parts.push(`Last level finding: ${words("result", result)}`);
        const warnings = value("warnings") ?? [];
        if (warnings.length > 0) parts.push(`Warnings: ${warnings.map((one) => words("warnings", one)).join(", ")}`);
        return parts.join(" · ");
      }),
      levelRows,
      setting("remember_tune_level", "Remember the Tune levels", "check"),
      el("h4", { text: "Working frequencies" }),
      frequencyRows,
      el("div", { class: "row" }, newMode, newBand, newDial, addFrequency, resetFrequencies),
      refusalAt("working_frequencies"),
      el("h4", { text: "Audio" }),
      setting("input_audio_endpoint", "Soundcard input", "select", { choices: endpointChoices("input") }),
      setting("output_audio_endpoint", "Soundcard output", "select", { choices: endpointChoices("output") }),
      textOf("audio_endpoint_failure", () => {
        const failure = value("audio_endpoint_failure");
        return failure ? `The list failed: ${words("audio_endpoint_failure", failure)}` : "";
      }),
      button(document, "Refresh", "Reads the audio inputs and outputs of the PC anew.", { "data-control": "refresh_audio", "data-act": "list_audio_endpoints" }, () =>
        giveRequest("list_audio_endpoints", {}, "audio_endpoints"),
      ),
    );

    // operating
    const operatingSection = section(
      "operating",
      "Operating",
      setting("call_first", "Call 1st", "check"),
      setting("hold_tx", "Hold Tx Freq", "check"),
      setting("repetition_limit", "Repetition limit", "number"),
      setting("enable_ap", "Enable AP", "check"),
      setting("decode_depth", "Decode", "select", { choices: () => [{ value: "fast", text: "Fast" }, { value: "normal", text: "Normal" }, { value: "deep", text: "Deep" }] }),
      setting("super_fox_tolerance", "F Tol", "number"),
      setting("fox_verification_url", "OTP URL", "text", { size: "40" }),
      setting("display_settings.show_fox_codes", "Show OTP messages", "check"),
    );

    // wanted and contests
    const wantedRows = el("ul", { class: "entries mono" });
    const newWanted = el("input", { type: "text", size: "14", "aria-label": "Wanted callsign or pattern", "data-act": "create_entry", "data-choice": "wanted_list" });
    const addWanted = button(document, "Add", "Adds the entry to the wanted list.", { "data-act": "create_entry", "data-choice": "wanted_list" }, async () => {
      const pattern = newWanted.value.trim().toUpperCase();
      if (!pattern) return;
      const answer = await giveRequest("create_entry", { collection: "wanted_list", ...revisionOf("wanted_list_revision"), wanted: { pattern, added_utc_ms: 0 } }, "wanted_list");
      if (answer.taken) newWanted.value = "";
    });
    newWanted.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.repeat) addWanted.click();
    });
    fields.push(() => {
      const list = value("wanted_list") ?? [];
      setRows(
        wantedRows,
        list.map((entry) => ({
          key: entry.pattern,
          content: entry,
          build: () =>
            el(
              "li",
              {},
              el("span", { text: entry.pattern }),
              button(document, "Delete", `Deletes ${entry.pattern} from the wanted list.`, { "data-act": "delete_entry", "data-choice": "wanted_list" }, () =>
                giveRequest("delete_entry", { collection: "wanted_list", ...revisionOf("wanted_list_revision"), key: entry.pattern }, "wanted_list"),
              ),
            ),
        })),
      );
    });
    const contestFile = el("input", { type: "file", accept: ".json,application/json", "aria-label": "Contest file" });
    contestFile.addEventListener("change", async () => {
      const file = contestFile.files?.[0];
      contestFile.value = "";
      if (!file) return;
      let contests;
      try {
        const read = JSON.parse(await file.text());
        contests = Array.isArray(read) ? read : read.contests;
      } catch {
        asking.say("The file is no contest file: JSON of its contests.");
        return;
      }
      giveRequest("replace_contest_file", { contests }, "contests");
    });
    const wantedSection = section(
      "wanted_and_contests",
      "Wanted and contests",
      el("h4", { text: "Wanted list" }),
      wantedRows,
      el("div", { class: "row" }, newWanted, addWanted),
      refusalAt("wanted_list"),
      el("h4", { text: "Most-wanted list" }),
      textOf("most_wanted_list_in_use", () => {
        const list = value("most_wanted_list_in_use");
        const attribution = value("most_wanted_attribution");
        const date = list === undefined ? NOT_KNOWN : list ? `of ${list.date}` : "none";
        return [`Most-wanted list ${date}`, attribution].filter(Boolean).join(" · ");
      }),
      button(document, "Update", "Fetches Club Log's most-wanted list anew.", { "data-act": "update_most_wanted" }, () =>
        giveRequest("update_most_wanted", {}, "most_wanted_list_in_use"),
      ),
      refusalAt("most_wanted_list_in_use"),
      el("h4", { text: "Contest file" }),
      textOf("contests", () => {
        const contests = value("contests");
        return contests === undefined ? `Contests ${NOT_KNOWN}` : contests.map((one) => one.name).join(" · ") || "No contests";
      }),
      el("label", { class: "field" }, "Replace ", contestFile),
      button(document, "Use the shipped file", "Puts the contest file the program ships with in use.", { "data-act": "use_shipped_contests" }, () =>
        giveRequest("use_shipped_contests", {}, "contests"),
      ),
      refusalAt("contests"),
    );

    // files
    const exportAdif = button(document, "Export ADIF", "Gives every record of the shack log as an ADIF file.", { "data-control": "export_adif", "data-act": "export_log" }, async () => {
      const answer = await give("export_log", {});
      if (answer.taken) ask(ui, "save_file", { name: EXPORT_FILES.ADIF, text: answer.features.text });
    });
    const cabrilloContest = el("select", { "aria-label": "Contest of the Cabrillo file" });
    fields.push(() =>
      showChoice(
        cabrilloContest,
        (value("contests") ?? []).map((one) => ({ value: one.id, text: one.name })),
        cabrilloContest.value || (value("contests") ?? [])[0]?.id,
      ),
    );
    const exportCabrillo = button(document, "Export Cabrillo", "Gives the Cabrillo file of the contest chosen.", { "data-control": "export_cabrillo", "data-act": "export_cabrillo" }, async () => {
      if (!cabrilloContest.value) return;
      const answer = await give("export_cabrillo", { contest_id: cabrilloContest.value });
      if (answer.taken) ask(ui, "save_file", { name: EXPORT_FILES.CABRILLO, text: answer.features.text });
    });
    const header = el("div", { class: "grid" });
    for (const [name, label] of CABRILLO_FIELDS) {
      const input = el("input", { type: "text", size: "18", "data-setting": `cabrillo_header.${name}`, "aria-label": label });
      input.addEventListener("input", () => typed.add(`cabrillo_header.${name}`));
      input.addEventListener("change", () => {
        typed.delete(`cabrillo_header.${name}`);
        const whole = { ...(value("cabrillo_header") ?? {}) };
        const text = input.value.trim();
        if (text === "") delete whole[name];
        else whole[name] = text;
        input.wsjtRustShown = undefined;
        giveSetting("cabrillo_header", whole);
      });
      fields.push(() => {
        const given = value("cabrillo_header")?.[name] ?? "";
        if (!(document.activeElement === input && input.value !== input.wsjtRustShown)) {
          input.value = given;
          input.wsjtRustShown = given;
        }
      });
      header.append(el("label", { class: "field" }, `${label} `, input), refusalAt(`cabrillo_header.${name}`));
=======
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
    /** The editor of the tab strategies, once that has been opened; it keeps its edit on every tab. */
    let editor = null;
    /** The fields for a new member, which its Add alone gives. */
    const newMemberFields = [];
    for (const [name, title] of SECTIONS) {
      const control = button(document, title, `Shows ${title}.`, { role: "tab", "data-control": "section", "data-choice": name }, () => open(name, true));
      buttons.set(name, control);
      nav.append(control);
>>>>>>> 926c7a42ac00d908b8203a4894ed799c2d161a44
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
      if (asked !== null && waiting === 0) showTab(asked);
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
      ask(ui, "settings_tab", { section: name });
      shownTab.opened();
      handle.element.firstChild.scrollTop = 0;
      showValues();
      if (!handle.element.contains(document.activeElement)) buttons.get(name).focus();
    }
    function showValues() {
      setText(lineText, value("no_radio") === true ? CHOOSE_RADIO : "");
      shownTab.show();
      holdSettings();
    }

    /** What stands in a tab. Kept until Settings closes, so that what is typed for a new member, an
     * edit in the editor and a text kept over a stop of the server stay. */
    function buildTab(tabName) {
      const fields = [];
      const element = el("section", { "data-section": tabName, role: "tabpanel" });
      const tab = { name: tabName, element, opened() {} };
      tab.refusals = buildRefusals(asking.say, presses, element, () => handle.isOpen() && shownTab === tab);
      tab.show = () => {
        for (const show of fields) show();
      };

      const refusalAt = (path) => el("div", { class: "refusal", "data-refusal": path });
      /** Gives a request of this tab; its refusal shows at the field it names, else at `path`. A
       * change of a value or a member holds back the next tab until its answer. */
      const request = async (name, features, path, isChange = false) => {
        tab.refusals.clear();
        const press = presses();
        if (isChange) waiting += 1;
        const answer = await give(name, features, (text, refused) => tab.refusals.refuse(text, press, refused.field, path));
        if (isChange) {
          waiting -= 1;
          drawer?.answered(answer.taken);
        }
        showAll();
        return answer;
      };
      const change = (name, features, path) => request(name, features, path, true);
      const saveSetting = (name, given, path = name) =>
        change("save_shack", { ...revisionOf("revision"), changes: [{ [name]: given }] }, path);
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
            saveSetting(path, given);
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
      /** The rows of a list, or that it is not known; `controls` make a new member of it. */
      const listOf = (rows, name, label, keyOf, build, ...controls) => {
        const unknown = el("p", { class: "value-line", text: `${label} ${NOT_KNOWN}` });
        fields.push(() => {
          const list = value(name);
          unknown.hidden = list !== undefined;
          setMark(rows, "data-stale", isStale(name));
          // A row with a text kept over a stop of the server waits for its list.
          const isWaiting = list === undefined && hasTypedText(rows);
          if (!isWaiting) keepRows(rows, list ?? [], keyOf, build);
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
          setting("cq_words", "CQ words", "list", { help: "The shack's own CQ words, separated by spaces: a CQ with one of them is for the station." }),
          setting("operator_callsign", "Operator", "text", { nullable: true, size: "12" }),
          setting("qso_comment", "Comments", "text", { nullable: true, size: "40" }),
          setting("retain_qso_comment", "Retain the comments", "check"),
          setting("retain_tx_power", "Retain Tx Power", "check"),
          setting("retain_propagation_mode", "Retain Propagation Mode", "check"),
        ],
        radio: radioContent,
        operating: () => [
          setting("call_first", "Call 1st", "check"),
          setting("hold_tx", "Hold Tx Freq", "check"),
          setting("repetition_limit", "Repetition limit", "number"),
          setting("enable_ap", "Enable AP", "check"),
          setting("decode_depth", "Decode", "select", { choices: () => [{ value: "fast", text: "Fast" }, { value: "normal", text: "Normal" }, { value: "deep", text: "Deep" }] }),
          setting("super_fox_tolerance", "F Tol", "number"),
          setting("fox_verification_url", "OTP URL", "text", { size: "40" }),
          setting("display_settings.show_fox_codes", "Show OTP messages", "check"),
        ],
        wanted_and_contests: wantedContent,
        files: filesContent,
        psk_reporter: () => [
          setting("psk_spots_read", "Listen to PSK Reporter spots", "check"),
          setting("psk_spots_used", "Use PSK Reporter", "check"),
          setting("psk_spots_broker", "Broker", "text", { nullable: true }),
          setting("reception_reports_sent", "Enable PSK Reporter Spotting", "check"),
        ],
        strategies: () => {
          editor = buildEditor(change);
          fields.push(() => editor.show(isStale("operating_strategies", "contests")));
          return [el("p", { text: "The operating strategies and the contests' keys; saving one selects nothing." }), editor.element];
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
        const LEVEL_LISTS = ["tx_levels", "tx_powers", "tune_levels"];
        const DRIVE = Object.freeze({
          list: "tx_levels", member: "drive_db", act: "set_tx_level", min: -40, max: 0,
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
          const give = (text) => {
            const number = text === "" ? NaN : Number(text);
            if (Number.isInteger(number)) change(act, { band, [member]: number }, path);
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
          // text kept over it stays.
          const typed = [...levelRows.children].filter(hasTypedText).map((row) => row.dataset.band);
          const bands = [...new Set([...bandsOf("tx_powers"), ...bandsOf("tx_levels"), ...bandsOf("tune_levels"), ...typed])];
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
        const frequencyRow = () => {
          let row = null;
          let path = "";
          const text = el("span");
          const dialInput = el("input", { type: "text", size: "11" });
          const refusal = refusalAt("");
          const showDial = keepField(dialInput, () => (row ? megahertz(row.dial_frequency) : ""), (typed) => {
            const dialFrequency = hzOf(typed, path);
            if (dialFrequency === undefined) return false;
            change("update_entry", { collection: "working_frequencies", ...revisionOf("revision"), key: keyOf(row), frequency: { ...row, dial_frequency: dialFrequency } }, path);
            return true;
          });
          const remove = button(document, "Delete", "Deletes this working frequency.", { "data-act": "delete_entry", "data-choice": "working_frequencies" }, () =>
            change("delete_entry", { collection: "working_frequencies", ...revisionOf("revision"), key: keyOf(row) }, "working_frequencies"),
          );
          return {
            element: el("div", { class: "table-row mono" }, text, dialInput, remove, refusal),
            show(next, at) {
              row = next;
              // The place counts too: it names the field.
              path = `working_frequencies[${at + 1}].dial_frequency`;
              setText(text, `${words("operating_mode", row.operating_mode)} ${row.band}`);
              setMark(dialInput, "data-setting", path);
              setMark(dialInput, "aria-label", `Dial frequency of ${keyOf(row)} in MHz`);
              setMark(refusal, "data-refusal", path);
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
          const dialFrequency = hzOf(newDial.value.trim(), "working_frequencies");
          if (dialFrequency === undefined) return;
          const frequency = { operating_mode: newMode.value, band: newBand.value.trim().toLowerCase(), dial_frequency: dialFrequency };
          const answer = await change("create_entry", { collection: "working_frequencies", ...revisionOf("revision"), frequency }, "working_frequencies");
          if (!answer.taken) return;
          newBand.value = "";
          newDial.value = "";
        });
        const resetFrequencies = button(document, "Reset", "Puts WSJT-X's working frequencies in the place of these.", { "data-act": "reset_frequencies" }, () =>
          request("reset_frequencies", revisionOf("revision"), "working_frequencies"),
        );
        const frequencyRows = listOf(el("div", { class: "table" }), "working_frequencies", "Working frequencies", keyOf, frequencyRow, addFrequency, resetFrequencies);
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
          const pattern = newWanted.value.trim().toUpperCase();
          if (!pattern) return;
          const answer = await change("create_entry", { collection: "wanted_list", ...revisionOf("wanted_list_revision"), wanted: { pattern, added_utc_ms: 0 } }, "wanted_list");
          if (answer.taken) newWanted.value = "";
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
              change("delete_entry", { collection: "wanted_list", ...revisionOf("wanted_list_revision"), key: pattern }, "wanted_list"),
            ),
          ),
          show() {},
        });
        const wantedRows = listOf(el("ul", { class: "entries mono" }), "wanted_list", "Wanted list", (entry) => entry.pattern, wantedRow, newWanted, addWanted);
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
        for (const [name, label] of CABRILLO_FIELDS) {
          const path = `cabrillo_header.${name}`;
          const input = el("input", { type: "text", size: "18", "data-setting": path, "aria-label": label });
          const show = keepField(input, () => value("cabrillo_header")?.[name] ?? "", (text) => {
            const whole = { ...value("cabrillo_header") };
            if (text === "") delete whole[name];
            else whole[name] = text;
            saveSetting("cabrillo_header", whole, path);
          });
          fields.push(() => {
            show();
            markControl(input, "cabrillo_header");
          });
          header.append(el("div", {}, el("label", { class: "field" }, `${label} `, input), refusalAt(path)));
        }
        const targets = () => value("udp_targets") ?? [];
        const targetRow = (key) => {
          const at = Number(key);
          let target = {};
          const giveMember = (member, given) => saveSetting("udp_targets", targets().map((one, index) => (index === at ? { ...one, [member]: given } : one)), path(member));
          // A place in a list is counted from 1, as a refusal names it.
          const path = (member) => `udp_targets[${at + 1}].${member}`;
          const shows = [];
          const text = (member, label, size, isNumber) => {
            const input = el("input", { type: "text", inputmode: isNumber ? "numeric" : undefined, size, "data-setting": path(member), "aria-label": label });
            shows.push(
              keepField(input, () => String(target[member] ?? ""), (typed) => {
                const given = isNumber ? numberOf(typed, label, path(member)) : typed === "" ? null : typed;
                if (given === undefined) return false;
                giveMember(member, given);
                return true;
              }),
            );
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
          const enabled = box({ "data-setting": path("enabled"), "aria-label": "Enabled" }, () => target.enabled === true, (checked) => giveMember("enabled", checked));
          const messages = el("span", { class: "messages" });
          for (const message of UDP_MESSAGES) {
            const isSent = (one) => (target.messages ?? []).includes(one);
            const control = box({ "aria-label": message }, () => isSent(message), (checked) =>
              giveMember("messages", UDP_MESSAGES.filter((one) => (one === message ? checked : isSent(one)))),
            );
            messages.append(el("label", {}, control, ` ${message.replaceAll("_", " ")}`));
          }
          const remove = button(document, "Delete", "Deletes this external log.", { "data-control": "delete" }, () =>
            saveSetting("udp_targets", targets().filter((_, index) => index !== at)),
          );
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
              ...["address", "port", "enabled", "messages", "multicast_ttl", "multicast_interface"].map((member) => refusalAt(path(member))),
            ),
            show(next) {
              target = next;
              for (const show of shows) show();
            },
          };
        };
        const addTarget = button(document, "Add an external log", "Adds an external log at 127.0.0.1:2237.", { "data-control": "save" }, () =>
          saveSetting("udp_targets", [
            ...targets(),
            { address: "127.0.0.1", port: 2237, enabled: true, messages: ["heartbeat", "status", "decode", "qso_logged", "logged_adif", "close"], multicast_ttl: 1 },
          ]),
        );
        const udpRows = listOf(el("div", { class: "table" }), "udp_targets", "External logs", (_, at) => String(at), targetRow, addTarget);

        const LOCATIONS = "lotw_station_locations";
        const locations = () => value(LOCATIONS) ?? [];
        const LOCATION_MEMBERS = [
          { member: "callsign", label: "Callsign", size: "12", given: (text) => text.trim().toUpperCase() },
          { member: "name", label: "Station location", size: "24", given: (text) => text.trim() },
        ];
        /** The rows shown, in the order of the settings, each { key, at, location }. A row follows its
         * location through every change of the list, so that a text being typed in it is neither lost
         * nor given to another callsign. */
        let locationsShown = [];
        let locationsBuilt = 0;
        const newLocation = () => {
          locationsBuilt += 1;
          return { key: String(locationsBuilt), at: 0, location: null };
        };
        /** Brings the rows to the locations of the settings: a row goes on with the location of its
         * callsign, and with the one at its place where only the callsign there changed. */
        const placeLocations = () => {
          const left = new Set(locationsShown);
          const found = locations().map((location) => {
            const row = [...left].find((one) => one.location.callsign === location.callsign);
            left.delete(row);
            return row;
          });
          const before = locationsShown;
          locationsShown = locations().map((location, at) => {
            const isInPlace = before.length === found.length && left.has(before[at]) && before[at].location.name === location.name;
            const row = found[at] ?? (isInPlace ? before[at] : newLocation());
            left.delete(row);
            return Object.assign(row, { at, location });
          });
          return locationsShown;
        };
        const locationRow = (key) => {
          const row = locationsShown.find((one) => one.key === key);
          const path = (member) => `${LOCATIONS}[${row.at + 1}].${member}`;
          /** Gives the locations with a change of this row; that of a deleted location changes nothing. */
          const giveRow = (changed, member) => {
            if (placeLocations().includes(row)) saveSetting(LOCATIONS, changed(locations()), member && path(member));
          };
          const fieldsOfRow = LOCATION_MEMBERS.map(({ member, label, size, given }) => {
            const input = el("input", { type: "text", size, "aria-label": label });
            const refusal = refusalAt("");
            const show = keepField(input, () => row.location[member], (text) => {
              giveRow((all) => all.map((one, at) => (at === row.at ? { ...one, [member]: given(text) } : one)), member);
            });
            return { member, label: el("label", {}, `${label} `, input), input, refusal, show };
          });
          const remove = button(document, "Delete", "Deletes this station location.", { "data-act": "save_shack", "data-control": "delete", "data-choice": LOCATIONS }, () =>
            giveRow((all) => all.filter((_, at) => at !== row.at)),
          );
          return {
            element: el("div", { class: "table-row" }, ...fieldsOfRow.map((one) => one.label), remove, ...fieldsOfRow.map((one) => one.refusal)),
            show() {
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
          const added = Object.fromEntries(LOCATION_MEMBERS.map(({ member, given }, at) => [member, given(newLocationFields[at].value)]));
          const answer = await saveSetting(LOCATIONS, [...locations(), added]);
          if (!answer.taken) return;
          for (const field of newLocationFields) field.value = "";
        });
        const locationTable = el("div", { class: "table" });
        const locationsUnknown = el("p", { class: "value-line", text: `Station locations ${NOT_KNOWN}` });
        const logsWithoutLocation = el("ul", { class: "entries", "data-value": "logs_without_station_location" });
        fields.push(() => {
          locationsUnknown.hidden = value(LOCATIONS) !== undefined;
          keepRows(locationTable, placeLocations(), (row) => row.key, locationRow);
          for (const control of [...newLocationFields, addLocation]) markControl(control, LOCATIONS);
          setRows(
            logsWithoutLocation,
            (value("logs_without_station_location") ?? []).map((log) => ({
              key: log.callsign,
              content: log,
              build: () => el("li", { "data-callsign": log.callsign, text: `${log.callsign}: no station location · ${log.not_sent} QSOs not uploaded` }),
            })),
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
          locationsUnknown,
          locationTable,
          el("div", { class: "row" }, el("label", {}, "Callsign ", newLocationFields[0]), el("label", {}, "Station location ", newLocationFields[1]), addLocation),
          refusalAt(LOCATIONS),
          el("p", { class: "note", text: "The QSOs of a callsign without a station location are not uploaded." }),
          logsWithoutLocation,
        ];
      }

      const [, title] = SECTIONS.find(([name]) => name === tabName);
      element.append(el("h3", { text: title }), ...contents[tabName]());
      return tab;
    }

    const closing = () => {
      asked = null;
      shownTab.refusals.leave();
      ask(ui, "settings_tab", { section: null });
    };
    const handle = openOverlay(ui, { name: "settings", title: "Settings", halt: haltButton(document, give), closing }, [lineText, nav, place]);
    // A text kept over a stop of the server may stand in a tab that is not shown.
    handle.element.wsjtRustIsEdited = () => editor?.isEdited() === true || [...built.values()].some((tab) => hasTypedText(tab.element));
    handle.element.wsjtRustDrop = () => {
      for (const { element } of built.values()) {
        for (const input of element.querySelectorAll("input")) input.wsjtRustDrop?.();
      }
      for (const field of newMemberFields) field.value = "";
      editor?.drop();
    };
    handle.open = open;
    handle.show = showValues;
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
  /** Builds the editor.
   * @param {(name: string, features: object, path: string) => Promise<object>} change gives a request
   *   whose refusal shows at the field it names, else at `path` */
  function buildEditor(change) {
    const list = el("div", { class: "strategy-list", role: "list" });
    const form = el("div", { class: "strategy-form" });
    const reason = el("div", { class: "refusal", "data-refusal": "operating_strategies" });
    /** What the form edits: { kind: "strategy"|"contest"|"copy", key, draft }. */
    let editing = null;
    let isEdited = false;
    /** The question whether to leave an edit, once it has been asked. */
    let leaving = null;
    /** What the form was drawn of. */
    let drawn = "";
    const REASON = "operating_strategies";

    const isKnown = () => value("operating_strategies") !== undefined && value("contests") !== undefined;
    const strategies = () => value("operating_strategies") ?? [];
    const contests = () => value("contests") ?? [];
    const isBuiltIn = (name) => BUILT_INS.includes(name);

    function choose(next) {
      if (isEdited) {
        leaving = openQuestion(ui, {
          name: "leave_edited",
          text: "Leave this without saving? Your changes to it are lost.",
          halt: haltButton(document, give),
          answers: [
            { control: "yes", label: "Leave", help: "Drops the changes.", press: () => {
              isEdited = false;
              choose(next);
            } },
            { control: "cancel", label: "Cancel", help: "Keeps editing." },
          ],
        });
        return;
      }
      editing = next;
      setText(reason, "");
      drawForm();
      showList();
    }

    function showList() {
      const entries = [
        ...strategies().map((one) => ({ kind: "strategy", key: one.name, text: one.name, note: isBuiltIn(one.name) ? "built-in" : "" })),
        ...contests().map((one) => ({ kind: "contest", key: one.id, text: one.name, note: "contest" })),
      ];
      // Default first, then the built-ins, then the operator's own, then the contests.
      entries.sort((one, other) => order(one) - order(other));
      function order(entry) {
        if (entry.kind === "contest") return 3;
        if (entry.key === "Default") return 0;
        return isBuiltIn(entry.key) ? 1 : 2;
      }
      const unknown = { key: "-", content: "", build: () => el("p", { text: `Operating strategies ${NOT_KNOWN}` }) };
      const rows = isKnown() ? [] : [unknown];
      setRows(
        list,
        rows.concat(entries.map((entry) => ({
          key: `${entry.kind}/${entry.key}`,
          content: [entry, editing?.kind === entry.kind && editing?.key === entry.key],
          build: () => {
            const pick = button(document, "", `Edits ${entry.text}.`, { role: "listitem", "data-entry": entry.key, "data-kind": entry.kind }, () =>
              choose({ kind: entry.kind, key: entry.key, draft: null }),
            );
            pick.append(el("span", { text: entry.text }));
            if (editing?.kind === entry.kind && editing?.key === entry.key) pick.setAttribute("aria-current", "true");
            if (entry.note) pick.append(el("span", { class: "note", text: ` · ${entry.note}` }));
            return pick;
          },
        }))),
      );
    }

    function currentOf(target) {
      if (!target) return null;
      if (target.draft) return target.draft;
      if (target.kind === "contest") {
        const contest = contests().find((one) => one.id === target.key);
        return contest && { name: contest.name, ranking_keys: contest.ranking_keys, auto_keys: contest.auto_keys, operator_alert_sound: contest.operator_alert_sound };
      }
      return strategies().find((one) => one.name === target.key) ?? null;
    }

    const signature = () => JSON.stringify([editing, currentOf(editing) ?? null, isKnown()]);
    function drawForm() {
      drawn = signature();
      form.replaceChildren();
      const current = currentOf(editing);
      if (!current) {
        if (isKnown()) form.append(el("p", { text: "Choose an operating strategy or a contest." }));
        return;
      }
      const draft = structuredClone(current);
      const isContest = editing.kind === "contest";
      const builtIn = editing.kind === "strategy" && isBuiltIn(editing.key);
      const mark = () => {
        isEdited = true;
      };
      const name = el("input", { type: "text", size: "24", "data-setting": "name", "aria-label": "Name" });
      name.value = draft.name;
      if (isContest || builtIn) setDisabled(name, isContest ? "A contest's name is not edited." : "A built-in's name is not edited.");
      name.addEventListener("input", () => {
        draft.name = name.value.trim();
        mark();
      });
      form.append(el("label", { class: "field" }, "Name ", name), el("div", { class: "refusal", "data-refusal": "name" }));
      const keyRows = (keys, object, path) => {
        for (const spec of keys) {
          if (isContest && path === "ranking_keys" && !spec.contest) continue;
          form.append(keyControl(spec, object, `${path}.${spec.key}`, mark));
        }
      };
      form.append(el("h4", { text: "Ranking" }));
      keyRows(RANKING_KEYS, draft.ranking_keys, "ranking_keys");
      form.append(el("h4", { text: "Auto" }));
      keyRows(AUTO_KEYS, draft.auto_keys, "auto_keys");
      const sound = el("select", { "data-setting": "operator_alert_sound", "aria-label": "OperatorAlert" });
      showChoice(sound, [{ value: "", text: "Off" }, ...SOUNDS.map((one) => ({ value: one, text: one.replaceAll("_", " ") }))], draft.operator_alert_sound ?? "");
      setHelp(sound, "The sound of this strategy's OperatorAlerts; Off: they are listed and not heard.");
      sound.addEventListener("change", () => {
        if (sound.value === "") delete draft.operator_alert_sound;
        else {
          draft.operator_alert_sound = sound.value;
          ask(ui, "play_sound", { name: sound.value });
        }
        mark();
      });
      form.append(el("label", { class: "field" }, "OperatorAlert ", sound));

      const actions = el("div", { class: "row" });
      const saveButton = button(document, "Save", "Saves this; it selects nothing.", { "data-control": "save" }, async () => {
        // A text without the form its key needs is refused here, and nothing is given.
        const faulty = [...form.querySelectorAll("[data-setting]")].filter((control) => control.wsjtRustFault);
        for (const control of faulty) control.wsjtRustFault();
        if (faulty.length > 0) return;
        let answer;
        if (isContest) {
          const keys = { ranking_keys: draft.ranking_keys, auto_keys: draft.auto_keys };
          if (draft.operator_alert_sound) keys.operator_alert_sound = draft.operator_alert_sound;
          answer = await change("update_entry", { collection: "contest_keys", ...revisionOf("revision"), key: editing.key, contest_keys: keys }, REASON);
        } else if (editing.kind === "copy") {
          answer = await change("create_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), operating_strategy: draft }, REASON);
        } else {
          answer = await change("update_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), key: editing.key, operating_strategy: draft }, REASON);
        }
        if (!answer.taken) return;
        isEdited = false;
        editing = { kind: isContest ? "contest" : "strategy", key: isContest ? editing.key : draft.name, draft: null };
        drawForm();
        showList();
      });
      actions.append(saveButton);
      if (!isContest && editing.kind !== "copy") {
        actions.append(
          button(document, "Copy", `Makes a new operating strategy as a copy of ${draft.name}.`, { "data-control": "copy" }, () =>
            choose({ kind: "copy", key: `${current.name} copy`, draft: { ...structuredClone(current), name: `${current.name} copy` } }),
          ),
        );
      }
      if (!isContest && !builtIn && editing.kind !== "copy") {
        actions.append(
          button(document, "Delete", `Deletes ${draft.name}.`, { "data-control": "delete", "data-act": "delete_entry" }, async () => {
            const answer = await change("delete_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), key: editing.key }, REASON);
            if (answer.taken) {
              isEdited = false;
              choose({ kind: "strategy", key: "Default", draft: null });
            }
          }),
        );
      }
      if (isContest || builtIn) {
        const target = editing;
        actions.append(
          button(document, "Factory reset", `Sets ${draft.name} back to the values it ships with.`, { "data-control": "factory_reset" }, () =>
            openQuestion(ui, {
              name: "factory_reset",
              text: `Set ${draft.name} back to the values it ships with? Your changes to it are lost.`,
              halt: haltButton(document, give),
              answers: [
                {
                  control: "factory_reset",
                  label: "Factory reset",
                  help: "Sets it back.",
                  press: async () => {
                    const collection = target.kind === "contest" ? "contest_keys" : "operating_strategies";
                    const revision = revisionOf(target.kind === "contest" ? "revision" : "strategies_revision");
                    const answer = await change("delete_entry", { collection, ...revision, key: target.key }, REASON);
                    if (answer.taken) {
                      isEdited = false;
                      drawForm();
                    }
                  },
                },
                { control: "cancel", label: "Cancel", help: "Keeps it as it is." },
              ],
            }),
          ),
        );
      }
      form.append(actions);
      // An answer can draw it while the server stops.
      holdSettings();
    }

    const element = el("div", { class: "editor-place" }, reason, el("div", { class: "editor" }, list, form));
    choose({ kind: "strategy", key: "Default", draft: null });
    return {
      element,
      /** Whether it holds an edit that is not saved. */
      isEdited: () => isEdited,
      /** Drops the edit, and a copy that is not saved. */
      drop() {
        leaving?.close();
        isEdited = false;
        if (editing.draft) choose({ kind: "strategy", key: "Default", draft: null });
        else drawForm();
      },
      show(isStale) {
        setMark(list, "data-stale", isStale);
        showList();
        if (!isEdited && drawn !== signature()) drawForm();
      },
    };
  }

  /** The control of one key of an operating strategy. */
  function keyControl(spec, object, path, mark) {
    const label = el("label", { class: "field" }, `${spec.label} `);
    const refusal = el("div", { class: "refusal", "data-refusal": path });
    const given = object[spec.key];
    let control;
    /** Keeps why the control's text cannot be given, or null where it can. */
    const setFault = (text) => {
      control.wsjtRustFault = text === null ? undefined : () => setText(refusal, text);
      if (text === null) setText(refusal, "");
    };
    const set = (next) => {
      if (next === null || next === undefined) delete object[spec.key];
      else object[spec.key] = next;
      mark();
    };
    switch (spec.kind) {
      case "check":
      case "check?":
        control = el("input", { type: "checkbox" });
        control.checked = given === true;
        control.addEventListener("change", () => set(control.checked));
        break;
      case "number":
      case "number?":
        control = el("input", { type: "text", inputmode: "numeric", size: "6" });
        control.value = given ?? "";
        control.addEventListener("input", () => {
          const text = control.value.trim();
          const isAbsent = text === "" && spec.kind === "number?";
          const number = text === "" ? NaN : Number(text);
          setFault(isAbsent || Number.isFinite(number) ? null : `${spec.label} must be a number`);
          if (isAbsent) set(null);
          else if (Number.isFinite(number)) set(number);
          else mark();
        });
        break;
      case "one":
      case "one?": {
        control = el("select");
        const options = spec.choices.map((one) => ({ value: one, text: one.replaceAll("_", " ") }));
        showChoice(control, spec.kind === "one?" ? [{ value: "", text: "none" }, ...options] : options, given ?? "");
        control.addEventListener("change", () => set(control.value === "" ? null : control.value));
        break;
      }
      case "many":
        control = el("span", { class: "many" });
        for (const choice of spec.choices) {
          const box = el("input", { type: "checkbox", "aria-label": choice });
          box.checked = (given ?? []).includes(choice);
          box.addEventListener("change", () => set(spec.choices.filter((one) => control.querySelector(`[aria-label="${one}"]`).checked)));
          control.append(el("label", {}, box, ` ${choice.replaceAll("_", " ")}`));
        }
        break;
      case "bands":
        control = el("input", { type: "text", size: "30" });
        control.value = given?.bands?.join(" ") ?? "";
        control.addEventListener("input", () => {
          const bands = control.value.split(/[\s,]+/).filter(Boolean);
          set(bands.length > 0 ? { bands } : null);
        });
        break;
      case "list":
        control = el("input", { type: "text", size: "40" });
        control.value = (given ?? []).join(" ");
        control.addEventListener("input", () => set(control.value.split(/[\s,]+/).filter(Boolean)));
        break;
      case "inout": {
        control = el("span", { class: "inout" });
        const part = (which) => {
          const input = el("input", { type: "text", size: "20", "aria-label": `${spec.label} ${which}` });
          input.value = (given?.[which] ?? []).join(" ");
          input.addEventListener("input", () => {
            const next = { included: given?.included ?? [], excluded: given?.excluded ?? [], ...object[spec.key] };
            next[which] = input.value.split(/[\s,]+/).filter(Boolean).map((one) => one.toUpperCase());
            set(next);
          });
          return el("label", {}, `${which} `, input);
        };
        control.append(part("included"), part("excluded"));
        break;
      }
      case "since": {
        control = el("span", { class: "since" });
        const kind = el("select", { "aria-label": "Worked since" });
        showChoice(kind, [{ value: "", text: "none" }, { value: "all", text: "all" }, { value: "today", text: "today" }, { value: "from_to", text: "from … to" }], given?.kind ?? "");
        const first = el("input", { type: "date", "aria-label": "First date" });
        const last = el("input", { type: "date", "aria-label": "Last date" });
        first.value = given?.first_date ?? "";
        last.value = given?.last_date ?? "";
        const update = () => {
          if (kind.value === "") {
            set(null);
            return;
          }
          const next = { kind: kind.value };
          if (kind.value === "from_to") {
            if (first.value) next.first_date = first.value;
            if (last.value) next.last_date = last.value;
          }
          set(next);
        };
        for (const input of [kind, first, last]) input.addEventListener("change", update);
        control.append(kind, first, last);
        break;
      }
      default: {
        control = el("textarea", { rows: "3", cols: "40" });
        control.value = JSON.stringify(given ?? { included: [], excluded: [] });
        control.addEventListener("input", () => {
          let next;
          try {
            next = JSON.parse(control.value);
          } catch {
            setFault("This is no JSON: { \"included\": [...], \"excluded\": [...] }");
            mark();
            return;
          }
          setFault(null);
          set(next);
        });
        control.addEventListener("change", () => control.wsjtRustFault?.());
      }
    }
    control.setAttribute?.("data-setting", path);
    if (!control.hasAttribute("aria-label")) control.setAttribute("aria-label", spec.label);
    label.append(control);
    return el("div", { class: "setting" }, label, refusal);
  }

  // --- Showing it all ----------------------------------------------------------------------------
  function showAll() {
    if (!shown) return;
    showBar();
    showTabs();
    showProblems();
    showSlicesLost();
    showNewSettings();
    if (drawer?.isOpen()) drawer.show();
  }

  // The browser's own question while a typed change has not been given ('CL-227-01').
  view?.addEventListener("beforeunload", (event) => {
    if (!hasTyped(document)) return;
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
      setMark(ui, "data-stale", stale);
      showProblems();
      if (!stale && drawer?.isOpen()) drawer.connected();
    },
    stationPlace(letter) {
      const station = stationOf(letter);
      showTabs();
      return station.stationPlace;
    },
  };
}
