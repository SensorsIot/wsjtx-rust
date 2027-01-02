// The entry of the BrowserPage: it opens the link, places the ShackUI and the StationUIs and gives
// each what the link brings. Importing it starts nothing; main.mjs calls start.
//
// How a test finds and works the page, whatever the look. A name is in snake case as on the link; a
// mark without a value is there or not.
//
// The frame and the parts
//   data-ui="shack" | data-ui="station" data-station="<letter>"   a UI
//   data-part="band_activity | rx_frequency | waterfall | controls"   a part of a StationUI
//   data-value="<name>"                 the place that shows a value, by its name on the link
//   data-stale                          on a UI, while the socket is lost; in a tab of Settings on
//                                       what shows a value that waits for the tab's answer
//   data-layout="wide | stacked"        on the body: the parts side by side or one below the other
//                                       (SCREEN_LAYOUT in words.mjs)
//   data-fitted                         on the root of a document on every device but a TouchDevice:
//                                       the body is laid out at full size and made
//                                       smaller as a whole, so that a computed style and an
//                                       offsetWidth are those at full size
//   data-measuring                      on that root while the page finds the size: what comes and goes
//                                       is left out
//   data-theme="dark | day | night"     on the body, also on that of a detached StationUI
//   data-state="green | red | error"    the fixed status colours, on the period bar, Tune, the
//                                       SWR and the activity's mark; absent while it has none of them
//   data-text="<name>"                  a line of text made of several values: strategy, contest,
//                                       late, and header in Band Activity; heard_reason, why a row has
//                                       its mark, there after a click or a tap on the mark;
//                                       heard in Rx Frequency; receive_level, not_ready (also
//                                       data-value receive_ready) in the waterfall; auto (why Auto
//                                       waits, the calls left, the CQ pause), hound_limit, logged
//                                       in the controls; result, the result line of each UI. Those
//                                       of the controls take no room while they have no text
//   data-value="transmit_condition"     beside "Back to the tabs" of a detached window, whether its
//                                       OwnStation may transmit; the tab says it in its label
// Rows
//   data-row="received | sent | tx_period | fox_result"   a row and its kind
//   data-source="<source>" data-message="<message_number>"   on a received row: its message; beside
//   data-dxpedition-addressee="first_callsign | second_callsign"   them where the message has two
//   data-earlier                        on the row of a caller on top of Band Activity who was heard
//                                       before the period shown
//   data-column="utc | db | dt | freq | message | dxcc | distance | heard_mark"   a cell
//   data-heard="surroundings | station"   on the cell heard_mark, the mark it has: a receiver near the
//                                       row's OtherStation, or that OtherStation itself, heard the
//                                       OwnStation; its title says why
//   data-highlight="<#rrggbb>"          on a received row and on the name of a HighlightClass in
//                                       the editor, the highlight it stands on
//   data-empty                          the line Band Activity shows in place of rows
// Errors and overlays
//   data-entry="<name>" data-severity="error | warn"   an entry of the field of problems, by its name
//                                       in ERROR_ENTRIES: in the controls of each StationUI, and in the
//                                       ShackUI itself only while the page shows no StationUI; a button
//                                       where a press does something about it
//   data-overlay="<name>"               an open overlay or question: settings (the ShackUI's or the
//                                       OwnStation's, as the UI it stands in), help, ignored,
//                                       alerts, shack_close, slice_lost with data-station,
//                                       row_choices (those on a row), factory_reset,
//                                       settings_question (that for new settings, CL-010-40)
//   data-section="<name>"               a section of Settings, the open tab for the ShackUI
//   data-unknown                        on what shows a setting that is not known: its control takes
//                                       no change
//   data-setting="<path>"               the control of a setting, by the path a refusal names it with
//                                       (callsign, display_settings.zero_db, udp_targets[2].address,
//                                       working_frequencies[<n>].dial_frequency with n from 1 in the
//                                       order the settings give the rows); in the editor
//                                       ranking_keys.worked_since holds .kind, .first_date and
//                                       .last_date, each with its own
//   data-highlight-class="<name>"       the line of a HighlightClass in the editor, inside
//                                       data-setting="highlights"; its controls are highlight_on,
//                                       highlight_background, highlight_up and highlight_down
//   data-criterion="<name>"             the line of a criterion in the editor, inside
//                                       data-setting="ranking_keys.order", those ticked first and in
//                                       their order; its controls are criterion_on, and while it is
//                                       ticked criterion_up and criterion_down
//   data-refusal="<path>"               the reason of a refusal, at the control of that path; in the
//                                       question for new settings settings_question
// Controls
//   data-act="<name>"                   the control that gives an act, by its name on the link. Where
//                                       several give one act, data-choice="<value>" tells them apart
//   data-control="<name>"               a control without an act of its own, or one of several that
//                                       give the same: erase, help, settings, tab, detach,
//                                       back_to_tabs, open_window (the last four with data-station),
//                                       ignored, alerts, close; yes, no and cancel in a question;
//                                       rx_offset and tx_offset (the fields, which carry
//                                       data-act set_rx_offset and set_tx_offset too), rx_minus, rx_plus,
//                                       tx_minus, tx_plus; zero, gain, speed, callsigns,
//                                       divider; import_log, export_adif, export_cabrillo,
//                                       refresh_audio, copy, delete, save, factory_reset;
//                                       highlight_on, highlight_background, highlight_up,
//                                       highlight_down, criterion_on, criterion_up,
//                                       criterion_down; section,
//                                       a tab of the ShackUI's Settings with data-choice="<section>",
//                                       aria-selected on the one shown and data-waiting on one asked
//                                       for that waits for the answer to a change;
//                                       other_directory (it shows the field of the path, whose
//                                       confirmation is the save beside it) and close in the question
//                                       for new settings
// The waterfall (waterfall.mjs says what its canvas shows)
//   data-canvas="waterfall | spectrum_line"   the canvases
//   data-line="rx | tx"                 the Rx and the Tx line over the waterfall, each with its
//                                       bracket
//   data-slot="<lo_hz>-<hi_hz>"         the bar of a free slot
//   data-callsign="<callsign>"          the callsign on a decoded signal, with the data-source and
//                                       data-message of its message, its data-highlight, and
//                                       data-grey; hidden while it is not whole at its place
//   data-pointer data-hz="<Hz>" data-level="<level>"   the pointer's read-out; data-level absent
//                                       where no row lies under it

import {
  answerTo,
  ask,
  button,
  closeByEscape,
  dropTyped,
  hasTyped,
  helpOnFocus,
  holdsLoad,
  make,
  markKeyboardFocus,
  setMark,
  setText,
  tell,
} from "./dom.mjs";
import { buildOrders } from "./asking.mjs";
import { getRadioList, giveAct, openLink, SUBPROTOCOL, uploadLogFile } from "./link.mjs";
import { buildShackUI } from "./shack_ui.mjs";
import { buildStationUI } from "./station_ui.mjs";
import { SCREEN_LAYOUT } from "./words.mjs";

/** What start takes from the browser beside the document and the window; a test gives its own.
 * @typedef {object} Browser
 * @property {(name: string) => void} playSound plays an OperatorAlertSound once, by its name in
 *   snake case; that of an OtherStation that calls the shack is old_phone
 * @property {(title: string, body: string) => void} notify shows a notification of the browser
 * @property {(letter: string, place: string|null) => Window|null} openWindow opens the window of a
 *   detached StationUI at its window_place, anywhere at null, or gives null where the browser
 *   refuses. The window has an empty document of this origin: the page builds the StationUI in its
 *   body, so that it is found there by the same names, and feeds it over its own one socket
 * @property {() => void} reload loads the BrowserPage again
 * @property {(name: string, text: string) => void} saveFile gives a file to the browser as a
 *   download, by its name in EXPORT_FILES */

/** The key in the sessionStorage of the window under which the page keeps the build it has last
 * loaded itself again for, the one station.status gave ('CL-051-02'). For that build it never does it
 * again by itself. */
export const RELOADED_BUILD_KEY = "wsjt-rust.reloaded_build";

/** How long the place of a detached window stays the same, in ms, until its move or resize has ended
 * ('CL-010-30'). The page reads screenX, screenY, innerWidth and innerHeight of the window by a
 * timer, since no event tells of a move, and gives window_place as the features window.open takes:
 * "left=<x>,top=<y>,width=<w>,height=<h>". */
export const WINDOW_STILL_MS = 500;

/** The title of a window of the page. By it alone the shack finds its AppWindows on its PC and tells
 * them apart ('CL-103-02'); crates/shack/src/operating_system/app_windows.rs reads it.
 * @param {string} origin the page's own
 * @param {object} of
 * @param {string} [of.label] what the window of a detached StationUI shows ('CL-010-16'); none for the
 *   window of the page itself
 * @param {boolean} [of.isConnected] whether the page has its socket; it counts for that window alone
 * @returns {string} */
export function windowTitle(origin, { label, isConnected = false }) {
  if (label !== undefined) return `${label} · wsjt-rust · ${origin}`;
  return isConnected ? `wsjt-rust · ${origin}` : `wsjt-rust · No link · ${origin}`;
}

/** How often the UIs look at the seconds they count by themselves ('CL-010-16'), and the page whether
 * it can load a new build ('CL-051-02'), in ms. */
const SECONDS_LOOK_MS = 200;

/** How near the size of everything comes to the largest one at which all fits. */
const SIZE_STEP = 1e-4;

/** A height no list has: by it the lists are as low as the style sheet lets them be. */
const NO_SPARE = -1e5;

/** Keeps the layout of a document of the page. On every device but a TouchDevice the
 * body is laid out at full size, as wide and as high as the window is at that size, and made smaller
 * as a whole: so no text breaks otherwise at another size. The size is found without the lines, the
 * problems and the results, which come and go: they take their room from the lists, and only where
 * these have no more to give does everything become smaller ('CL-113-01'). The height left over goes
 * to the lists.
 * @param {Document} doc
 * @param {Window} win
 * @param {HTMLElement} last the last element of the body that takes room
 * @param {() => void} sized called when the size or the width at full size has changed
 * @returns {{fit(): void, hold(pointerId: number): void, close(): void}} fit finds the size anew;
 *   hold keeps it until this pointer is released */
function keepLayout(doc, win, last, sized) {
  const root = doc.documentElement;
  const touch = win.matchMedia("(pointer: coarse)");
  let size = 1;
  let widthShown = null;
  /** The height the lists have beyond their usual one; below 0 where they have given some up. */
  let spare = 0;
  /** The height taken when the size was found; null where it must be found anew. */
  let known = null;
  /** Ends the hold; null while the size is not held. */
  let release = null;
  /** The least `spare` during the hold. */
  let heldSpare = 0;

  /** Lays the body out and gives the height it takes, all at full size. */
  const lay = (width, height, nextSize, nextSpare) => {
    size = nextSize;
    spare = nextSpare;
    root.style.setProperty("--view-width", width);
    root.style.setProperty("--view-height", `${height}px`);
    root.style.setProperty("--size", String(size));
    root.style.setProperty("--spare", `${spare}px`);
    // The thinnest line that shows at this size.
    root.style.setProperty("--hairline", `${Math.ceil(1 / size)}px`);
    return taken();
  };
  const taken = () => last.getBoundingClientRect().bottom / size;

  /** The largest size at which all fits with this `spare`. A smaller size gives more width at full
   * size, and so never needs more height. */
  function largestSize(width, height, ofSpare) {
    lay("min-content", 0, 1, ofSpare);
    // All fits at `low`; at none above `high`.
    let low = 0;
    let high = Math.min(1, width / doc.body.getBoundingClientRect().width);
    let isHighTried = false;
    let at = high;
    for (let tries = 0; tries < 24 && high - low > SIZE_STEP; tries += 1) {
      const roomFor = height / lay(`${width / at}px`, 0, 1, ofSpare);
      if (roomFor < at) {
        high = at;
        isHighTried = true;
        low = Math.max(low, roomFor);
        at = low;
      } else {
        low = at;
        if (roomFor < high) {
          high = roomFor;
          isHighTried = false;
        }
        at = isHighTried ? (low + high) / 2 : high;
      }
    }
    return low;
  }

  function fit() {
    const { innerWidth: width, innerHeight: height } = win;
    if (!(width > 0 && height > 0)) return;
    const isTouch = touch.matches;
    const isWide = !isTouch || (width >= SCREEN_LAYOUT.MIN_WIDTH_PX && height >= SCREEN_LAYOUT.MIN_HEIGHT_PX);
    setMark(doc.body, "data-layout", isWide ? "wide" : "stacked");
    setMark(root, "data-fitted", !isTouch);
    const sizeBefore = doc.wsjtRustSize;
    if (isTouch) {
      size = 1;
      spare = 0;
      known = null;
      for (const name of ["--view-width", "--view-height", "--size", "--spare", "--hairline"]) root.style.removeProperty(name);
    } else {
      // A list laid out higher or lower on the way can lose its place.
      const places = [...doc.querySelectorAll(".list, .scroll")].map((list) => [list, list.scrollTop]);
      const layAll = (at) => {
        const viewHeight = height / at;
        const usual = lay(`${width / at}px`, viewHeight, at, 0);
        known = lay(`${width / at}px`, viewHeight, at, viewHeight - usual);
        return known <= viewHeight + 0.1;
      };
      let next = size;
      if (!release) {
        setMark(root, "data-measuring", true);
        next = largestSize(width, height, 0);
        setMark(root, "data-measuring", false);
      }
      if (!layAll(next) && !release) layAll(Math.min(next, largestSize(width, height, NO_SPARE)));
      for (const [list, top] of places) if (list.scrollTop !== top) list.scrollTop = top;
    }
    doc.wsjtRustSize = size;
    const isOther = sizeBefore !== size || widthShown !== width;
    widthShown = width;
    if (isOther) sized();
  }

  /** After a change of what the document shows: finds the size anew where another height is needed. */
  function check() {
    if (touch.matches) return;
    const now = taken();
    if (release) {
      spare = Math.max(heldSpare, win.innerHeight / size - (now - spare));
      root.style.setProperty("--spare", `${spare}px`);
    } else if (known === null || Math.abs(now - known) > 0.1) fit();
  }

  fit();
  win.addEventListener("resize", fit);
  touch.addEventListener("change", fit);
  const changes = new win.MutationObserver(check);
  changes.observe(doc.body, { subtree: true, childList: true, characterData: true, attributes: true });
  return {
    fit,
    hold(pointerId) {
      release?.();
      heldSpare = Math.min(0, spare);
      const ended = (event) => {
        if (event.pointerId === pointerId) release?.();
      };
      release = () => {
        release = null;
        win.removeEventListener("pointerup", ended);
        win.removeEventListener("pointercancel", ended);
        // The waterfall now takes the height the settings give, and that change finds the size.
        known = null;
      };
      win.addEventListener("pointerup", ended);
      win.addEventListener("pointercancel", ended);
    },
    close() {
      release?.();
      changes.disconnect();
      win.removeEventListener("resize", fit);
      touch.removeEventListener("change", fit);
    },
  };
}

/** The browser's own sounds, notifications, windows, reload and downloads.
 * @param {Document} document
 * @param {Window} window
 * @returns {Browser} */
export function browserOf(document, window) {
  let audio = null;
  const context = () => {
    const Context = window.AudioContext ?? window.webkitAudioContext;
    if (!Context) return null;
    audio ??= new Context();
    if (audio.state === "suspended") audio.resume?.();
    return audio;
  };
  return {
    playSound(name) {
      const sound = context();
      if (sound) playTones(sound, SOUNDS[name] ?? SOUNDS.beep);
    },
    notify(title, body) {
      const Note = window.Notification;
      if (!Note) return;
      const show = () => new Note(title, { body });
      if (Note.permission === "granted") show();
      else if (Note.permission === "default") {
        Promise.resolve(Note.requestPermission?.()).then((given) => {
          if (given === "granted") show();
        });
      }
    },
    openWindow(letter, place) {
      const features = place ?? "popup,width=1366,height=800";
      try {
        return window.open("", `wsjt-rust-station-${letter}`, features) ?? null;
      } catch {
        return null;
      }
    },
    reload() {
      window.location.reload();
    },
    saveFile(name, text) {
      const url = window.URL.createObjectURL(new window.Blob([text], { type: "text/plain;charset=utf-8" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = name;
      document.body.append(link);
      link.click();
      link.remove();
      window.setTimeout(() => window.URL.revokeObjectURL(url), 1000);
    },
  };
}

/** The OperatorAlertSounds, made by the page: each tone [Hz, start s, length s], with the old phone
 * ring's 20 Hz warble. */
const SOUNDS = Object.freeze({
  old_phone: { warble: 20, tones: [[440, 0, 0.4], [480, 0, 0.4], [440, 0.6, 0.4], [480, 0.6, 0.4]] },
  bell: { tones: [[880, 0, 1.2], [1320, 0, 0.8]] },
  chime: { tones: [[660, 0, 0.6], [880, 0.25, 0.8]] },
  beep: { tones: [[1000, 0, 0.2]] },
});

function playTones(audio, { tones, warble }) {
  const now = audio.currentTime;
  for (const [hz, at, length] of tones) {
    const tone = audio.createOscillator();
    const level = audio.createGain();
    tone.frequency.value = hz;
    level.gain.setValueAtTime(0.0001, now + at);
    level.gain.exponentialRampToValueAtTime(0.15, now + at + 0.01);
    level.gain.exponentialRampToValueAtTime(0.0001, now + at + length);
    if (warble) {
      const beat = audio.createOscillator();
      const depth = audio.createGain();
      beat.frequency.value = warble;
      depth.gain.value = 0.1;
      beat.connect(depth).connect(level.gain);
      beat.start(now + at);
      beat.stop(now + at + length);
    }
    tone.connect(level).connect(audio.destination);
    tone.start(now + at);
    tone.stop(now + at + length + 0.05);
  }
}

/** The detail of the rows a StationUI asks for, by the setting waterfall_rows ('CL-006-08'). */
const DETAILS = Object.freeze({ detailed: "detail", thin: "thin", off: "off" });

/** Starts the BrowserPage in a document.
 * @param {Document} document its visibilityState says whether the page is hidden
 * @param {Window} window its socket, its requests, its timers and its sessionStorage
 * @param {Browser} browser
 * @returns {{close(): void}} close ends its socket and its timers and closes its windows */
export function start(document, window, browser) {
  const fetch = window.fetch.bind(window);
  const now = () => window.performance.now();
  const ownBuild = document.body.dataset.build ?? "";
  const takeAway = [];
  const ownStations = new Map();
  /** The windows of detached StationUIs this page has open, by letter. */
  const windows = new Map();
  /** The layout of each document of the page. */
  const layouts = new Map();
  let shackShown = null;
  let isConnected = false;
  /** The build station.status named, while it is another than the page's own. */
  let otherBuild = null;
  let isClosing = false;

  const shackPlace = make(document, "div", { class: "shack-place" });
  document.body.append(shackPlace);
  const orders = buildOrders((name) => shackShown?.values.get(name));
  const actOf = (letter) => orders.counting((name, features) => giveAct(fetch, letter, name, features));
  const shackUI = buildShackUI(shackPlace, actOf(null), now, orders);
  prepare(document, window, shackPlace);
  answerAll(document.body);
  showLink();

  /** Shows in the title of the page whether it has its socket. */
  function showLink() {
    document.title = windowTitle(window.location.origin, { isConnected });
  }

  /** What every document of the page needs: the layout, Esc, the mark of and the help on focus. */
  function prepare(doc, win, last) {
    const layout = keepLayout(doc, win, last, () => {
      for (const { place } of ownStations.values()) if (place.ownerDocument === doc) tell(place, "sized", {});
    });
    layouts.set(doc, layout);
    const escape = closeByEscape(doc);
    const focusMark = markKeyboardFocus(doc);
    const help = helpOnFocus(doc);
    takeAway.push(() => {
      layout.close();
      escape();
      focusMark();
      help();
    });
    showTheme(doc);
  }

  function showTheme(doc) {
    const theme = shackShown?.values.get("display_settings")?.theme ?? "dark";
    if (doc.body.dataset.theme !== theme) doc.body.dataset.theme = theme;
  }

  /** The document of the page and those of its open windows. */
  function documents() {
    const open = [...windows.values()].filter((one) => !one.window.closed);
    return [document, ...open.map((one) => one.window.document)];
  }

  /** Answers what the UIs inside an element ask. */
  function answerAll(element) {
    answerTo(element, "say", ({ text }) => {
      if (text) console.info(text);
    });
    answerTo(element, "reload", () => browser.reload());
    answerTo(element, "radio_list", () => getRadioList(fetch));
    answerTo(element, "settings_tab", ({ section }) => link.settings(section));
    answerTo(element, "drop_typed", () => documents().forEach(dropTyped));
    answerTo(element, "has_typed", () => orders.isWaiting() || documents().some(hasTyped));
    answerTo(element, "upload_log", ({ file, progress }) => uploadLogFile(fetch, file, progress));
    answerTo(element, "save_file", ({ name, text }) => browser.saveFile(name, text));
    answerTo(element, "play_sound", ({ name }) => browser.playSound(name));
    answerTo(element, "notify", ({ title, body }) => browser.notify(title, body));
    answerTo(element, "open_window", ({ letter, place }) => openStationWindow(letter, place));
    answerTo(element, "tab_chosen", () => window.setTimeout(placeStations, 0));
    answerTo(element, "after", ({ call, ms }) => window.setTimeout(call, ms));
    answerTo(element, "hold_size", ({ pointerId }) => layouts.get(element.ownerDocument)?.hold(pointerId));
    answerTo(element, "label", ({ letter, text }) => {
      const open = windows.get(letter);
      if (open) open.window.document.title = windowTitle(window.location.origin, { label: text });
      ask(shackUI.stationPlace(letter), "label", { letter, text });
    });
  }

  // --- The link ---------------------------------------------------------------------------------
  const link = openLink({
    openSocket: () => {
      const scheme = window.location.protocol === "https:" ? "wss" : "ws";
      return new window.WebSocket(`${scheme}://${window.location.host}/ws`, SUBPROTOCOL);
    },
    after: (call, ms) => {
      const timer = window.setTimeout(call, ms);
      return () => window.clearTimeout(timer);
    },
    now,
    changed,
    ended(letter) {
      takeStationAway(letter);
      // As long as the shack names the letter, a page opened now shows an empty StationUI there.
      placeStations();
    },
    connected(isOpen) {
      isConnected = isOpen;
      showLink();
      if (isOpen) orders.connected();
      // Of the socket before nothing decides: the whole opening of the next one does.
      otherBuild = null;
      shackUI.stale(!isOpen);
      for (const ownStation of ownStations.values()) ownStation.ui.stale(!isOpen);
    },
    opened(status) {
      otherBuild = status.build !== ownBuild ? status.build : null;
      shackUI.wsjtRustStatus = status;
      for (const ownStation of ownStations.values()) tell(ownStation.place, "status", status);
      tellUpdated();
      maybeReload();
    },
  });

  const seconds = window.setInterval(() => {
    shackUI.tick();
    for (const ownStation of ownStations.values()) ownStation.ui.tick();
    // What held the load of a new build can end without a value of the link.
    maybeReload();
  }, SECONDS_LOOK_MS);
  takeAway.push(() => window.clearInterval(seconds));

  function tellUpdated() {
    const isUpdated = otherBuild !== null;
    tell(shackPlace, "updated", { isUpdated });
    for (const ownStation of ownStations.values()) tell(ownStation.place, "updated", { isUpdated });
  }

  function changed({ ownStation, names, item }) {
    if (ownStation === null) {
      shackShown = link.shown(null);
      shackUI.show(shackShown, names);
      showTheme(document);
      for (const open of windows.values()) showTheme(open.window.document);
      placeStations();
      for (const one of ownStations.values()) one.ui.show(link.shown(one.letter), shackShown, names);
      // Also what waits of a StationUI that has been built anew since.
      if (orders.isStopping()) orders.close();
    } else {
      const one = ownStations.get(ownStation);
      if (one && item) tell(one.place, "item", { name: names[0], item });
      const isRow = ["spectrum_row", "detailed_spectrum_row", "qso_kept", "qso_in_log_already"].includes(names[0]);
      if (one && shackShown && !(item && isRow)) one.ui.show(link.shown(ownStation), shackShown, names);
    }
    maybeReload();
  }

  // --- The StationUIs ---------------------------------------------------------------------------
  function takeStationAway(letter) {
    ownStations.get(letter)?.place.replaceChildren();
    ownStations.delete(letter);
  }

  /** Builds each active OwnStation's StationUI where it shows, and asks for its rows. */
  function placeStations() {
    if (!shackShown) return;
    const values = shackShown.values;
    const active = values.get("attached_letters") ?? [];
    const places = values.get("station_ui_places") ?? [];
    for (const [letter, open] of windows) {
      // A window opened at a detach waits for the place to come; it closes once the place, having
      // named it detached, names it a tab again.
      const isDetached = places.find((one) => one.station_letter === letter)?.detached === true;
      if (isDetached) open.isKept = true;
      if ((open.isKept && !isDetached) || !active.includes(letter)) closeStationWindow(letter, false);
      else if (open.window.closed) closeStationWindow(letter, true);
    }
    for (const letter of active) {
      const open = windows.get(letter);
      const where = open ? open.body : shackUI.stationPlace(letter);
      const known = ownStations.get(letter);
      if (known?.place === where) continue;
      if (known) known.place.replaceChildren();
      const place = where;
      const say = (text) => ownStations.get(letter)?.ui.say(text);
      const showSettings = (section) => {
        shackUI.openSettings(section);
        if (!windows.has(letter)) return;
        // The browser may leave the page behind the window of the OwnStation: the window says where
        // to look.
        window.focus();
        say("Settings is open on the page");
      };
      const showCondition = (text) => {
        if (open) setText(open.condition, text);
      };
      const { sharedProblems } = shackUI;
      const ui = buildStationUI(place, letter, actOf(letter), now, { orders, say, sharedProblems, showSettings, showCondition });
      ownStations.set(letter, { letter, place, ui });
      if (!isConnected) ui.stale(true);
      if (shackUI.wsjtRustStatus) tell(place, "status", shackUI.wsjtRustStatus);
      if (otherBuild !== null) tell(place, "updated", { isUpdated: true });
      ui.show(link.shown(letter), shackShown, [...link.shown(letter).values.keys()]);
    }
    for (const letter of ownStations.keys()) if (!active.includes(letter)) takeStationAway(letter);
    askRows();
  }

  /** Asks for the rows of each StationUI this page shows, by the setting ('CL-006-08'). */
  function askRows() {
    const rows = shackShown?.values.get("display_settings")?.waterfall_rows;
    const detail = DETAILS[rows] ?? "off";
    for (const letter of ["A", "B", "C", "D", "E", "F"]) {
      const known = ownStations.get(letter);
      const isShown = known !== undefined && (windows.has(letter) || !known.place.closest("[hidden]"));
      link.spectrum(letter, isShown ? detail : "off");
    }
  }

  function openStationWindow(letter, place) {
    const open = windows.get(letter);
    if (open && !open.window.closed) {
      open.window.focus();
      return true;
    }
    const opened = browser.openWindow(letter, place);
    if (!opened) {
      ownStations.get(letter)?.ui.say("The browser refused the window. Allow pop-ups for the server and press Open its window.");
      return false;
    }
    const doc = opened.document;
    doc.title = windowTitle(window.location.origin, { label: `Station ${letter}` });
    const style = doc.createElement("link");
    style.rel = "stylesheet";
    style.href = new URL("/page.css", window.location.href).href;
    doc.head.append(style);
    doc.body.replaceChildren();
    doc.body.className = "detached";
    const back = button(doc, "Back to the tabs", "Shows this StationUI as a tab of the ShackUI again.", { "data-control": "back_to_tabs", "data-station": letter }, () => {
      tell(shackPlace, "window_back", { letter });
      closeStationWindow(letter, false);
    });
    const body = make(doc, "div", { class: "window-place", "data-station": letter });
    const condition = make(doc, "span", { class: "tx-condition", "data-value": "transmit_condition", role: "status" });
    doc.body.append(make(doc, "div", { class: "window-head row" }, back, condition), body);
    answerAll(doc.body);
    prepare(doc, opened, body);
    style.addEventListener("load", layouts.get(doc).fit);
    // The place a move or a resize ended at: the same at two readings in a row, and another than the
    // one the window has kept, which is its place at the opening until the first end.
    const placeNow = () => `left=${opened.screenX},top=${opened.screenY},width=${opened.innerWidth},height=${opened.innerHeight}`;
    let last = placeNow();
    let kept = last;
    const watch = window.setInterval(() => {
      if (opened.closed) {
        closeStationWindow(letter, true);
        return;
      }
      const now = placeNow();
      const isStill = now === last;
      last = now;
      if (!isStill || now === kept) return;
      tell(shackPlace, "window_moved", { letter, place: now });
      kept = now;
    }, WINDOW_STILL_MS);
    windows.set(letter, { window: opened, body, condition, watch });
    tell(shackPlace, "window", { letter, isOpen: true });
    placeStations();
    return true;
  }

  /** Closes the window of a StationUI; `isBack` where the operator closed it, which puts it back to
   * the tabs. */
  function closeStationWindow(letter, isBack) {
    const open = windows.get(letter);
    if (!open) return;
    windows.delete(letter);
    layouts.delete(open.window.document);
    window.clearInterval(open.watch);
    const known = ownStations.get(letter);
    if (known?.place === open.body) ownStations.delete(letter);
    if (!open.window.closed) open.window.close();
    tell(shackPlace, "window", { letter, isOpen: false });
    if (isBack && !isClosing) tell(shackPlace, "window_back", { letter });
    placeStations();
  }

  // --- A new build ('CL-051-02') ----------------------------------------------------------------
  function maybeReload() {
    if (otherBuild === null || !isConnected) return;
    const storage = window.sessionStorage;
    if (storage?.getItem(RELOADED_BUILD_KEY) === otherBuild) return;
    const isBusy = [...ownStations.keys()].some((letter) => {
      const values = link.shown(letter).values;
      // A QSO that waits for the OtherStation's period has no message ready, but his callsign.
      const isInQso = Boolean(values.get("message_to_send") || values.get("other_callsign"));
      return values.get("on_air") === true || values.get("tune_on") === true || isInQso;
    });
    // The question for new settings comes again after the load; a path typed in it does not
    // ('CL-010-40').
    const docs = documents();
    const isAsking = docs.some((doc) => doc.querySelector("[data-question]:not([data-overlay=settings_question])") !== null);
    if (isBusy || isAsking || orders.isWaiting() || docs.some(holdsLoad)) return;
    storage?.setItem(RELOADED_BUILD_KEY, otherBuild);
    browser.reload();
  }

  const onHide = () => {
    isClosing = true;
  };
  window.addEventListener("pagehide", onHide);
  takeAway.push(() => window.removeEventListener("pagehide", onHide));

  return {
    close() {
      isClosing = true;
      link.close();
      for (const letter of [...windows.keys()]) closeStationWindow(letter, false);
      for (const away of takeAway.splice(0)) away();
    },
  };
}
