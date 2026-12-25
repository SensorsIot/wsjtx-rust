// WsjtRustUI::ShackUI on the page: the bar, the tabs and the shack's overlays.

import { buildAsking, buildProblems, haltButton, NO_ANSWER, openQuestion, withLinkEntries } from "./asking.mjs";
import {
  answerTo,
  ask,
  button,
  hear,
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
import { ERROR_ENTRIES, EXPORT_FILES, filled, megahertz, utc, words } from "./words.mjs";

/** The letters of the stations, in the order of their tabs. */
const LETTERS = Object.freeze(["A", "B", "C", "D", "E", "F"]);

/** WsjtRustSettings::BuiltinOperatingStrategies, Default first. */
const BUILT_INS = Object.freeze(["Default", "DXCC all", "New DXCC on band", "New DXCC", "Casual", "POTA/SOTA"]);

/** The sections of the ShackUI's drawer, in their order (ShackSettingsSection). */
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

/** The line above Settings while the shack has no radio ('CL-010-32'). */
const CHOOSE_RADIO = "Choose the radio";

/** The overlays of the ShackUI that are held while the server stops, and their controls that stay
 * usable ('CL-227-01'). */
const HELD_OVERLAYS = "[data-overlay=settings], [data-overlay=leave_edited], [data-overlay=factory_reset]";
const NEVER_HELD = "[data-act=emergency_halt_request], [data-control=section], [data-control=close], [data-control=cancel]";

/** The fields the operator types a text into. */
const TEXT_FIELDS = "input[type=text], input[type=number], textarea";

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
 * @returns {{show(shown: import("./link.mjs").Shown, names: string[]): void,
 *   stale(stale: boolean): void, stationPlace(letter: string): HTMLElement}} */
export function buildShackUI(place, act) {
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
  /** The last shack_closing given, also while a new socket has not given its own ('CL-227-01'). */
  let isStopping = false;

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
  function showBar() {
    const offered = value("slices_offered");
    sliceLabel.hidden = !(Number.isInteger(offered) && offered > 1);
    const choices = Number.isInteger(offered)
      ? Array.from({ length: Math.max(0, offered) }, (_, at) => ({ value: String(at + 1), text: String(at + 1) }))
      : [];
    const count = value("slice_count");
    showChoice(sliceCount, choices, count === undefined ? undefined : String(count));
    const ms = value("current_time_ms");
    setText(time, Number.isFinite(ms) ? utc(ms) : `Shack time ${NOT_KNOWN}`);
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
      newSettings?.close();
      newSettings = question === null ? null : buildNewSettings(question);
    }
    newSettings?.show();
    if (question !== null) setBehind(true);
    openCreated();
  }

  /** Opens Settings at shack once the settings this page asked for are there. */
  function openCreated() {
    if (!isCreatedHere || value("settings_question") !== "none") return;
    isCreatedHere = false;
    if (value("shack_closing") !== true) openSettings("shack", value("no_radio") === true ? CHOOSE_RADIO : "");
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
        closing: () => questionShown() !== question,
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
    /** The field holds no path still to be given: it holds no load of the page. */
    const markNothingToGive = () => {
      field.wsjtRustShown = field.value;
      setMark(field, "data-typed", null);
    };
    markNothingToGive();
    field.addEventListener("input", () => {
      if (field.value.trim() === "" || field.value === field.wsjtRustShown) markNothingToGive();
      else setMark(field, "data-typed", true);
    });
    const confirm = button(document, "Use this directory", "Names the directory for the next start of the server.", { "data-control": "save" }, () => {
      const path = field.value.trim();
      if (path === "") return;
      answerOnce(() => {
        markNothingToGive();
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

  let wasNoRadio = false;
  /** Whether the next values are the first of a new socket without a load, which open nothing. */
  let isNewSocket = false;
  function showNoRadio() {
    const noRadio = value("no_radio") === true;
    if (noRadio && !wasNoRadio && !isNewSocket) {
      if (drawer?.isOpen()) drawer.setLine(CHOOSE_RADIO);
      else openSettings("radio", CHOOSE_RADIO);
    }
    wasNoRadio = noRadio;
    isNewSocket = false;
  }

  // --- Requests to the settings -----------------------------------------------------------------
  const revisionOf = (name) => (Number.isInteger(value(name)) ? { expected_revision: value(name) } : {});

  /** Gives a SaveShack of one value; a view change has no revision ('CL-005-07'). */
  function save(path, given, isOperators, refused) {
    const features = { ...(isOperators ? revisionOf("revision") : {}), changes: [{ [path]: given }] };
    return give("save_shack", features, refused);
  }

  // --- The import of a log ----------------------------------------------------------------------
  // They stand in the drawer and outlive it: the result stays until the next import ('CL-227-01').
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

  importFile.addEventListener("change", async () => {
    const file = importFile.files?.[0];
    importFile.value = "";
    if (!file) return;
    setDisabled(importFile, "A log is being imported.");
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
    setDisabled(importFile, null);
    showImportLogs(answer.features?.callsign_log_counts ?? []);
    if (!answer.taken) {
      const fault = answer.features?.fault;
      setText(importResult, [answer.message, fault && faultText(fault)].filter(Boolean).join(" "));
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

  // --- The settings drawer ----------------------------------------------------------------------
  let drawer = null;

  /** Whether the text of a field is the operator's: typed and not given yet, or just given and still
   * in work. */
  const isTyping = (field) => field.hasAttribute("data-typed") || (document.activeElement === field && field.value !== field.wsjtRustShown);

  /** A field whose text a button beside it gives, not its own change. */
  const draftField = (attributes) => {
    const field = el("input", { type: "text", ...attributes });
    field.wsjtRustShown = "";
    field.wsjtRustIsDraft = true;
    return field;
  };
  const emptyDraft = (field) => {
    field.value = "";
    setMark(field, "data-typed", null);
  };

  /** Gives the text of a held field. The browser gives a change of its own only for what was typed
   * after the stop, and that comes after this one. */
  function finish(field) {
    field.dispatchEvent(new view.Event("change", { bubbles: true }));
    field.wsjtRustIsFinished = true;
  }

  /** Keeps the marks of what is typed in the drawer, and what is typed through a stop of the server
   * from being given by anything but the operator ('CL-227-01'). */
  function followTyping(element) {
    element.addEventListener("input", ({ target: field }) => {
      if (!field.matches(TEXT_FIELDS)) return;
      field.wsjtRustIsFinished = false;
      const isTyped = field.value !== field.wsjtRustShown || field.validity.badInput;
      if (!isTyped || !field.hasAttribute("data-typed")) setMark(field, "data-typed", isTyped);
    });
    element.addEventListener(
      "change",
      (event) => {
        const field = event.target;
        if (isStopping || (event.isTrusted && field.wsjtRustIsFinished)) event.stopPropagation();
        else if (!field.wsjtRustIsDraft) setMark(field, "data-typed", null);
        field.wsjtRustIsFinished = false;
      },
      true,
    );
    const finishes = (field) => !isStopping && field.matches("[data-typed=held]");
    element.addEventListener("focusout", ({ target: field }) => {
      // It keeps the focus where the window alone loses it.
      if (finishes(field) && document.activeElement !== field) finish(field);
    });
    element.addEventListener("keydown", ({ key, repeat, target: field }) => {
      if (key === "Enter" && !repeat && finishes(field) && field.matches("input")) finish(field);
    });
  }

  /** Holds the controls of Settings while the server stops, and lets them go after it. */
  function holdSettings() {
    const reason = isStopping ? "The server is stopping" : null;
    for (const overlay of ui.children) {
      if (!overlay.matches(HELD_OVERLAYS)) continue;
      for (const control of overlay.querySelectorAll("button, input, select, textarea")) {
        if (control.matches(NEVER_HELD)) continue;
        if (isStopping) {
          if (control.hasAttribute("data-typed") && !control.wsjtRustIsDraft) setMark(control, "data-typed", "held");
          // Now, while its change is not taken: the browser takes the focus of a disabled field later.
          if (document.activeElement === control) control.blur();
        }
        setHeld(control, reason);
      }
    }
  }

  /** Opens Settings at a section, with a line above it where one is given. */
  function openSettings(section, line = "") {
    if (!drawer?.isOpen()) drawer = buildDrawer();
    drawer.setLine(line);
    const at = drawer.element.querySelector(`[data-section="${section}"]`);
    at?.scrollIntoView?.({ block: "start" });
    at?.querySelector("input, select, button")?.focus();
  }

  function buildDrawer() {
    const fields = [];
    const lineText = el("p", { class: "drawer-line", "data-text": "settings_line" });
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
    // The places of a deleted row stay in the map, out of the document.
    const seenAt = (path) => (refusals.get(path)?.isConnected ? refusals.get(path) : undefined);
    const showRefusal = (field, path) => (text) => {
      const at = seenAt(field) ?? seenAt(path);
      if (at) setText(at, text);
      else asking.say(text);
    };
    const giveSetting = async (path, given) => {
      clearRefusals();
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
      const show = () => {
        const given = read();
        if (kind === "check") control.checked = given === true;
        else if (kind === "select") showChoice(control, options.choices(), given, options.none ?? "none");
        else {
          const text = given === undefined || given === null ? "" : Array.isArray(given) ? given.join(" ") : String(given);
          if (!isTyping(control)) {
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
      el("p", { class: "note", text: "A change restarts the server" }),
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
          setDisabled(input, held);
          // Only after the new start does it count that the levels are automatic.
          if (isTyping(input) && (held === null || isStopping)) return;
          setMark(input, "data-typed", null);
          input.wsjtRustShown = inUse;
          if (input.value !== inUse) input.value = inUse;
        },
      };
    };
    /** What shows the values of each band's row, by the band. */
    const levelShows = new Map();
    const levelRow = (band) => {
      const drive = levelField("tx_levels", band, "Audio drive (dB)", `The audio drive on ${band}, in dB below full scale.`, [-40, 0], (driveDb) => [
        "set_tx_level",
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
        refusalAt(`tx_levels.${band}`),
        refusalAt(`tx_powers.${band}`),
      );
    };
    fields.push(() => {
      const levels = value("tx_levels") ?? [];
      const powers = value("tx_powers") ?? [];
      const tunes = value("tune_levels") ?? [];
      // After a new start the twin gives its bands later than the drawer shows: a typed text keeps its row.
      const typedBands = [...levelRows.querySelectorAll("[data-typed]")].map((field) => field.closest("[data-band]").dataset.band);
      const bands = [...new Set([...[...powers, ...levels, ...tunes].map((one) => one.band), ...typedBands])];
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
    const newBand = draftField({ size: "6", "aria-label": "Band of the new working frequency" });
    const newDial = draftField({ size: "11", "aria-label": "Dial frequency in MHz" });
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
        emptyDraft(newBand);
        emptyDraft(newDial);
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
            dialInput.wsjtRustShown = dialInput.value;
            dialInput.addEventListener("change", () => {
              dialInput.wsjtRustShown = undefined;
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
    const newWanted = draftField({ size: "14", "aria-label": "Wanted callsign or pattern", "data-act": "create_entry", "data-choice": "wanted_list" });
    const addWanted = button(document, "Add", "Adds the entry to the wanted list.", { "data-act": "create_entry", "data-choice": "wanted_list" }, async () => {
      const pattern = newWanted.value.trim().toUpperCase();
      if (!pattern) return;
      const answer = await giveRequest("create_entry", { collection: "wanted_list", ...revisionOf("wanted_list_revision"), wanted: { pattern, added_utc_ms: 0 } }, "wanted_list");
      if (answer.taken) emptyDraft(newWanted);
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
      input.addEventListener("change", () => {
        const whole = { ...(value("cabrillo_header") ?? {}) };
        const text = input.value.trim();
        if (text === "") delete whole[name];
        else whole[name] = text;
        input.wsjtRustShown = undefined;
        giveSetting("cabrillo_header", whole);
      });
      fields.push(() => {
        const given = value("cabrillo_header")?.[name] ?? "";
        if (!isTyping(input)) {
          input.value = given;
          input.wsjtRustShown = given;
        }
      });
      header.append(el("label", { class: "field" }, `${label} `, input), refusalAt(`cabrillo_header.${name}`));
    }
    const udpRows = el("div", { class: "table" });
    const saveTargets = (targets) => giveSetting("udp_targets", targets);
    fields.push(() => {
      const targets = value("udp_targets") ?? [];
      setRows(
        udpRows,
        targets.map((target, at) => ({
          key: `${at}`,
          content: target,
          build: () => {
            const change = (member, given) => saveTargets(targets.map((one, index) => (index === at ? { ...one, [member]: given } : one)));
            // A place in a list is counted from 1, as a refusal names it.
            const path = (member) => `udp_targets[${at + 1}].${member}`;
            const text = (member, label, size, isNumber) => {
              const input = el("input", { type: isNumber ? "number" : "text", size, "data-setting": path(member), "aria-label": label });
              input.value = target[member] ?? "";
              input.wsjtRustShown = input.value;
              input.addEventListener("change", () => {
                input.wsjtRustShown = undefined;
                const given = input.value.trim();
                change(member, isNumber ? Number(given) : given === "" ? null : given);
              });
              return el("label", {}, `${label} `, input);
            };
            const enabled = el("input", { type: "checkbox", "data-setting": path("enabled"), "aria-label": "Enabled" });
            enabled.checked = target.enabled === true;
            enabled.addEventListener("change", () => change("enabled", enabled.checked));
            const messages = el("span", { class: "messages" });
            for (const message of UDP_MESSAGES) {
              const box = el("input", { type: "checkbox", "aria-label": message });
              box.checked = (target.messages ?? []).includes(message);
              box.addEventListener("change", () => {
                const next = UDP_MESSAGES.filter((one) => (one === message ? box.checked : (target.messages ?? []).includes(one)));
                change("messages", next);
              });
              messages.append(el("label", {}, box, ` ${message.replaceAll("_", " ")}`));
            }
            const remove = button(document, "Delete", "Deletes this external log.", { "data-control": "delete" }, () =>
              saveTargets(targets.filter((_, index) => index !== at)),
            );
            return el(
              "div",
              { class: "table-row" },
              text("address", "Address", "16"),
              text("port", "Port", "6", true),
              el("label", {}, enabled, " enabled"),
              messages,
              text("multicast_ttl", "TTL", "4", true),
              text("multicast_interface", "Interface", "12"),
              remove,
              ...["address", "port", "multicast_ttl", "multicast_interface", "messages"].map((member) => refusalAt(path(member))),
            );
          },
        })),
      );
    });
    const addTarget = button(document, "Add an external log", "Adds an external log at 127.0.0.1:2237.", { "data-control": "save" }, () =>
      saveTargets([
        ...(value("udp_targets") ?? []),
        { address: "127.0.0.1", port: 2237, enabled: true, messages: ["heartbeat", "status", "decode", "qso_logged", "logged_adif", "close"], multicast_ttl: 1 },
      ]),
    );
    const locationRows = el("div", { class: "table" });
    const stationLocations = () => value("lotw_station_locations") ?? [];
    const saveLocations = (locations) => giveSetting("lotw_station_locations", locations);
    /** What a text of a member of a LoTWStationLocation gives. */
    const locationGiven = { callsign: (text) => text.trim().toUpperCase(), name: (text) => text.trim() };
    /** The rows shown, in the order of the settings. A row follows its location through every change
     * of the list, so that a text being typed in it is neither lost, nor given before it is
     * finished, nor given to another callsign. */
    let locationsShown = [];
    let locationsBuilt = 0;
    const LOCATION_MEMBERS = [
      ["callsign", "Callsign", "12"],
      ["name", "Station location", "24"],
    ];
    const newLocationRow = () => {
      locationsBuilt += 1;
      const row = { key: `${locationsBuilt}`, at: 0, location: null, inputs: {}, refusals: el("div") };
      const labels = LOCATION_MEMBERS.map(([member, label, size]) => {
        const input = el("input", { type: "text", size, "aria-label": label });
        input.addEventListener("change", () => {
          input.wsjtRustShown = undefined;
          const given = locationGiven[member](input.value);
          giveLocations(row, (locations) => locations.map((one, at) => (at === row.at ? { ...one, [member]: given } : one)));
        });
        row.inputs[member] = input;
        return el("label", {}, `${label} `, input);
      });
      const remove = button(document, "Delete", "Deletes this station location.", { "data-act": "save_shack", "data-control": "delete", "data-choice": "lotw_station_locations" }, () =>
        giveLocations(row, (locations) => locations.filter((_, at) => at !== row.at)),
      );
      row.element = el("div", { class: "table-row" }, ...labels, remove, row.refusals);
      return row;
    };
    /** Brings the rows to the locations of the settings: a row goes on with the location of its
     * callsign, and with the one at its place where only the callsign there changed. */
    const placeLocations = () => {
      const locations = stationLocations();
      const left = new Set(locationsShown);
      const found = locations.map((location) => {
        const row = [...left].find((one) => one.location.callsign === location.callsign);
        left.delete(row);
        return row;
      });
      const before = locationsShown;
      locationsShown = locations.map((location, at) => {
        const inPlace = before.length === locations.length && left.has(before[at]) && before[at].location.name === location.name;
        const row = found[at] ?? (inPlace ? before[at] : newLocationRow());
        left.delete(row);
        row.at = at;
        row.location = location;
        return row;
      });
    };
    /** Gives the locations with a change of one row; that of a deleted location changes nothing. */
    const giveLocations = (row, changed) => {
      placeLocations();
      if (locationsShown.includes(row)) saveLocations(changed(stationLocations()));
    };
    fields.push(() => {
      placeLocations();
      setRows(
        locationRows,
        locationsShown.map((row) => ({ key: row.key, content: null, build: () => row.element })),
      );
      for (const row of locationsShown) {
        const paths = LOCATION_MEMBERS.map(([member]) => `lotw_station_locations[${row.at + 1}].${member}`);
        LOCATION_MEMBERS.forEach(([member], index) => {
          const input = row.inputs[member];
          input.setAttribute("data-setting", paths[index]);
          if (isTyping(input)) return;
          input.value = row.location[member];
          input.wsjtRustShown = row.location[member];
        });
        row.refusals.replaceChildren(...paths.map(refusalAt));
      }
    });
    const newLocationCallsign = draftField({ size: "12", "aria-label": "Callsign of the new station location" });
    const newLocationName = draftField({ size: "24", "aria-label": "Name of the new station location" });
    setHelp(newLocationName, "The name of the station location as TQSL lists it.");
    const addLocation = button(document, "Add", "Adds the station location of a callsign.", { "data-act": "save_shack", "data-control": "add", "data-choice": "lotw_station_locations" }, async () => {
      const location = { callsign: locationGiven.callsign(newLocationCallsign.value), name: locationGiven.name(newLocationName.value) };
      if (await saveLocations([...stationLocations(), location])) {
        emptyDraft(newLocationCallsign);
        emptyDraft(newLocationName);
      }
    });
    const logsWithoutLocation = el("ul", { class: "entries", "data-value": "logs_without_station_location" });
    fields.push(() =>
      setRows(
        logsWithoutLocation,
        (value("logs_without_station_location") ?? []).map((log) => ({
          key: log.callsign,
          content: log,
          build: () => el("li", { "data-callsign": log.callsign, text: `${log.callsign}: no station location · ${log.not_sent} QSOs not uploaded` }),
        })),
      ),
    );
    const filesSection = section(
      "files",
      "Files",
      el("h4", { text: "Log" }),
      el("label", { class: "field" }, "Import a log ", importFile),
      importResult,
      importLogs,
      importFaults,
      exportAdif,
      el("div", { class: "row" }, cabrilloContest, exportCabrillo),
      el("h4", { text: "Cabrillo header" }),
      header,
      el("h4", { text: "Country file" }),
      textOf("country_file_status", () => {
        const status = value("country_file_status");
        if (!status) return `Country file ${NOT_KNOWN}`;
        return `Country file ${status.version ?? ""} · ${words("country_file_status", status.source)} · ${status.dxcc_entity_count} DXCC entities`;
      }),
      button(document, "Update", "Fetches AD1C's country file anew.", { "data-act": "update_country_file" }, () =>
        giveRequest("update_country_file", {}, "country_file_status"),
      ),
      refusalAt("country_file_status"),
      el("h4", { text: "External logs" }),
      udpRows,
      addTarget,
      refusalAt("udp_targets"),
      el("h4", { text: "Operator link" }),
      textOf("web_bind", () => `Listens at ${value("web_bind") ?? NOT_KNOWN}`),
      textOf("web_origin", () => `Origin ${value("web_origin") ?? "that of the listener"}`),
      el("h4", { text: "Settings directory" }),
      setting("settings_directory", "Settings directory", "text", { nullable: true, size: "40" }),
      el("p", { class: "note", text: "Takes effect at the next start of the server." }),
      el("h4", { text: "Upload to LoTW" }),
      setting("tqsl_path", "TQSL path", "text", { nullable: true, size: "40" }),
      el("h5", { text: "Station locations" }),
      locationRows,
      el("div", { class: "row" }, el("label", {}, "Callsign ", newLocationCallsign), el("label", {}, "Station location ", newLocationName), addLocation),
      refusalAt("lotw_station_locations"),
      el("p", { class: "note", text: "The QSOs of a callsign without a station location are not uploaded." }),
      logsWithoutLocation,
    );

    // PSK Reporter
    const pskSection = section(
      "psk_reporter",
      "PSK Reporter",
      setting("psk_spots_read", "Listen to PSK Reporter spots", "check"),
      setting("psk_spots_used", "Use PSK Reporter", "check"),
      setting("psk_spots_broker", "Broker", "text", { nullable: true }),
      setting("reception_reports_sent", "Enable PSK Reporter Spotting", "check"),
    );

    // strategies
    const editorPlace = el("div", { class: "editor-place" });
    const strategiesSection = section(
      "strategies",
      "Operating strategies",
      el("p", { text: "The operating strategies and the contests' keys; saving one selects nothing." }),
      editorPlace,
    );
    openEditor(editorPlace);
    fields.push(() => editor.show());

    // display
    const displaySection = section(
      "display",
      "Display",
      setting("display_settings.theme", "Theme", "select", { choices: choices(["dark", "day", "night"]) }),
      setting("display_settings.waterfall_rows", "Waterfall rows", "select", { choices: () => [{ value: "detailed", text: "Detailed" }, { value: "thin", text: "Thin" }, { value: "off", text: "Off" }] }),
      setting("display_settings.flatten", "Flatten", "check"),
      setting("display_settings.spectrum_line", "Spectrum line", "check"),
      setting("display_settings.distance_in_miles", "Distances in miles", "check"),
      setting("display_settings.tx_messages_to_rx_frequency", "Tx messages to Rx Frequency", "check"),
      setting("display_settings.alert_sound", "Alerts: sound", "check"),
      setting("display_settings.alert_notification", "Alerts: browser notification", "check"),
    );

    const nav = el("nav", { class: "sections" });
    for (const [name, title] of SECTIONS) {
      nav.append(button(document, title, `Goes to ${title}.`, { "data-control": "section", "data-choice": name }, () => openSettings(name)));
    }
    // A close drops what is typed and not given: its fields go with the drawer ('CL-227-01').
    const handle = openOverlay(ui, { name: "settings", title: "Settings", halt: haltButton(document, give) }, [
      lineText,
      nav,
      shackSection,
      radioSection,
      operatingSection,
      wantedSection,
      filesSection,
      pskSection,
      strategiesSection,
      displaySection,
    ]);
    handle.setLine = (text) => setText(lineText, text);
    handle.show = () => {
      for (const show of fields) show();
      holdSettings();
    };
    followTyping(handle.element);
    handle.show();
    return handle;
  }

  // --- The editor of the operating strategies, in Settings' section strategies -------------------
  let editor = null;
  function openEditor(place) {
    const list = el("div", { class: "strategy-list", role: "list" });
    const form = el("div", { class: "strategy-form" });
    const reason = el("div", { class: "refusal", "data-refusal": "operating_strategies" });
    /** What the form edits: { kind: "strategy"|"contest"|"copy", key, draft }. */
    let editing = null;
    let isEdited = false;
    const setEdited = (edited) => {
      isEdited = edited;
      setMark(form, "data-typed", edited);
    };

    const strategies = () => value("operating_strategies") ?? [];
    const contests = () => value("contests") ?? [];
    const isBuiltIn = (name) => BUILT_INS.includes(name);

    function choose(next) {
      if (isEdited) {
        openQuestion(ui, {
          name: "leave_edited",
          text: "Leave this without saving? Your changes to it are lost.",
          halt: haltButton(document, give),
          answers: [
            { control: "yes", label: "Leave", help: "Drops the changes.", press: () => {
              setEdited(false);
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
      setRows(
        list,
        entries.map((entry) => ({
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
        })),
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

    function drawForm() {
      form.replaceChildren();
      const current = currentOf(editing);
      if (!current) {
        form.append(el("p", { text: "Choose an operating strategy or a contest." }));
        return;
      }
      const draft = structuredClone(current);
      const isContest = editing.kind === "contest";
      const builtIn = editing.kind === "strategy" && isBuiltIn(editing.key);
      const mark = () => setEdited(true);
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
          form.append(keyControl(spec, object, `${path}.${spec.key}`, mark), );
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
        setText(reason, "");
        for (const field of form.querySelectorAll("[data-typed=held]")) finish(field);
        const refused = (text, answer) => {
          const at = answer.field && form.querySelector(`[data-refusal="${cssPath(answer.field)}"]`);
          if (at) setText(at, text);
          else setText(reason, text);
        };
        let answer;
        if (isContest) {
          const keys = { ranking_keys: draft.ranking_keys, auto_keys: draft.auto_keys };
          if (draft.operator_alert_sound) keys.operator_alert_sound = draft.operator_alert_sound;
          answer = await give("update_entry", { collection: "contest_keys", ...revisionOf("revision"), key: editing.key, contest_keys: keys }, refused);
        } else if (editing.kind === "copy") {
          answer = await give("create_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), operating_strategy: draft }, refused);
        } else {
          answer = await give("update_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), key: editing.key, operating_strategy: draft }, refused);
        }
        if (!answer.taken) return;
        setEdited(false);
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
            const answer = await give("delete_entry", { collection: "operating_strategies", ...revisionOf("strategies_revision"), key: editing.key }, (text) => setText(reason, text));
            if (answer.taken) {
              setEdited(false);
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
                    const answer = await give("delete_entry", { collection, ...revision, key: target.key }, (text) => setText(reason, text));
                    if (answer.taken) {
                      setEdited(false);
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

    place.append(reason, el("div", { class: "editor" }, list, form));
    editor = {
      isOpen: () => place.isConnected,
      show() {
        showList();
        if (!isEdited) drawForm();
      },
    };
    choose({ kind: "strategy", key: strategies()[0]?.name ?? "Default", draft: null });
  }

  /** The control of one key of an operating strategy. */
  function keyControl(spec, object, path, mark) {
    const label = el("label", { class: "field" }, `${spec.label} `);
    const refusal = el("div", { class: "refusal", "data-refusal": path });
    const given = object[spec.key];
    let control;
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
        control = el("input", { type: "number", size: "6" });
        control.value = given ?? "";
        control.addEventListener("input", () => set(control.value === "" ? (spec.kind === "number?" ? null : 0) : Number(control.value)));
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
        control.addEventListener("input", mark);
        control.addEventListener("change", () => {
          try {
            set(JSON.parse(control.value));
            setText(refusal, "");
          } catch {
            setText(refusal, "This is no JSON: { \"included\": [...], \"excluded\": [...] }");
          }
        });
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
    isStopping = value("shack_closing") ?? isStopping;
    showBar();
    showTabs();
    showProblems();
    showSlicesLost();
    showNewSettings();
    if (drawer?.isOpen()) drawer.show();
  }

  // The browser's own question while a typed change has not been given ('CL-227-01').
  view?.addEventListener("beforeunload", (event) => {
    // A station's drawer marks no typed text.
    const field = document.activeElement;
    const isInWork = field?.matches("[data-overlay] input") && field.value !== (field.wsjtRustShown ?? field.value);
    if (!isInWork && !document.querySelector("[data-overlay] [data-typed]")) return;
    event.preventDefault();
    event.returnValue = "";
  });

  return {
    show(nextShown, names) {
      shown = nextShown;
      showAll(names);
      showNoRadio();
    },
    stale(stale) {
      if (stale && shown) isNewSocket = true;
      link.isStale = stale;
      setMark(ui, "data-stale", stale);
      showProblems();
    },
    stationPlace(letter) {
      const station = stationOf(letter);
      showTabs();
      return station.stationPlace;
    },
  };
}

/** A path of a refusal as a CSS attribute value. */
function cssPath(path) {
  return path.replaceAll('"', '\\"');
}
