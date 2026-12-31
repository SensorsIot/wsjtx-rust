// WsjtRustUI::StationUI on the page: BandActivity, RxFrequency and Controls, with the Waterfall of
// waterfall.mjs.

import { buildAsking, buildKnown, buildProblems, buildRefusals, haltButton, withLinkEntries } from "./asking.mjs";
import {
  answerTo,
  ask,
  button,
  countPresses,
  hear,
  keepField,
  make,
  NOT_KNOWN,
  openOverlay,
  setDisabled,
  setHelp,
  setMark,
  setRows,
  setText,
  showChoice,
  sizeOf,
} from "./dom.mjs";
import { LICENCE_TEXT } from "./licence.mjs";
import { passedSince } from "./link.mjs";
import { buildBandActivity, buildRxFrequency, HEARD_HELP, isLate, tallyOf } from "./lists.mjs";
import { AUTO_HOLDS, buildWaterfall } from "./waterfall.mjs";
import {
  ERROR_ENTRIES,
  filled,
  hertz,
  HOUND_LIMIT_TEXT,
  megahertz,
  MESSAGE_LINES,
  RADIO_SIGNS,
  shortMegahertz,
  SLICE_NOT_SET_BACK,
  TX_CONDITIONS,
  utc,
  words,
} from "./words.mjs";

/** The special activities in the order the choice offers them. */
const ACTIVITIES = Object.freeze([
  "none",
  "na_vhf",
  "eu_vhf",
  "ww_digi",
  "arrl_digi",
  "field_day",
  "rtty",
  "hound",
]);

/** The activities whose QSO exchange stands beside the choice. */
const WITH_EXCHANGE = Object.freeze(["field_day", "rtty"]);

/** The ADIF enumeration Propagation Mode (WsjtRustShack::OwnStation::propagationMode). */
const PROPAGATION_MODES = Object.freeze([
  "AS", "AUE", "AUR", "BS", "ECH", "EME", "ES", "F2", "FAI", "GWAVE", "INTERNET", "ION", "IRL",
  "LOS", "MS", "RPT", "RS", "SAT", "TEP", "TR",
]);

/** The refusals of transmit and of the transmitter twin that are no problem of their own: the cause of
 * the first four is told as long as it holds, and the last is an outcome ('CL-037-02'). */
const REFUSALS_NOT_TOLD = Object.freeze([
  "shack_time_not_synchronized",
  "not_approved",
  "radio_not_ready",
  "swr_fault_lasts",
  "finding_ended",
]);

/** The problems that are an emergency halt cause, by that cause: told once, with the halt
 * ('CL-037-02'). */
const TOLD_WITH_HALT = Object.freeze({
  radio_error: ({ radioNotReady }) => ["key_not_confirmed", "link_error"].includes(radioNotReady),
  radio_differs: ({ radioNotReady }) => radioNotReady === "value_not_set_back",
  swr_fault: ({ levelWarning }) => levelWarning === "swr_fault",
});

/** What clears an emergency halt, by its cause ('CL-037-02'); none for operator_asked. */
const HALT_CLEARED_BY = Object.freeze({
  swr_fault: "a Tune tone that runs clean clears it",
  radio_differs: "a Tune clears it",
  radio_error: "a Tune clears it",
});

/** The functions of the radio the controls need, by the control ('CL-017-01'). */
const NEEDS = Object.freeze({
  cq: ["key_over_link"],
  auto: ["key_over_link"],
  tune: ["key_over_link"],
  find_level: ["key_over_link", "read_alc"],
});

const CONTEST_ACTIVITY = "The contest's activity is in force";

/** WSJT-X's online User Guides. */
const USER_GUIDE_URL = "https://wsjt.sourceforge.io/wsjtx.html";

/** Keeps the rows of a list in place when it becomes higher while it is scrolled to its end: the browser
 * would scroll it back, as nothing stands below its last row ('CL-113-01'). An element without content,
 * as high as the list is at any time, begins where the list is scrolled to. So the list can stay there,
 * and the empty room goes as it is scrolled up.
 * @param {HTMLElement} list */
function keepRoomBelow(list) {
  const room = make(list.ownerDocument, "div", { class: "room-below", "aria-hidden": "true" });
  list.append(room);
  const follow = () => {
    // A list that is not shown has no place.
    if (list.clientHeight > 0) room.style.top = `${list.scrollTop}px`;
  };
  list.addEventListener("scroll", follow, { passive: true });
}

/** Builds a StationUI. It reads the settings from the ShackUI's values: they cross the link once.
 * @param {HTMLElement} place
 * @param {string} letter
 * @param {(name: string, features: object) => Promise<object>} act
 * @param {() => number} now the time that passes, in ms, as `came` of Shown counts it
 * @param {object} page
 * @param {ReturnType<typeof import("./asking.mjs").buildOrders>} page.orders those of the page
 * @param {(text: string) => import("./asking.mjs").Said|undefined} page.say shows a text in the result
 *   line of the StationUI this station has then: it is built anew when it is detached or put back
 * @param {() => import("./shack_ui.mjs").SharedProblem[]} page.sharedProblems the present problems of
 *   the whole shack
 * @param {(section: string) => void} page.showSettings opens a section of the shack's Settings
 * @param {(text: string) => void} page.showCondition shows whether the station may transmit beside a
 *   detached StationUI
 * @returns {{show(shown: import("./link.mjs").Shown, shack: import("./link.mjs").Shown,
 *   names: string[]): void, tick(): void, say(text: string): void, stale(stale: boolean): void}}
 *   tick shows the seconds that have passed since the last value ('CL-010-16'), say shows a text in
 *   the result line */
export function buildStationUI(place, letter, act, now, page) {
  const document = place.ownerDocument;
  const el = (tag, attributes, ...children) => make(document, tag, attributes, ...children);
  const asking = buildAsking(document, act, page.orders);
  const give = asking.give;

  const ui = el("section", { class: "station", "data-ui": "station", "data-station": letter });
  const layer = ui;
  place.append(ui);

  let shown = null;
  let shack = null;
  const link = { isStale: false, isUpdated: false };
  let version = null;
  /** The highest id of an OperatorAlert this page has been given on this socket; null until the
   * socket's opening has given the history. */
  let highestAlert = null;
  let isOpening = true;
  const logged = [];

  const value = (name) => shown?.values.get(name);
  const shackValue = (name) => shack?.values.get(name);
  const isAuto = () => value("auto_on") === true;
  const callsCq = () => value("calls_cq") === true;
  const isAttenuated = () => value("actual_attenuator_db") > 0;
  const presses = countPresses(document);
  ui.wsjtRustIsWaiting = asking.isWaiting;
  ui.wsjtRustDrop = asking.drop;

  /** The values of the station and of the settings, of which the requests are made. */
  const known = buildKnown(() => shown);
  const shackKnown = buildKnown(() => shack);

  /** Gives a request that sets the value of this key, once the changes of it before are answered. */
  const changeValue = (key, name, features, isAtOnce = false) =>
    asking.change(key, { isAtOnce, give: (_, request) => request(name, features) });

  /** Gives the change of one of the values the request `name` carries together ('CL-073-01'): each goes
   * as last changed, else as the station gives it, and an absent one is left out.
   * @param {string} name
   * @param {string[]} fields the names of the values
   * @param {string} field the one changed
   * @param {string|null} given
   * @param {object} [of] further members of the change */
  const changeTogether = (name, fields, field, given, of = {}) =>
    asking.change(name, {
      ...of,
      field,
      given,
      give: async (changes, request) => {
        const values = Object.fromEntries(fields.map((one) => [one, known.value(one)]));
        for (const change of changes) values[change.field] = change.given;
        const features = Object.fromEntries(Object.entries(values).filter(([, one]) => one));
        const answer = await request(name, features);
        if (answer.taken) for (const change of changes) known.took(change.field, change.given);
        return answer;
      },
    });

  // --- The waterfall -----------------------------------------------------------------------------
  const waterfallPlace = el("div", { class: "part waterfall", "data-part": "waterfall" });
  const waterfall = buildWaterfall(waterfallPlace, (key, isAtOnce, name, features) => {
    changeValue(key, name, features, isAtOnce);
  });

  // --- The lists ---------------------------------------------------------------------------------
  const strategyText = el("span", { class: "strategy", "data-text": "strategy" });
  const contestText = el("span", { class: "contest", "data-text": "contest" });
  const lateText = el("span", { class: "late", "data-text": "late" });
  const ignoredButton = button(
    document,
    "Ignored",
    "Opens the ignore list: the callsigns and patterns Band Activity leaves out.",
    { "data-control": "ignored" },
    () => openIgnored(),
  );
  const alertsButton = button(
    document,
    "Alerts",
    "Opens the OperatorAlerts of this station, newest first.",
    { "data-control": "alerts" },
    () => openAlerts(),
  );
  const strategyLine = el(
    "div",
    { class: "strategy-line" },
    strategyText,
    contestText,
    lateText,
    el("span", { class: "spacer" }),
    ignoredButton,
    alertsButton,
  );
  const bandPlace = el("div", { class: "part band-activity", "data-part": "band_activity" });
  bandPlace.append(strategyLine);
  const bandActivity = buildBandActivity(bandPlace, {
    giveDxCall: (callsign) => give("dx_call_given", { station_letter: letter, callsign }),
    call: choose,
    offerChoices: (callsign, event) => offerChoices(callsign, event),
  });
  keepRoomBelow(bandPlace.querySelector(".list"));
  const rxPlace = el("div", { class: "part rx-frequency", "data-part": "rx_frequency" });
  const rxFrequency = buildRxFrequency(rxPlace, choose);
  const periodBar = el("progress", { class: "period-bar", "data-value": "period_gone_pct", max: "100", value: "0" });
  setHelp(periodBar, "The part of the current period gone by, on the shack time; red while this station transmits.");
  const lists = el("div", { class: "lists" }, bandPlace, periodBar, rxPlace);

  // --- The controls ------------------------------------------------------------------------------
  const controls = el("div", { class: "part controls", "data-part": "controls" });

  const select = (attributes, label, help) => {
    const control = el("select", { "aria-label": label, ...attributes });
    setHelp(control, help);
    return control;
  };
  const bandSelect = select(
    { "data-act": "choose_band" },
    "Band",
    "Chooses the band of this station's slice, or one working frequency of it; the radio moves there.",
  );
  bandSelect.addEventListener("change", async () => {
    const chosen = bandEntries().find((entry) => entry.text === bandSelect.value);
    showBand();
    if (chosen) chooseBand(chosen.request);
  });
  const bandShown = el("span", { "data-closed": "band", "aria-hidden": "true" });
  const bandChoice = el("span", { class: "band-choice" }, bandShown, bandSelect);
  const modeSelect = select(
    { "data-act": "set_operating_mode" },
    "Mode",
    "Chooses the OperatingMode of this station, FT8 or FT4.",
  );
  modeSelect.addEventListener("change", () => {
    const mode = modeSelect.value;
    showMode();
    if (mode) changeValue("operating_mode", "set_operating_mode", { operating_mode: mode });
  });
  const dial = el("input", {
    class: "dial",
    type: "text",
    inputmode: "decimal",
    size: "11",
    "aria-label": "Dial frequency in MHz",
    "data-act": "choose_band",
    "data-choice": "dial_frequency",
    "data-value": "actual_dial_frequency",
  });
  setHelp(dial, "The dial frequency the slice has, in MHz. Type another and press Enter: the radio goes there. Esc or leaving the field drops what is typed.");
  // Not keepField of dom.mjs: that gives a typed text also when the field is left, which here would move
  // the radio without being asked.
  let isDialTyped = false;
  const dropDial = () => {
    isDialTyped = false;
    showDialField();
  };
  dial.addEventListener("input", () => {
    isDialTyped = true;
  });
  dial.addEventListener("blur", dropDial);
  dial.addEventListener("keydown", (event) => {
    if (event.key === "Escape") dropDial();
    if (event.key !== "Enter" || event.repeat) return;
    const text = dial.value.trim();
    if (!isDialTyped && text !== "") return;
    dropDial();
    const frequency = hertz(text);
    if (frequency === null) asking.say("Frequency must be a number in MHz, for example 14.080");
    else chooseBand({ dial_frequency: frequency });
  });
  // Never disabled, also not by Auto: it changes no message and no transmission ('CL-008-23').
  const attenuator = button(
    document,
    RADIO_SIGNS.ATTENUATOR,
    "Switches the attenuator of the radio on or off; during a transmission, at its end. While it is on, the button is filled and shows by how much it weakens all received signals.",
    { "data-act": "set_attenuator", "data-value": "actual_attenuator_db", "aria-pressed": "false", hidden: true },
    async () => {
      const answer = await changeValue("attenuator", "set_attenuator", { on: !isAttenuated() });
      if (answer.taken && !answer.isHidden) asking.follow(attenuatorRefusalText);
    },
  );
  const preamp = el("span", { class: "radio-sign", "data-value": "actual_preamp", hidden: true });
  setHelp(preamp, "This preamp is on at the radio: it strengthens all received signals.");
  const strategySelect = select(
    { "data-act": "set_operating_strategy" },
    "Operating strategy or contest",
    "Chooses this station's operating strategy, or a contest for the whole shack.",
  );
  strategySelect.addEventListener("change", () => {
    const chosen = strategySelect.value;
    showStrategy();
    chooseStrategy(chosen);
  });
  const activitySelect = select(
    { "data-act": "set_special_activity" },
    "Special activity",
    "Chooses this station's special activity.",
  );
  activitySelect.addEventListener("change", () => {
    const activity = activitySelect.value;
    showActivity();
    if (activity) giveActivity("special_activity", activity);
  });
  const exchange = el("input", {
    type: "text",
    size: "12",
    "aria-label": "QSO exchange",
    "data-act": "set_special_activity",
    "data-choice": "qso_exchange",
    hidden: true,
  });
  setHelp(exchange, "The QSO exchange this station sends under Field Day or RTTY Roundup.");
  exchange.addEventListener("change", () => {
    const text = exchange.value.trim();
    exchange.wsjtRustShown = undefined;
    showActivity();
    if (known.value("special_activity")) giveActivity("qso_exchange", text === "" ? null : text);
  });
  const activityMark = el("span", { class: "activity-mark", "data-value": "special_activity", hidden: true });

  const press = (label, help, attributes, pressed) => button(document, label, help, attributes, pressed);
  const cq = press(
    "CQ",
    "Calls CQ at once; a QSO in progress ends. While the button is filled, a press ends the CQ: a transmission on the air runs to its end.",
    { "data-act": "start_cq", "aria-pressed": "false" },
    () => give(callsCq() ? "halt_qso" : "start_cq", {}),
  );
  const auto = press(
    "Auto",
    "Switches Auto on or off. Auto off leaves the QSO or the CQ in progress as it is.",
    { "data-act": "set_auto", "aria-pressed": "false" },
    () => give("set_auto", { on: !isAuto() }),
  );
  // Never disabled by Auto, unlike its neighbours ('CL-039-35'). It shares the key of the waterfall's
  // Tx controls, so that all changes of the Tx offset go out in the order they were pressed.
  const txToRx = press(
    "Tx=Rx",
    "Sets the Tx offset to the Rx offset and keeps it there until the next station is called, also while Auto is on. A transmission on the air stays where it is.",
    { "data-act": "move_to_rx_offset" },
    () => changeValue("tx_offset", "move_to_rx_offset", {}, true),
  );
  const tune = press(
    "Tune",
    "Sends a Tune tone, or ends the one that runs.",
    { "data-act": "set_tune" },
    () => give("set_tune", { enabled: value("tune_on") !== true }),
  );
  const haltQso = press(
    "Halt QSO",
    "Halts this station's QSO and drops the next station. A transmission on the air runs to its end.",
    { "data-act": "halt_qso" },
    () => give("halt_qso", {}),
  );
  const logAgain = press(
    "Log again",
    "Gives the last QSO this station kept to the external logs again; it logs nothing.",
    { "data-act": "log_again" },
    async () => {
      const answer = await give("log_again", { station_letter: letter });
      if (!answer.taken) return;
      const text = answer.features.given
        ? "Log again: sent again"
        : "Log again: no QSO of this station kept in this run";
      asking.say(text);
    },
  );
  const erase = press(
    "Erase",
    "Empties Rx Frequency; a double-click empties Band Activity too. On this page only.",
    { "data-control": "erase" },
    () => rxFrequency.erase(),
  );
  erase.addEventListener("dblclick", () => {
    rxFrequency.erase();
    bandActivity.erase();
  });
  const halt = haltButton(document, give);
  const settings = press(
    "Settings",
    "Opens this station's settings: its Tx power, its propagation mode and Set level.",
    { "data-control": "settings" },
    () => openSettings(),
  );
  const help = press("Help", "Opens the help: the pointer, the keys, the version and the licence.", { "data-control": "help" }, () =>
    openHelp(),
  );

  const autoLine = el("div", { class: "line", "data-text": "auto" });
  const nextText = el("span", { "data-value": "next_station" });
  const nextCancel = press(
    "Cancel",
    "Drops the next station: Auto does not call it. A call that has begun goes on.",
    { "data-act": "drop_next_station" },
    () => give("drop_next_station", {}),
  );
  const nextLine = el("div", { class: "line next-line", "data-text": "next_station", hidden: true }, nextText, nextCancel);
  const houndLine = el("div", { class: "line", "data-text": "hound_limit" });
  const loggedLine = el("div", { class: "line", "data-text": "logged" });
  const problems = buildProblems(document);

  controls.append(
    el(
      "div",
      { class: "selectors" },
      el(
        "div",
        { class: "row" },
        el("label", { class: "field" }, "Band ", bandChoice),
        el("label", { class: "field" }, "Mode ", modeSelect),
        el("label", { class: "field" }, dial, "MHz"),
        attenuator,
        preamp,
        el("label", { class: "field" }, "Strategy ", strategySelect),
        el("label", { class: "field" }, "Activity ", activitySelect),
        exchange,
        activityMark,
      ),
      problems.element,
    ),
    el("div", { class: "row buttons" }, cq, auto, txToRx, tune, haltQso, logAgain, erase, halt, settings, help),
    el("div", { class: "lines" }, autoLine, nextLine, houndLine, loggedLine, asking.line),
  );

  ui.append(waterfallPlace, lists, controls);

  // --- What the controls give --------------------------------------------------------------------
  /** Gives a ChooseBand with these features. */
  async function chooseBand(features) {
    const answer = await changeValue("band", "choose_band", features);
    // What became of it stands in bandRefusal alone, also when that does not change ('CL-010-16').
    if (answer.taken && !answer.isHidden) asking.follow(bandRefusalText);
  }

  function choose(met) {
    if (!met?.ranked) return;
    const ranked = { source: met.message.source, message_number: met.message.message_number };
    if (met.ranked.dxpedition_addressee) ranked.dxpedition_addressee = met.ranked.dxpedition_addressee;
    give("station_chosen", { ranked_message: ranked });
  }

  /** The choices on a row while they are open; they stay as they were opened, and only those opened
   * while Auto was off close when it goes on ('CL-037-05'). */
  let rowChoices = null;
  function offerChoices(callsign, event) {
    const choice = (label, help, name, press) =>
      button(document, `${label} ${callsign}`, help, { "data-act": name }, () => {
        rowChoices.close();
        press(name);
      });
    const changeWanted = (features) => (name) => asking.changeMember(name, "wanted_list", () => features, { refused: page.say });
    const isEntry = (shackValue("wanted_list") ?? []).some((entry) => entry.pattern === callsign);
    const ignore = choice(
      "Ignore",
      `Puts ${callsign} on the ignore list: Band Activity leaves it out.`,
      "ignore_command",
      (name) => give(name, { ignore_entry: callsign, ignore: true }),
    );
    const wanted = isEntry
      ? choice("Not wanted", `Takes the entry ${callsign} off the shack's wanted list.`, "delete_entry", changeWanted({ key: callsign }))
      : choice("Wanted", `Puts ${callsign} on the shack's wanted list.`, "create_entry", changeWanted({
          // The settings set the moment it was added.
          wanted: { pattern: callsign, added_utc_ms: 0 },
        }));
    const isUnderAuto = isAuto();
    rowChoices = openOverlay(layer, { name: "row_choices", question: true, keepsPage: true }, isUnderAuto ? [wanted] : [ignore, wanted]);
    rowChoices.isUnderAuto = isUnderAuto;
    const panel = rowChoices.element.firstChild;
    panel.classList.add("menu");
    const box = ui.getBoundingClientRect();
    const view = ui.ownerDocument.defaultView;
    const size = sizeOf(ui.ownerDocument);
    // Measured at the left edge, where they have all the width they can have.
    panel.style.left = "0";
    const { width, height } = panel.getBoundingClientRect();
    const right = Math.min(box.right, view.innerWidth) - 4;
    panel.style.left = `${Math.max(0, Math.min(event.clientX, right - width) - box.left) / size}px`;
    // Above the pointer where they would leave the window or reach the controls: they never lie over the
    // Emergency halt there.
    const bottom = Math.min(controls.getBoundingClientRect().top, view.innerHeight);
    const top = event.clientY + height <= bottom ? event.clientY : event.clientY - height;
    panel.style.top = `${(Math.max(0, box.top, top) - box.top) / size}px`;
  }

  /** Gives a choice of the selector of the strategies and the contests, which is one value; what is
   * selected when it is given decides its requests ('CL-039-04'). */
  function chooseStrategy(chosen) {
    const [kind, ...rest] = chosen.split(":");
    const name = rest.join(":");
    if (kind !== "contest" && kind !== "strategy") return;
    const selectContest = async (request, contest) => {
      const answer = await request("select_contest", contest === null ? {} : { contest_id: contest.id });
      if (answer.taken) shackKnown.took("selected_contest", contest);
      return answer;
    };
    asking.change("strategy", {
      async give(_, request) {
        if (kind === "contest") return selectContest(request, { id: name });
        if (shackKnown.value("selected_contest")) {
          const ended = await selectContest(request, null);
          if (!ended.taken) return ended;
        }
        return request("set_operating_strategy", { name });
      },
    });
  }

  function giveActivity(field, given) {
    changeTogether("set_special_activity", ["special_activity", "qso_exchange"], field, given);
  }

  // --- The overlays ------------------------------------------------------------------------------
  let ignored = null;
  function openIgnored() {
    if (ignored?.isOpen()) return;
    const entries = el("ul", { class: "entries mono" });
    const field = el("input", { type: "text", size: "14", "aria-label": "Callsign or pattern" });
    setHelp(field, "A callsign or a pattern with * and ?, 1 to 13 characters.");
    const reason = el("div", { class: "refusal", "data-refusal": "ignore_entry" });
    const box = el("div", {});
    const refusals = buildRefusals(asking.say, presses, box, () => overlay.isOpen());
    const command = (name, features) => {
      refusals.clear();
      const press = presses();
      return give(name, features, (text) => refusals.refuse(text, press, "ignore_entry"));
    };
    const add = button(document, "Add", "Adds the entry to the ignore list.", { "data-act": "ignore_command" }, async () => {
      const text = field.value;
      const entry = text.trim().toUpperCase();
      if (entry === "") return;
      const answer = await command("ignore_command", { ignore_entry: entry, ignore: true });
      if (answer.taken && field.value === text) field.value = "";
    });
    field.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.repeat) add.click();
    });
    const clear = button(document, "Clear", "Empties the ignore list.", { "data-act": "clear_ignore_list" }, () => command("clear_ignore_list", {}));
    const form = el("div", { class: "row" }, field, add, clear);
    box.append(form, reason, entries);
    const overlay = openOverlay(layer, { name: "ignored", title: "Ignored", halt: haltButton(document, give), closing: refusals.leave }, [box]);
    ignored = overlay;
    overlay.element.wsjtRustHoldsLoad = () => field.value.trim() !== "";
    ignored.show = () => {
      const list = value("ignore_list");
      const rows = (list ?? []).map((entry) => ({
        key: entry,
        content: entry,
        build: () => {
          const remove = button(document, "Remove", `Takes ${entry} off the ignore list.`, { "data-act": "ignore_command", "data-choice": entry }, () =>
            command("ignore_command", { ignore_entry: entry, ignore: false }),
          );
          if (isAuto()) setDisabled(remove, AUTO_HOLDS);
          return el("li", { "data-entry": entry }, el("span", { text: entry }), remove);
        },
      }));
      if (list === undefined) rows.push({ key: "-", content: "", build: () => el("li", { text: `The ignore list is ${NOT_KNOWN}` }) });
      else if (rows.length === 0) rows.push({ key: "-", content: "", build: () => el("li", { text: "The ignore list is empty" }) });
      setRows(entries, rows);
      for (const control of [field, add, clear]) setDisabled(control, isAuto() ? AUTO_HOLDS : null);
      for (const remove of entries.querySelectorAll("button")) setDisabled(remove, isAuto() ? AUTO_HOLDS : null);
    };
    ignored.show();
    field.focus();
  }

  let alerts = null;
  function openAlerts() {
    if (alerts?.isOpen()) return;
    const entries = el("ul", { class: "entries mono" });
    const clear = button(document, "Clear", "Empties this station's list of OperatorAlerts.", { "data-act": "clear_operator_alerts" }, () =>
      give("clear_operator_alerts", {}),
    );
    alerts = openOverlay(layer, { name: "alerts", title: "Alerts", halt: haltButton(document, give) }, [
      el("div", { class: "row" }, clear),
      entries,
    ]);
    alerts.show = () => {
      const history = value("operator_alert_history");
      const rows = [...(history ?? [])].reverse().map((entry) => ({
        key: String(entry.id),
        content: entry,
        build: () => el("li", { "data-alert": String(entry.id), text: alertText(entry) }),
      }));
      if (history === undefined) rows.push({ key: "-", content: "", build: () => el("li", { text: `The alerts are ${NOT_KNOWN}` }) });
      else if (rows.length === 0) rows.push({ key: "-", content: "", build: () => el("li", { text: "No alerts" }) });
      setRows(entries, rows);
      setDisabled(clear, isAuto() ? AUTO_HOLDS : null);
    };
    alerts.show();
  }

  let settingsDrawer = null;
  function openSettings() {
    if (settingsDrawer?.isOpen()) return;
    const power = el("input", { type: "text", size: "8", inputmode: "decimal", "data-setting": "tx_power", "aria-label": "Tx Power (W)" });
    setHelp(power, "The Tx power this station's QSOs are logged with, in W.");
    const mode = el("select", { "data-setting": "propagation_mode", "aria-label": "Propagation Mode" });
    setHelp(mode, "The propagation mode this station's QSOs are logged with.");
    const modeChoices = [{ value: "", text: "none" }, ...PROPAGATION_MODES.map((one) => ({ value: one, text: one }))];
    const box = el("div", {});
    const powerRefusal = el("div", { class: "refusal", "data-refusal": "tx_power" });
    const modeRefusal = el("div", { class: "refusal", "data-refusal": "propagation_mode" });
    const refusals = buildRefusals(asking.say, presses, box, () => overlay.isOpen());
    const giveFields = async (name, given) => {
      const press = presses();
      await changeTogether("set_log_fields", ["tx_power", "propagation_mode"], name, given, {
        isTypedWith: true,
        clear: refusals.clear,
        refused: (text, answer) => refusals.refuse(text, press, answer.field, name),
      });
      showFields();
    };
    const showPower = keepField(power, () => value("tx_power") ?? "", (text) => giveFields("tx_power", text === "" ? null : text));
    mode.addEventListener("change", () => {
      const chosen = mode.value === "" ? null : mode.value;
      // It shows as changed once the station gives it.
      showFields();
      giveFields("propagation_mode", chosen);
    });
    const level = button(
      document,
      "Set level",
      "Finds the audio drive of this station's band by a Tune: the shack raises it until the ALC shows.",
      { "data-act": "find_level" },
      () => {
        refusals.clear();
        give("find_level", {});
      },
    );
    const levelState = el("div", { class: "line", "data-value": "transmitter_refusal" });
    function showFields() {
      showPower();
      power.placeholder = value("tx_power") === undefined ? NOT_KNOWN : "";
      showChoice(mode, modeChoices, value("propagation_mode") ?? (value("propagation_mode") === null ? "" : undefined));
      for (const [control, name] of [[power, "tx_power"], [mode, "propagation_mode"]]) {
        const isKnown = value(name) !== undefined;
        setMark(control, "data-unknown", !isKnown);
        setDisabled(control, isAuto() ? AUTO_HOLDS : isKnown ? null : "Its value is not known yet");
      }
      setDisabled(level, disabledReason("find_level", true));
      const refusal = value("transmitter_refusal");
      setText(levelState, refusal ? `Set level: ${words("transmitter_refusal", refusal)}` : "");
    }
    box.append(
      el(
        "section",
        { "data-section": "log_fields" },
        el("h3", { text: "Log fields" }),
        el("label", { class: "field" }, "Tx Power (W) ", power),
        powerRefusal,
        el("label", { class: "field" }, "Propagation Mode ", mode),
        modeRefusal,
      ),
      el("section", { "data-section": "level" }, el("h3", { text: "Level" }), el("p", { text: "For this station's band." }), level, levelState),
    );
    const overlay = openOverlay(
      layer,
      { name: "settings", station: letter, title: `Station ${letter} · Settings`, halt: haltButton(document, give), closing: refusals.leave },
      [box],
    );
    settingsDrawer = overlay;
    settingsDrawer.show = showFields;
    showFields();
  }

  let helpDrawer = null;
  function openHelp() {
    if (helpDrawer?.isOpen()) return;
    const item = (text) => el("li", { text });
    const section = (title, ...children) => el("section", {}, el("h3", { text: title }), ...children);
    const versionLine = el("p", { "data-text": "version" });
    const licence = el("details", { open: true }, el("summary", { text: "GPL-3.0-only: the text of the licence" }), el("pre", { class: "licence", text: LICENCE_TEXT }));
    const guide = el("a", { href: USER_GUIDE_URL, target: "_blank", rel: "noopener", text: "WSJT-X's online User Guide" });
    helpDrawer = openOverlay(layer, { name: "help", title: "Help", halt: haltButton(document, give) }, [
      section(
        "The pointer",
        el(
          "ul",
          {},
          item("The waterfall: a click sets the Rx offset, a Shift-click the Tx offset; a click on the green bar of a free slot moves the Tx offset to its left edge; drag the divider below it to set its height."),
          item("Band Activity: a click, a tap or Enter on a row gives its callsign as the DX call; a double-click or a double tap calls the station at once, and a QSO in progress ends, but while Auto is on Auto calls it, as said below; the other button, or in some browsers a long press by touch, offers to ignore it, and to put it on the shack's wanted list or take its entry off."),
          item(`Band Activity, the column Heard: ${HEARD_HELP}`),
          item("Rx Frequency: a double-click or a double tap on a received row calls its station, as in Band Activity."),
          item("While Auto is on, a click still gives the DX call only. A double-click chooses the station Auto calls next, before the top line and before any caller, and Auto stays on. A station that has not answered is left for it at once; a QSO whose other station has answered is finished and logged first. Until its call begins it stands as Next: <callsign>, and a further double-click replaces it."),
          item("Cancel beside Next drops that station, and Auto goes on by itself. Halt QSO drops it too and ends the QSO or the call in progress; Auto stays on. An emergency halt and Auto off also drop it."),
          item("Erase: a click empties Rx Frequency, a double-click Band Activity too."),
          item("The offset fields: the wheel steps the offset; with Shift by ten."),
        ),
      ),
      section(
        "The keys",
        el(
          "ul",
          {},
          item("Tab moves from control to control; Enter and Space press the one that has the focus."),
          item("The arrow keys step the offset field that has the focus, with Shift by ten."),
          item("Enter in the field of the dial frequency sends the radio to what is typed there; Esc brings back the frequency it has."),
          item("Esc closes the open question, else the open overlay."),
          item("No other key does anything of its own."),
        ),
      ),
      section("The program", versionLine),
      section(
        "Notice",
        el("p", { text: "This program is an independent port of WSJT-X. It is not made or endorsed by the authors of WSJT-X." }),
        el("p", { text: "Its licence is GPL-3.0-only." }),
        licence,
      ),
      section(
        "Sources",
        el(
          "ul",
          {},
          item("WSJT-X, by Joe Taylor, K1JT, and the WSJT Development Group"),
          item("AD1C's country file (country-files.com)"),
          item("Club Log's most-wanted list"),
          item("PSK Reporter"),
        ),
        el("p", {}, guide),
      ),
    ]);
    helpDrawer.show = () => {
      const text = version ? `Version ${version.version} · build ${version.build}` : `Version ${NOT_KNOWN}`;
      setText(versionLine, text);
    };
    helpDrawer.show();
  }

  // --- What the station gives --------------------------------------------------------------------
  /** Why a control is disabled: the radio's lack first, then Auto; null where it acts. */
  function disabledReason(control, isHeldByAuto) {
    const abilities = value("radio_abilities");
    if (Array.isArray(abilities)) {
      const missing = (NEEDS[control] ?? []).find((ability) => !abilities.includes(ability));
      if (missing) return `The radio cannot ${words("radio_abilities", missing)}`;
    }
    return isHeldByAuto && isAuto() ? AUTO_HOLDS : null;
  }

  /** The entries of the band selector, one for each offer: its text, which no other entry has, and
   * the features of the ChooseBand it gives. */
  function bandEntries() {
    const offers = value("band_offers") ?? [];
    return offers.map((offer) => {
      const { band, dial_frequency } = offer;
      return { offer, text: `${band} · ${shortMegahertz(dial_frequency)} MHz`, request: { band, dial_frequency } };
    });
  }

  function bandRefusalText() {
    const refusal = value("band_refusal");
    return refusal ? words("band_refusal", refusal) : "";
  }

  function attenuatorRefusalText() {
    const refusal = value("attenuator_refusal");
    return refusal ? words("attenuator_refusal", refusal) : "";
  }

  function showBand() {
    const entries = bandEntries();
    const choices = entries.map(({ text }) => ({ value: text, text }));
    const band = value("band");
    // With no offer desired the band shows alone, as an absent choice.
    const desired = entries.find(({ offer }) => offer.desired)?.text ?? (band === undefined ? undefined : null);
    showChoice(bandSelect, choices, desired, band ?? "no band");
    setText(bandShown, band === undefined ? NOT_KNOWN : band ?? "no band");
    setDisabled(bandSelect, isAuto() ? AUTO_HOLDS : null);
  }

  function showMode() {
    const choices = [
      { value: "ft8", text: "FT8" },
      { value: "ft4", text: "FT4" },
    ];
    showChoice(modeSelect, choices, value("operating_mode"));
    setDisabled(modeSelect, isAuto() ? AUTO_HOLDS : null);
  }

  function showStrategy() {
    const strategies = shackValue("strategy_names") ?? [];
    const contests = shackValue("contest_names") ?? [];
    const choices = [
      ...strategies.map((one) => ({ value: `strategy:${one}`, text: one, group: "Strategy" })),
      ...contests.map((one) => ({ value: `contest:${one.id}`, text: one.name, group: "Contest" })),
    ];
    const contest = shackValue("selected_contest");
    const selected = value("selected_strategy");
    let chosen;
    if (contest) chosen = `contest:${contest.id}`;
    else if (selected) chosen = `strategy:${selected.name}`;
    else if (contest === undefined || selected === undefined) chosen = undefined;
    else chosen = null;
    showChoice(strategySelect, choices, chosen);
    setDisabled(strategySelect, isAuto() ? AUTO_HOLDS : null);
  }

  function showActivity() {
    const contest = shackValue("selected_contest");
    const shownActivity = contest ? value("activity_in_force") : value("special_activity");
    const choices = ACTIVITIES.map((one) => ({ value: one, text: words("special_activity", one) }));
    showChoice(activitySelect, choices, shownActivity);
    setDisabled(activitySelect, contest ? CONTEST_ACTIVITY : isAuto() ? AUTO_HOLDS : null);
    exchange.hidden = !WITH_EXCHANGE.includes(shownActivity);
    const given = value("qso_exchange") ?? "";
    const isTyping =
    document.activeElement === exchange && exchange.value !== exchange.wsjtRustShown;
    if (!isTyping) {
      exchange.value = given;
      exchange.wsjtRustShown = given;
    }
    setDisabled(exchange, isAuto() ? AUTO_HOLDS : null);
    const special = value("special_activity");
    activityMark.hidden = !special || special === "none";
    setText(activityMark, activityMark.hidden ? "" : words("special_activity", special));
    const isHound = special === "hound";
    setMark(activityMark, "data-state", isHound ? (value("hound_verified") === true ? "green" : "red") : null);
  }

  /** Tune with its rest, which runs down between two values, not below 0. */
  function showTune() {
    const remaining = value("tune_remaining_seconds");
    const isCounted = value("tune_on") === true && Number.isFinite(remaining);
    if (!isCounted) {
      setText(tune, "Tune");
      return;
    }
    const passed = passedSince(shown, "tune_remaining_seconds", now()) / 1000;
    setText(tune, `Tune · ${Math.max(0, Math.ceil(remaining - passed))} s`);
  }

  function showButtons() {
    const isOn = isAuto();
    setMark(auto, "aria-pressed", isOn ? "true" : "false");
    setText(auto, isOn ? "Auto on" : "Auto");
    setDisabled(auto, isOn ? null : disabledReason("auto", false));
    setMark(cq, "aria-pressed", callsCq() ? "true" : "false");
    // A CQ can be ended whatever the radio lacks; only Auto holds the button then.
    setDisabled(cq, callsCq() ? (isAuto() ? AUTO_HOLDS : null) : disabledReason("cq", true));
    const tuneOn = value("tune_on") === true;
    showTune();
    setMark(tune, "aria-pressed", tuneOn ? "true" : "false");
    setDisabled(tune, tuneOn ? null : disabledReason("tune", true));
    const isSwrFault =
      value("emergency_halt_cause") === "swr_fault" || value("transmitter_refusal") === "swr_fault_lasts";
    setMark(tune, "data-state", isSwrFault ? "red" : null);
  }

  /** The text for the TransmitCondition; null while it is not given. */
  function txText() {
    const condition = value("transmit_condition");
    return Object.hasOwn(TX_CONDITIONS, condition ?? "") ? TX_CONDITIONS[condition] : null;
  }

  /** Why Auto waits, the calls left and the CQ pause; empty while there is none of them. */
  function showAutoLine() {
    const parts = [];
    const wait = isAuto() ? value("wait_reason") : null;
    if (wait) parts.push(`Auto waits: ${words("wait_reason", wait)}`);
    const count = value("leave_count");
    if (count) parts.push(`leaves after ${count.remaining} more${count.staying ? " · staying" : ""}`);
    const cqLeft = value("cq_pause_left");
    if (Number.isFinite(cqLeft)) parts.push(`CQ pause · ${cqLeft} ${cqLeft === 1 ? "period" : "periods"} left`);
    setText(autoLine, parts.join(" · "));
  }

  function showNext() {
    const next = value("next_station");
    const refusal = next?.start_refusal;
    const why = refusal ? ` · not called: ${words("start_refusal", refusal)}` : "";
    setText(nextText, next ? `Next: ${next.callsign}${why}` : "");
    nextLine.hidden = !next;
  }

  function showNotices() {
    setText(houndLine, value("hound_limit_reached") === true ? HOUND_LIMIT_TEXT : "");
    setText(loggedLine, logged.map((one) => one.text).join(" · "));
  }

  /** Each completed contact keeps its own notice until its timer expires. */
  function showLogged(text) {
    const one = { text };
    logged.push(one);
    showNotices();
    const call = () => {
      logged.splice(logged.indexOf(one), 1);
      showNotices();
    };
    ask(ui, "after", { call, ms: MESSAGE_LINES.LOGGED_SECONDS * 1000 });
  }

  function showStrategyLine() {
    const contest = shackValue("selected_contest");
    const selected = value("selected_strategy");
    const continent = value("own_continent");
    let strategy = "";
    if (!contest) strategy = selected ? `Strategy: ${selected.name}` : selected === undefined ? `Strategy ${NOT_KNOWN}` : "";
    if (continent === null) strategy = [strategy, "Set the station's continent"].filter(Boolean).join(" · ");
    setText(strategyText, strategy);
    let contestLine = "";
    if (shackValue("selection_end")) contestLine = "Contest ended · not in the contest file";
    else if (contest) {
      const parts = [contest.name];
      const at = shackValue("contest_selected_at");
      if (at) parts.push(`selected ${at}`);
      const tally = tallyOf(shown);
      if (tally) parts.push(`${tally.qsos} QSOs · ${tally.multipliers} multipliers · score ${tally.score}`);
      contestLine = parts.join(" · ");
    }
    setText(contestText, contestLine);
    setText(lateText, isLate(shown) ? "Decoding fell behind" : "");
  }

  function showPeriod() {
    const gone = value("period_gone_pct");
    const isKnown = Number.isFinite(gone);
    periodBar.value = isKnown ? Math.min(100, Math.max(0, gone)) : 0;
    setMark(periodBar, "data-state", value("on_air") === true ? "red" : "green");
  }

  /** The button is there only while the radio tells its attenuator. */
  function showAttenuator() {
    const db = value("actual_attenuator_db");
    const isOn = isAttenuated();
    attenuator.hidden = !Number.isFinite(db);
    setMark(attenuator, "aria-pressed", isOn ? "true" : "false");
    setText(attenuator, isOn ? filled(RADIO_SIGNS.ATTENUATOR_ON, db) : RADIO_SIGNS.ATTENUATOR);
  }

  /** The sign shows only while a preamp is on: neither off nor a missing value has a mark. */
  function showPreamp() {
    const number = value("actual_preamp");
    const isOn = Number.isFinite(number) && number > 0;
    preamp.hidden = !isOn;
    setText(preamp, isOn ? filled(RADIO_SIGNS.PREAMP, number) : "");
  }

  /** The field shows the radio's frequency, but for what the operator is typing in it. */
  function showDialField() {
    // A field that is disabled or moved to another window can lose the focus without an event.
    isDialTyped = isDialTyped && !isAuto() && dial.ownerDocument.activeElement === dial;
    setDisabled(dial, isAuto() ? AUTO_HOLDS : null);
    if (isDialTyped) return;
    const dialHz = value("actual_dial_frequency");
    const text = Number.isFinite(dialHz) ? megahertz(dialHz) : "";
    if (dial.value !== text) dial.value = text;
    dial.placeholder = dialHz === null ? "no dial" : NOT_KNOWN;
  }

  function showDial() {
    showDialField();
    showAttenuator();
    showPreamp();
  }

  /** The problems of the station and of the whole shack in the one field ('CL-037-02'). */
  function showProblems() {
    const entries = [];
    const add = (name, text) => entries.push({ name, text });
    const shared = page.sharedProblems();
    const cause = value("emergency_halt_cause");
    const isToldWithHalt = TOLD_WITH_HALT[cause] ?? (() => false);
    const isSliceFault = value("value_not_set_back") === true;
    const isSliceToldWithHalt = isSliceFault && cause === "radio_differs";
    if (cause) {
      const reasons = shared.filter((one) => one.radioNotReady && isToldWithHalt(one)).map((one) => words("radio_not_ready", one.radioNotReady));
      if (isSliceToldWithHalt) reasons.push(SLICE_NOT_SET_BACK);
      const why = reasons.length > 0 ? reasons.join("; ") : words("emergency_halt_cause", cause);
      add("emergency_halt", ["Emergency halt", why, HALT_CLEARED_BY[cause]].filter(Boolean).join(" · "));
    }
    if (value("slice_live") === false || shared.some((one) => one.radioNotReady === "link_missing")) {
      add("receiver_not_ready", ERROR_ENTRIES.receiver_not_ready.text);
    }
    if (isSliceFault && !isSliceToldWithHalt) {
      add("slice_value_not_set_back", filled(ERROR_ENTRIES.slice_value_not_set_back.text, SLICE_NOT_SET_BACK));
    }
    for (const name of ["refusal", "transmitter_refusal"]) {
      const refusal = value(name);
      if (refusal && !REFUSALS_NOT_TOLD.includes(refusal)) add("tx_refused", filled(ERROR_ENTRIES.tx_refused.text, words(name, refusal)));
    }
    const audio = value("audio_condition");
    if (audio && audio !== "audio_running") {
      add("audio_not_ready", filled(ERROR_ENTRIES.audio_not_ready.text, words("audio_condition", audio)));
    }
    for (const target of value("udp_conditions") ?? []) {
      add("external_log_failed", filled(ERROR_ENTRIES.external_log_failed.text, target.address, words("udp_conditions", target.condition)));
    }
    for (const { name, text, section } of shared.filter((one) => !isToldWithHalt(one))) {
      entries.push({ name, text, press: section && (() => page.showSettings(section)) });
    }
    problems.show(withLinkEntries(ui, link, entries));
  }

  function showLabel() {
    const band = value("band");
    const bandText = band === undefined ? NOT_KNOWN : band ?? "no band";
    const condition = txText() ?? `Tx ${NOT_KNOWN}`;
    page.showCondition(condition);
    const label = `${letter} · ${bandText} · ${condition}`;
    if (label === ui.wsjtRustLabel) return;
    ui.wsjtRustLabel = label;
    ask(ui, "label", { letter, text: label });
  }

  function announce() {
    const history = value("operator_alert_history");
    if (!Array.isArray(history)) return;
    const highest = history.reduce((most, entry) => Math.max(most, entry.id), -1);
    if (isOpening || highestAlert === null) {
      isOpening = false;
      highestAlert = highest;
      return;
    }
    const display = shackValue("display_settings");
    const isShown = document.visibilityState !== "hidden";
    for (const entry of history) {
      if (entry.id <= highestAlert) continue;
      if (entry.calls_own_station) {
        if (display?.alert_sound && isShown) ask(ui, "play_sound", { name: "old_phone" });
        if (display?.alert_notification) ask(ui, "notify", { title: `${entry.callsign} calls you`, body: entry.message_text });
      } else {
        if (display?.alert_sound && isShown && entry.sound) ask(ui, "play_sound", { name: entry.sound });
        if (display?.alert_notification) {
          ask(ui, "notify", { title: `Alert ${entry.callsign}`, body: `${entry.message_text} · ${entry.selection_name}` });
        }
      }
    }
    highestAlert = Math.max(highestAlert, highest);
  }

  function showAll(names) {
    if (!shown || !shack) return;
    const shackShown = shack;
    // The ticks of the shack time and of the period touch the bar, the waterfall's clock and the ages in
    // Band Activity alone.
    if (names.length > 0 && names.every((name) => name === "period_gone_pct" || name === "current_time_ms")) {
      waterfall.show(shown, shackShown, names);
      showPeriod();
      if (names.includes("current_time_ms")) bandActivity.showTime(shackShown);
      return;
    }
    if (isAuto() && !rowChoices?.isUnderAuto) rowChoices?.close();
    bandActivity.show(shown, shackShown);
    rxFrequency.show(shown, shackShown);
    waterfall.show(shown, shackShown, names);
    showBand();
    showMode();
    showStrategy();
    showActivity();
    showButtons();
    showAutoLine();
    showNext();
    showNotices();
    showStrategyLine();
    showPeriod();
    showDial();
    showProblems();
    showLabel();
    setDisabled(haltQso, null);
    for (const overlay of [ignored, alerts, settingsDrawer, helpDrawer]) if (overlay?.isOpen()) overlay.show();
    if (names.includes("operator_alert_history")) announce();
    asking.showFollowed();
  }

  // --- What holds the UI tells it ----------------------------------------------------------------
  answerTo(ui, "say", ({ text }) => asking.say(text));
  hear(place, "item", ({ name, item }) => {
    if (name === "spectrum_row" || name === "detailed_spectrum_row") {
      waterfall.row(item);
      return;
    }
    if (name === "qso_kept" && item?.qso?.station_letter === letter) showLogged(`✓ Logged ${item.qso.call}`);
    if (name === "qso_in_log_already" && item) showLogged(`${item.other_callsign} is in the log already`);
  });
  hear(place, "sized", waterfall.redraw);
  hear(place, "updated", ({ isUpdated }) => {
    link.isUpdated = isUpdated;
    showProblems();
  });
  hear(place, "status", (status) => {
    version = status;
    if (helpDrawer?.isOpen()) helpDrawer.show();
  });

  return {
    show(nextShown, nextShack, names) {
      shown = nextShown;
      shack = nextShack;
      showAll(names);
    },
    tick() {
      if (shown) showTune();
    },
    say: asking.say,
    stale(stale) {
      link.isStale = stale;
      setMark(ui, "data-stale", stale);
      if (!stale) {
        isOpening = true;
        asking.endFollowed();
      }
      showProblems();
    },
  };
}

/** An OperatorAlert in the history's words ('CL-042-07'). */
function alertText(entry) {
  const mode = words("operating_mode", entry.operating_mode);
  const where = [entry.band, mode].filter(Boolean).join(" ");
  const snr = Number.isFinite(entry.snr_db) ? `${entry.snr_db} dB` : "";
  const head = `${utc(entry.period_start_ms)} ${entry.callsign} ${entry.message_text}`;
  return [head, entry.selection_name, where, snr].filter(Boolean).join(" · ");
}
