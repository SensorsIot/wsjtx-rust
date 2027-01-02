// WsjtRustUI::Waterfall on the page: the rows on a canvas, the free slots and the Rx and Tx strip.
//
// The canvas data-canvas="waterfall" fills its place: 0 Hz at its left edge, 3000 Hz at its right,
// the newest row at its top. Each level is drawn in colour(its index); a gap in GAP_COLOUR, a run of
// rows of a transmit period in TRANSMIT_COLOUR; what no row has reached yet in colour(0). The canvas
// data-canvas="spectrum_line" stands above it while the setting spectrum_line is on. The callsigns of
// the decoded signals stand over it as elements, those of a period together, so that a redraw moves
// them and builds none.
//
// The functions below the builder have no DOM, so that node runs them alone. A width and a height are
// in CSS pixels at full size (sizeOf), a colour is [red, green, blue], each 0 to 255.

import { ask, button, isStepOf, make, NOT_KNOWN, setDisabled, setHelp, setMark, setText, sizeOf } from "./dom.mjs";
import { periodsOf, senderOf } from "./lists.mjs";
import { DISPLAY_LEVELS, FREE_SLOT_MARKS, RX_TX_STRIP, words } from "./words.mjs";

/** The end of the frequency scale, in Hz. */
const SCALE_HZ = 3000;
/** The distance of the ruler's ticks with a number, in Hz. */
const TICK_HZ = 200;
/** The samples of the SliceAudio in a second (WsjtRustRadioController::CaptureStream::rateHz). */
const SAMPLES_PER_SECOND = 12000;
/** The SliceAudio of a detailed row and of a spectrum row, in ms (CL-006-02). */
const DETAILED_ROW_MS = 200;
const THIN_ROW_MS = 1000;
/** The operator link gives a spectrum row once in this time (SocketProtocol::thinRowMs), in ms: a
 * row stands until the next one, since what lies between was left out and is not missing. */
const THIN_PACE_MS = 2000;
/** The height of a received period at speed 1, in every OperatingMode: the default height shows two. */
const PERIOD_PX = 60;
const DEFAULT_HEIGHT_PX = 120;
/** The height of the band of a run of transmit rows. */
const TRANSMIT_BAND_PX = 6;
/** The SliceAudio a detailed row is formed from, in ms: so long after its first sample it comes. */
const DETAILED_AUDIO_MS = 341;
/** How far the time of a spectrum row by the rows before it may be from that by the clock, in ms. */
const THIN_CLOCK_MS = 500;
/** The height of the line of a callsign, that of .callsigns in page.css. */
const CALLSIGN_LINE_PX = 15;
/** The padding of a callsign at both its ends together, as in page.css. */
const CALLSIGN_EDGE_PX = 2;
/** How long the callsigns of a period without a row are kept, in ms: they can come before its rows. */
const CALLSIGNS_KEPT_MS = 60000;
const PERIOD_LINE_COLOUR = Object.freeze([150, 160, 175]);
/** The level at the top of a level's range (WsjtRustReceive, 120 dB above -120 dBFS). */
const LEVEL_MAX = 120;
/** The steps the operator can choose from (DisplaySettings' ranges). */
const ZERO_DB = Object.freeze({ min: -30, max: 30, step: 1 });
const GAIN_DB = Object.freeze({ min: 10, max: 80, step: 1 });
const SPEED = Object.freeze({ min: 0.5, max: 8, step: DISPLAY_LEVELS.SPEED_STEP });

/** Why a control that Auto holds is disabled ('CL-010-16'). */
export const AUTO_HOLDS = "Auto is on: switch Auto off first";

/** What the program says of each OperatingMode (OperatingModeProperties): { period_ms, bandwidth_hz }.
 * It stands in the BrowserPage alone: the document of a detached StationUI does not have it. */
const givenOperatingModes = () => JSON.parse(document.body.dataset.operatingModes);

/** Builds the waterfall.
 * @param {HTMLElement} place
 * @param {(key: string, isAtOnce: boolean, name: string, features: object) => void} change gives a
 *   request that sets the value of this key: at once, or once the changes of it before are answered
 *   ('CL-073-01')
 * @returns {{row(row: object): void, redraw(): void, show(shown: import("./link.mjs").Shown,
 *   shack: import("./link.mjs").Shown, names: string[]): void}} */
export function buildWaterfall(place, change) {
  const document = place.ownerDocument;
  const operatingModes = givenOperatingModes();
  /** The window the waterfall stands in now: a detached StationUI takes it along. */
  const here = () => place.ownerDocument.defaultView;
  const size = () => sizeOf(place.ownerDocument);
  /** The pixels of the screen for one at full size. */
  const pixelRatio = () => (here()?.devicePixelRatio || 1) * size();
  const say = (text) => ask(place, "say", { text });
  const el = (tag, attributes, ...children) => make(document, tag, attributes, ...children);

  const slots = el("div", { class: "slots" });
  const ticks = el("div", { class: "ticks" });
  for (let hz = 0; hz <= SCALE_HZ; hz += TICK_HZ) {
    const tick = el("span", { class: "tick", text: String(hz) });
    tick.style.left = `${hzToX(hz, 100)}%`;
    ticks.append(tick);
  }
  const lineCanvas = el("canvas", { class: "spectrum-line", "data-canvas": "spectrum_line" });
  const canvas = el("canvas", { class: "rows", "data-canvas": "waterfall" });
  const seconds = el("div", { class: "seconds", "aria-hidden": "true" });
  const rxLine = el("div", { class: "offset-line rx", "data-line": "rx", hidden: true });
  const txLine = el("div", { class: "offset-line tx", "data-line": "tx", hidden: true });
  const callsigns = el("div", { class: "callsigns", "aria-hidden": "true" });
  const pointer = el("div", { class: "pointer", "data-pointer": true, hidden: true });
  const notReady = el("div", { class: "not-ready", "data-text": "not_ready", "data-value": "receive_ready", hidden: true });
  const level = el("div", { class: "receive-level", "data-text": "receive_level" });

  const saveView = (name, isAtOnce, value) => {
    const path = `display_settings.${name}`;
    change(path, isAtOnce, "save_shack", { changes: [{ [path]: value }] });
  };
  /** Sets the offset "rx" or "tx". */
  const setOffset = (which, isAtOnce, frequency) => change(`${which}_offset`, isAtOnce, `set_${which}_offset`, { frequency });

  const view = (name, label, help, range, path) => {
    const input = el("input", { type: "number", "data-control": name, ...stringsOf(range) });
    input.setAttribute("aria-label", label);
    setHelp(input, help);
    let isStep = false;
    input.addEventListener("input", (event) => {
      isStep = isStepOf(event);
    });
    input.addEventListener("change", () => {
      const value = input.valueAsNumber;
      const isRight = value >= range.min && value <= range.max && value % range.step === 0;
      showView();
      if (!isRight) {
        say(`${label} is ${range.min} to ${range.max} in steps of ${range.step}`);
        return;
      }
      saveView(path, isStep, value);
    });
    return { input, path, label: el("label", { class: "view", text: `${label} ` }, input) };
  };
  const views = [
    view("zero", "Zero", "The black of the colours: higher brightens.", ZERO_DB, "zero_db"),
    view("gain", "Gain", "The span of the colours in dB: higher weakens them.", GAIN_DB, "gain_db"),
    view("speed", "Speed", "How fast the rows move down.", SPEED, "speed"),
  ];

  const callsignSwitch = el("input", { type: "checkbox", "data-control": "callsigns" });
  setHelp(callsignSwitch, "Shows the callsign of its sender on each decoded signal.");
  callsignSwitch.addEventListener("change", () => {
    const isOn = callsignSwitch.checked;
    showView();
    saveView("waterfall_callsigns", false, isOn);
  });
  const corner = el(
    "div",
    { class: "corner" },
    level,
    ...views.map((one) => one.label),
    el("label", { class: "view", text: "Callsigns " }, callsignSwitch),
  );

  const stage = el(
    "div",
    { class: "stage" },
    canvas,
    seconds,
    rxLine,
    txLine,
    callsigns,
    notReady,
    corner,
    pointer,
  );
  const divider = el("div", { class: "divider", "data-control": "divider" });
  setHelp(divider, "Drag to set the height of the waterfall.");
  const ruler = el("div", { class: "ruler" }, ticks, slots);
  const scale = el("div", { class: "scale" }, ruler);
  scale.append(lineCanvas, stage, divider);
  const strip = buildStrip();
  place.append(scale, strip.element);

  /** The rows, oldest first: each { levels, flattened, first, time, ms, transmit, startsPeriod } or a
   * gap { gap: true, time, ms }; time is the shack time of its beginning. */
  let rows = [];
  let settings = null;
  let auto = false;
  let band;
  let mode;
  /** The properties of the OwnStation's OperatingMode, those of FT8 until it is known. */
  const properties = () => operatingModes[mode] ?? operatingModes.ft8;
  let wasReady = true;
  let offsets = { rx: undefined, tx: undefined };
  let lastPeriod = null;
  let draggedHeight = null;
  /** The shack time at a moment of the browser's own clock, by which the start of a period is found
   * in spectrum rows, which do not name it. */
  let tick = null;
  let dirty = false;
  /** The shack time of the first sample of all, by which the rows get their times; null while it is
   * not known. `guessed` holds the rows whose times come from the clock of the page alone, until the
   * first row of a period tells it exactly; null from then on. */
  let zeroTime = null;
  /** The segments as last drawn, from the top down: each { top, px, time, ms }. */
  let drawn = [];
  /** What stands on the signals, by the start of their period: { signs, turn }, signs by the source and
   * the number of the message, turn another number after each change of them. It is kept as long as
   * the rows, which stay longer than the link keeps the messages. */
  const signals = new Map();
  let turns = 0;
  /** The messages of before the last change of the band or mode, with the start of their period:
   * ranking gives them again after it, and they are of no signal in the rows since. */
  const passed = new Map();
  /** The element of each period in sight, with what stands in it. */
  const layers = new Map();
  let shownBefore = null;

  const height = () =>
    draggedHeight ?? (settings?.signal_height_px > 0 ? settings.signal_height_px : DEFAULT_HEIGHT_PX);
  const speed = () => settings?.speed ?? 1;
  /** The height of so much received SliceAudio, in ms, at the present mode and Speed. */
  const heightOf = (ms) => rowHeight(ms, properties().period_ms, speed());
  const isOff = () => settings?.waterfall_rows === "off";

  function redraw() {
    if (dirty) return;
    dirty = true;
    const draw = () => {
      dirty = false;
      drawRows();
      drawLine();
    };
    // A hidden page gets no frame; it is drawn when it is shown again.
    const isShown = place.ownerDocument.visibilityState !== "hidden";
    if (isShown && here()?.requestAnimationFrame) here().requestAnimationFrame(draw);
    else draw();
  }

  /** The segments from the top down: rows, gaps and whole runs of transmit rows, each with its
   * height, until the canvas is full. */
  // WSJT-X suspends audio input while transmitting. Mark each transmit run here so its
  // absence of receive data cannot be mistaken for lost audio or a quiet band.
  function segments(full) {
    const found = [];
    let used = 0;
    for (let at = rows.length - 1; at >= 0 && used < full; at -= 1) {
      const row = rows[at];
      if (row.transmit) {
        const from = at;
        let ms = row.ms;
        while (at > 0 && (rows[at - 1].transmit || (rows[at - 1].gap && rows[at - 2]?.transmit))) {
          at -= 1;
          ms += rows[at].ms;
        }
        const { startsPeriod, time } = rows[at];
        found.push({ row: rows[from], px: TRANSMIT_BAND_PX, ms, startsPeriod, time });
        used += TRANSMIT_BAND_PX;
      } else {
        const px = heightOf(row.ms);
        found.push({ row, px, ms: row.ms, startsPeriod: row.startsPeriod, time: row.time });
        used += px;
      }
    }
    // What has left the canvas is gone, with a margin for a higher canvas or a slower speed.
    const most = Math.ceil(rowsIn(full) * 4);
    if (rows.length > most) rows = rows.slice(-most);
    return found;
  }

  const rowsIn = (full) => Math.max(600, full / rowHeight(DETAILED_ROW_MS, properties().period_ms, SPEED.min));

  function drawRows() {
    const full = height();
    stage.style.height = `${full}px`;
    const width = Math.round(stage.clientWidth);
    const context = canvas.getContext?.("2d");
    if (!context || width === 0) return;
    // Read before anything is written, so that the browser lays the page out once.
    const cornerBox = { left: corner.offsetLeft, bottom: corner.offsetTop + corner.offsetHeight };
    const ratio = pixelRatio();
    const wide = Math.round(width * ratio);
    const high = Math.round(full * ratio);
    if (canvas.width !== wide || canvas.height !== high) {
      canvas.width = wide;
      canvas.height = high;
    }
    const image = context.createImageData(wide, high);
    const pixels = new Uint32Array(image.data.buffer);
    pixels.fill(packed(colour(0)));
    const display = { zero_db: settings?.zero_db ?? 0, gain_db: settings?.gain_db ?? 50 };
    let top = 0;
    let msDown = 0;
    let nextMark = 0;
    let drawnTo = 0;
    const marks = [];
    drawn = [];
    for (const segment of isOff() ? [] : segments(full)) {
      // A row lower than a pixel may fall between two; a gap and the line of a period keep one.
      const from = Math.max(drawnTo, Math.round(top * ratio));
      const least = segment.row.gap || segment.startsPeriod ? from + 1 : from;
      const to = Math.min(high, Math.max(least, Math.round((top + segment.px) * ratio)));
      drawnTo = Math.max(drawnTo, to);
      // The ruler tells the age in seconds, whatever the height a band of a transmission has.
      while (nextMark <= msDown + segment.ms) {
        const share = segment.ms > 0 ? (nextMark - msDown) / segment.ms : 0;
        marks.push({ ms: nextMark, top: top + share * segment.px });
        nextMark += 5000;
      }
      drawn.push({ top, px: segment.px, time: segment.time, ms: segment.ms });
      top += segment.px;
      msDown += segment.ms;
      if (to <= from) continue;
      const line = lineOf(segment.row, wide, display);
      for (let y = from; y < to; y += 1) pixels.set(line, y * wide);
      if (segment.startsPeriod && to - 1 < high) {
        pixels.fill(packed(PERIOD_LINE_COLOUR), (to - 1) * wide, to * wide);
      }
    }
    context.putImageData(image, 0, 0);
    seconds.replaceChildren(
      ...marks
        .filter((mark) => mark.ms > 0 && mark.top < full - 8)
        .map((mark) => {
          const label = el("span", { text: `${mark.ms / 1000} s` });
          label.style.top = `${mark.top}px`;
          return label;
        }),
    );
    showCallsigns(context, width, full, cornerBox);
  }

  /** Where a shack time lies, from the top; above it for one after the newest row, Infinity for one
   * before the oldest drawn. */
  function timeToY(time) {
    const newest = drawn[0];
    if (newest && time > newest.time + newest.ms) return -heightOf(time - newest.time - newest.ms);
    const at = drawn.find((one) => time >= one.time);
    if (!at) return Infinity;
    // What lies between two rows that are apart lies at their edge.
    return at.top + at.px * (1 - Math.min(1, (time - at.time) / at.ms));
  }

  /** Puts the callsigns of each period in sight on their signals. One that is not whole on the rows, or
   * is under the corner, is left out. At a slow Speed a turned one is longer than its period is high:
   * it reaches over the ends, unless it would cover one of a newer period there. */
  function showCallsigns(context, width, full, cornerBox) {
    const isTurned = mode !== "ft4";
    const length = properties().period_ms;
    const bandwidth = properties().bandwidth_hz;
    const height = heightOf(length);
    const last = drawn.at(-1);
    // Whole pixels, as the middle of a period: the sum of the rows' heights is a trace off, which would
    // leave out a callsign that ends where they end.
    const lowest = last ? Math.min(full, Math.round(last.top + last.px)) : 0;
    const isOn = settings?.waterfall_callsigns === true;
    const inSight = new Map();
    for (const period of isOn ? signals.keys() : []) {
      const middle = Math.round(timeToY(period + length / 2));
      if (middle > 0 && middle < lowest) inSight.set(period, middle);
    }
    for (const [period, layer] of layers) {
      if (inSight.has(period)) continue;
      layer.element.remove();
      layers.delete(period);
    }
    callsigns.classList.toggle("turned", isTurned);
    const newestFirst = [...inSight].sort(([one], [other]) => other - one);
    const newer = [];
    for (const [period, middle] of newestFirst) {
      const { signs, turn } = signals.get(period);
      const signature = `${turn}/${width}/${height}/${isTurned}`;
      let layer = layers.get(period);
      if (layer?.signature !== signature) {
        layer ??= { element: el("div", {}) };
        context.font = here().getComputedStyle(callsigns).font;
        const measured = [...signs.values()].map((sign) => ({
          ...sign,
          x: hzToX(sign.hz + bandwidth / 2, width),
          length: Math.ceil(context.measureText(sign.callsign).width) + CALLSIGN_EDGE_PX,
        }));
        layer.signature = signature;
        layer.places = placesOf(measured, { width, height, isTurned }).map((place) => ({
          ...place,
          element: callsignOf(place),
        }));
        layer.element.replaceChildren(...layer.places.map((place) => place.element));
        layers.set(period, layer);
      }
      const seen = [];
      for (const { element, box } of layer.places) {
        const { left, right } = box;
        const own = { left, right, top: middle + box.top, bottom: middle + box.bottom };
        const isWhole = own.top >= 0 && own.bottom <= lowest;
        const isUnderCorner = right > cornerBox.left && own.top < cornerBox.bottom;
        const isLeftOut = !isWhole || isUnderCorner || newer.some((one) => covers(one, own));
        // Written only where it changes: the page looks at its layout after each change of the document.
        if (element.hidden !== isLeftOut) element.hidden = isLeftOut;
        if (!isLeftOut) seen.push(own);
      }
      newer.push(...seen);
      layer.element.style.transform = `translateY(${middle}px)`;
      if (!layer.element.isConnected) callsigns.append(layer.element);
    }
  }

  function callsignOf({ sign, box }) {
    const element = el("span", {
      "data-callsign": sign.callsign,
      "data-source": sign.source,
      "data-message": sign.number,
      "data-highlight": sign.highlight,
      "data-grey": sign.isGrey,
      text: sign.callsign,
    });
    element.style.left = `${(box.left + box.right) / 2}px`;
    element.style.top = `${(box.top + box.bottom) / 2}px`;
    element.style.color = sign.highlight ?? "";
    return element;
  }

  /** Takes the senders of the decoded messages, each with the colour of its row in Band Activity.
   * @returns {boolean} whether one is another than before */
  function takeSignals(shown) {
    const before = turns;
    // A row has what the RankedList says of its message, once that has come.
    const listed = new Map(periodsOf(shown, null).received?.messages.map((met) => [met.message, met.ranked]));
    for (const message of shown.messages.values()) {
      const ranked = listed.get(message) ?? message.ranked_messages[0];
      const callsign = senderOf(message);
      const { source, message_number: number, period_start_ms: period, frequency: hz, snr_db: snr } = message;
      const key = signalKey(message);
      if (!ranked || !callsign || hz < 0 || hz > SCALE_HZ || passed.has(key)) continue;
      const isGrey = ranked.grey === true;
      const highlight = ranked.highlight ?? undefined;
      const ofPeriod = signals.get(period) ?? { signs: new Map(), turn: 0 };
      const known = ofPeriod.signs.get(key);
      if (known && known.isGrey === isGrey && known.highlight === highlight) continue;
      ofPeriod.signs.set(key, { callsign, source, number, hz, snr, isGrey, highlight });
      turns += 1;
      ofPeriod.turn = turns;
      signals.set(period, ofPeriod);
    }
    if (turns !== before) forgetSignals();
    return turns !== before;
  }

  /** Drops the callsigns of each older period without a row. */
  function forgetSignals() {
    const oldest = Math.max(...signals.keys()) - CALLSIGNS_KEPT_MS;
    const length = properties().period_ms;
    const withRows = new Set(rows.map((row) => Math.floor(row.time / length) * length));
    for (const period of signals.keys()) if (period < oldest && !withRows.has(period)) signals.delete(period);
    for (const [key, period] of passed) if (period < oldest) passed.delete(key);
  }

  /** The pixels of a row, kept until the width, Zero or Gain changes. */
  function lineOf(row, wide, display) {
    const key = `${wide}/${display.zero_db}/${display.gain_db}`;
    if (row.line && row.lineKey === key) return row.line;
    const line = new Uint32Array(wide);
    if (row.gap) line.fill(packed(GAP_COLOUR));
    else if (row.transmit) line.fill(packed(TRANSMIT_COLOUR));
    else {
      const indexes = colourIndexes(row.levels, { ...display, flattened: row.flattened });
      for (let x = 0; x < wide; x += 1) {
        line[x] = PALETTE[indexes[Math.floor((x * indexes.length) / wide)]];
      }
    }
    row.line = line;
    row.lineKey = key;
    return line;
  }

  function drawLine() {
    const isOn = settings?.spectrum_line === true && !isOff();
    lineCanvas.hidden = !isOn;
    const context = isOn ? lineCanvas.getContext?.("2d") : null;
    const width = lineCanvas.clientWidth;
    const full = lineCanvas.clientHeight;
    if (!context || width === 0) return;
    const ratio = pixelRatio();
    lineCanvas.width = Math.round(width * ratio);
    lineCanvas.height = Math.round(full * ratio);
    const row = rows.findLast((one) => !one.gap && !one.transmit);
    if (!row) return;
    const display = { ...settings, flattened: row.flattened };
    context.scale(ratio, ratio);
    context.strokeStyle = "#7fd4ff";
    context.lineWidth = 1;
    context.beginPath();
    row.levels.forEach((one, at) => {
      const x = ((at + 0.5) / row.levels.length) * width;
      context.lineTo(x, spectrumLineY(one, display, full - 1) + 0.5);
    });
    context.stroke();
  }

  /** The row at a height of the canvas. */
  function rowAt(y) {
    let top = 0;
    for (const segment of segments(height())) {
      top += segment.px;
      if (y < top) return segment.row;
    }
    return null;
  }

  function take(given) {
    const levels = levelsOf(given.levels);
    if (!levels || isOff()) return;
    const isDetailed = levels.length > 128;
    if (isDetailed !== (settings?.waterfall_rows !== "thin")) return;
    const ms = isDetailed ? DETAILED_ROW_MS : THIN_ROW_MS;
    const period = periodOf(given);
    const row = {
      levels,
      first: given.first_sample,
      ms,
      transmit: given.transmit_period === true,
      flattened: settings?.flatten !== false,
      startsPeriod: lastPeriod !== null && period !== undefined && period !== lastPeriod,
    };
    if (period !== undefined) lastPeriod = period;
    const before = rows.at(-1);
    let isNext = false;
    if (before && !before.gap) {
      const apart = ((row.first - before.first) / SAMPLES_PER_SECOND) * 1000;
      // Rows come in the order of their samples; one that comes again or late is left out.
      if (apart <= 0) return;
      const pace = isDetailed ? DETAILED_ROW_MS : THIN_PACE_MS;
      isNext = apart <= pace;
      if (isNext) before.ms = Math.max(apart, before.ms);
      else addGap(Math.max(ms, apart - before.ms));
    }
    row.time = timeOf(row, period, isDetailed, isNext && row.startsPeriod);
    zeroTime?.guessed?.push(row);
    rows.push(row);
    redraw();
  }

  const shackNow = () => tick.shackMs + (performance.now() - tick.atMs);

  /** Adds a gap after the last row. */
  function addGap(ms) {
    const before = rows.at(-1);
    const gap = { gap: true, time: before.time + before.ms, ms };
    zeroTime?.guessed?.push(gap);
    rows.push(gap);
  }

  /** The start of the period a row is of; undefined while it is not known. */
  function periodOf(given) {
    if (given.period_start_ms !== undefined || !tick) return given.period_start_ms;
    const length = properties().period_ms;
    return Math.floor((shackNow() - THIN_ROW_MS) / length) * length;
  }

  /** The shack time of a row's beginning. A row does not tell it: the first detailed row of a period does,
   * by the period it names, and the others follow by their samples. Until one has come, and for
   * spectrum rows, it is found by the clock of the page.
   * @param {object} row
   * @param {number|undefined} period the start of its period
   * @param {boolean} isDetailed
   * @param {boolean} isFirst whether it is the first row of its period, right after one of the last */
  function timeOf(row, period, isDetailed, isFirst) {
    if (period === undefined) return NaN;
    const played = (row.first / SAMPLES_PER_SECOND) * 1000;
    if (isDetailed && isFirst) {
      const at = period - played;
      for (const one of zeroTime?.guessed ?? []) one.time += at - zeroTime.at;
      zeroTime = { at, guessed: null };
      return period;
    }
    const audioMs = isDetailed ? DETAILED_AUDIO_MS : THIN_ROW_MS;
    let at = tick ? shackNow() - audioMs - played : period - played;
    if (isDetailed) {
      // The middle of the row lies in its period.
      const earliest = period - played - row.ms / 2;
      const latest = earliest + properties().period_ms;
      if (zeroTime && zeroTime.at >= earliest - row.ms && zeroTime.at <= latest + row.ms) return zeroTime.at + played;
      at = Math.min(latest, Math.max(earliest, at));
    } else if (zeroTime && Math.abs(zeroTime.at - at) < THIN_CLOCK_MS) return zeroTime.at + played;
    zeroTime = { at, guessed: isDetailed ? [] : null };
    return at + played;
  }

  function showView() {
    for (const { input, path } of views) {
      const value = settings?.[path];
      if (place.ownerDocument.activeElement === input && input.value !== String(input.wsjtRustShown)) continue;
      input.wsjtRustShown = value ?? "";
      input.value = value ?? "";
    }
    callsignSwitch.checked = settings?.waterfall_callsigns === true;
  }

  function showLines() {
    // WSJT-X's bracket.
    const width = properties().bandwidth_hz;
    for (const [line, offset] of [
      [rxLine, offsets.rx],
      [txLine, offsets.tx],
    ]) {
      const isOn = Number.isFinite(offset) && offset >= 0 && offset <= SCALE_HZ;
      line.hidden = !isOn;
      if (!isOn) continue;
      line.style.left = `${hzToX(offset, 100)}%`;
      line.style.width = `${hzToX(width, 100)}%`;
    }
  }

  function showSlots(status) {
    const given = isOff() || !status ? [] : status.slots;
    const signature = JSON.stringify(given);
    if (slots.wsjtRustSlots === signature) return;
    slots.wsjtRustSlots = signature;
    slots.replaceChildren(
      ...given.map(({ lo_hz: lo, hi_hz: hi }) => {
        const bar = el("div", { class: "slot", "data-slot": `${lo}-${hi}` });
        // Half a line in on each side: touching bars stay apart and each spans its range.
        bar.style.left = `calc(${hzToX(lo, 100)}% + var(--hairline, 1px) / 2)`;
        bar.style.width = `calc(${hzToX(hi - lo, 100)}% - var(--hairline, 1px))`;
        bar.style.height = `${FREE_SLOT_MARKS.BAR_HEIGHT_PX}px`;
        bar.wsjtRustLoHz = lo;
        return bar;
      }),
    );
  }

  function showReceive(values) {
    const ready = values.get("receive_ready");
    notReady.hidden = ready === true;
    if (ready === undefined) setText(notReady, `Receive readiness ${NOT_KNOWN}`);
    else setText(notReady, ready ? "" : "Receive not ready · no slice audio");
    const db = values.get("receive_level_db");
    const mark = values.get("level_mark");
    const text = Number.isFinite(db) ? `${db} dB` : "— dB";
    setText(level, mark ? `${text} · ${words("level_mark", mark)}` : text);
    level.classList.toggle("marked", Boolean(mark));
    if (wasReady && ready === false && rows.length > 0 && !rows.at(-1).gap) {
      addGap(settings?.waterfall_rows === "thin" ? THIN_ROW_MS : DETAILED_ROW_MS);
      redraw();
    }
    wasReady = ready !== false;
  }

  /** The bar drawn at the pixel of a place of the window. The browser's own target is not it at an
   * edge between two pixels: a bar is drawn from the nearest whole pixel at full size, but hit
   * from the fraction. */
  function barAt({ clientX, clientY }) {
    const x = Math.floor(clientX) + 0.5;
    const y = Math.floor(clientY) + 0.5;
    const drawnAt = (edge) => Math.round(edge / size()) * size();
    return [...slots.children].find((bar) => {
      const box = bar.getBoundingClientRect();
      return x >= drawnAt(box.left) && x < drawnAt(box.right) && y >= drawnAt(box.top) && y < drawnAt(box.bottom);
    });
  }
  const isOnStage = ({ clientX, clientY }) => {
    const box = stage.getBoundingClientRect();
    return clientX >= box.left && clientX < box.right && clientY >= box.top && clientY < box.bottom;
  };
  const clickBar = (event, at) => {
    const bar = barAt(at);
    if (bar && !auto && isPlainPress(event)) setOffset("tx", true, bar.wsjtRustLoHz);
  };
  // WSJT-X also uses right-click for Tx and Ctrl-click or a right double-click for both.
  // Keep Rx and Tx gestures separate so moving one cannot retune the other. A free slot
  // offers its low edge directly, without asking the QSO to pick a different slot.
  const clickStage = (event, clientX) => {
    // With Auto on the operator still moves the Tx offset here ('CL-039-35').
    if ((auto && !event.shiftKey) || event.target.closest(".corner")) return;
    if (event.button !== 0 || event.ctrlKey || event.altKey || event.metaKey) return;
    const box = canvas.getBoundingClientRect();
    const hz = Math.round(xToHz(clientX - box.left, box.width));
    const frequency = Math.min(SCALE_HZ, Math.max(0, hz));
    setOffset(event.shiftKey ? "tx" : "rx", true, frequency);
  };

  // The browser moves the click of a tap, and the target of its press, to a near element that takes
  // a click: from the waterfall up to a bar, or from a bar down. So a tap goes by where the finger
  // was; its click only tells that it was a tap. That click comes also after a redraw of the bars.
  // Some browsers do not name the pointer at a click, so the press before it tells whether it is a
  // finger's.
  let finger = null;
  // The browser gives no click of the mouse when the pressed bar is redrawn before the release, so
  // the press and the release are taken themselves.
  let forgetPress = () => {};
  scale.addEventListener("pointerdown", (pressed) => {
    // The release of an earlier press may never have come.
    forgetPress();
    finger = null;
    const isOnBar = barAt(pressed) !== undefined;
    if (pressed.pointerType === "touch") {
      finger = { began: isOnBar ? "bar" : isOnStage(pressed) && "stage", at: pressed };
      return;
    }
    if (!isOnBar || !isPlainPress(pressed)) return;
    const view = here();
    const end = (ended) => {
      if (ended.pointerId !== pressed.pointerId) return;
      forgetPress();
      if (ended.type === "pointerup" && ruler.contains(ended.target)) clickBar(ended, ended);
    };
    forgetPress = () => {
      view.removeEventListener("pointerup", end);
      view.removeEventListener("pointercancel", end);
    };
    view.addEventListener("pointerup", end);
    view.addEventListener("pointercancel", end);
  });
  scale.addEventListener("pointerup", (event) => {
    if (finger?.at.pointerId === event.pointerId) finger.at = event;
  });
  scale.addEventListener("pointercancel", (event) => {
    if (finger?.at.pointerId === event.pointerId) finger = null;
  });

  // A click counts whole pixels; the press before it has the place of the pointer to the fraction.
  let pressedX = null;
  stage.addEventListener("pointerdown", (event) => {
    pressedX = event.clientX;
  });
  stage.addEventListener("click", (event) => {
    if (finger) return;
    const isSame = pressedX !== null && Math.abs(pressedX - event.clientX) < 1;
    clickStage(event, isSame ? pressedX : event.clientX);
  });
  scale.addEventListener("click", (event) => {
    if (!finger) return;
    const { began, at } = finger;
    finger = null;
    if (began === "bar") clickBar(event, at);
    else if (began === "stage" && isOnStage(at)) clickStage(event, at.clientX);
  });
  stage.addEventListener("contextmenu", (event) => event.preventDefault());
  stage.addEventListener("pointermove", (event) => {
    const box = canvas.getBoundingClientRect();
    const x = event.clientX - box.left;
    const hz = Math.round(xToHz(x, box.width));
    if (hz < 0 || hz > SCALE_HZ || event.target.closest(".corner")) {
      pointer.hidden = true;
      return;
    }
    const row = rowAt((event.clientY - box.top) / size());
    const cells = row?.levels;
    const at = cells ? Math.min(cells.length - 1, Math.floor((hz / SCALE_HZ) * cells.length)) : 0;
    const cell = cells && !row.transmit ? cells[at] : null;
    setMark(pointer, "data-hz", hz);
    setMark(pointer, "data-level", cell);
    setText(pointer, cell === null ? `${hz} Hz` : `${hz} Hz · level ${cell}`);
    pointer.hidden = false;
    pointer.style.left = `${Math.min(x / size() + 12, box.width / size() - 130)}px`;
    pointer.style.top = `${Math.max(0, (event.clientY - box.top) / size() - 18)}px`;
  });
  stage.addEventListener("pointerleave", () => {
    pointer.hidden = true;
  });

  divider.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const fromY = event.clientY;
    const fromHeight = height();
    ask(place, "hold_size", { pointerId: event.pointerId });
    divider.setPointerCapture?.(event.pointerId);
    const move = (moved) => {
      draggedHeight = Math.max(1, Math.round(fromHeight + (moved.clientY - fromY) / size()));
      redraw();
    };
    const end = (ended) => {
      divider.removeEventListener("pointermove", move);
      divider.removeEventListener("pointerup", end);
      divider.removeEventListener("pointercancel", end);
      const px = draggedHeight;
      draggedHeight = null;
      if (ended.type === "pointerup" && px !== null && px !== fromHeight) {
        saveView("signal_height_px", true, px);
      }
      redraw();
    };
    divider.addEventListener("pointermove", move);
    divider.addEventListener("pointerup", end);
    divider.addEventListener("pointercancel", end);
  });

  /** The offset controls. */
  function buildStrip() {
    const element = el("div", { class: "strip" });
    const controls = [];
    const add = (control) => {
      controls.push(control);
      element.append(control);
    };
    const fields = {};
    const step = (which, by) => {
      const offset = offsets[which];
      if (Number.isFinite(offset) && !auto) setOffset(which, true, Math.round(offset) + by);
    };
    const stepOf = (event) => (event.shiftKey ? RX_TX_STRIP.SHIFT_STEP_HZ : RX_TX_STRIP.STEP_HZ);
    for (const [which, label] of [
      ["rx", "Rx"],
      ["tx", "Tx"],
    ]) {
      const field = el("input", {
        type: "text",
        inputmode: "numeric",
        size: "6",
        "aria-label": `${label} offset in Hz`,
        "data-control": `${which}_offset`,
        "data-act": `set_${which}_offset`,
        "data-value": `${which}_offset`,
      });
      const steps = `${RX_TX_STRIP.STEP_HZ} Hz, with Shift by ${RX_TX_STRIP.SHIFT_STEP_HZ} Hz`;
      setHelp(field, `The ${label} offset in whole Hz: type it, or step it with the arrow keys or the wheel by ${steps}.`);
      field.addEventListener("change", () => {
        const text = field.value.trim();
        showField(which, true);
        if (!/^[+-]?\d{1,9}$/.test(text)) {
          say("Frequency must be a whole number of Hz");
          return;
        }
        if (!auto) setOffset(which, false, Number(text));
      });
      field.addEventListener("keydown", (event) => {
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
        event.preventDefault();
        step(which, event.key === "ArrowUp" ? stepOf(event) : -stepOf(event));
      });
      field.addEventListener(
        "wheel",
        (event) => {
          if (auto) return;
          event.preventDefault();
          // With Shift some browsers turn the wheel sideways.
          const turn = event.deltaY || event.deltaX;
          if (turn !== 0) step(which, turn < 0 ? stepOf(event) : -stepOf(event));
        },
        { passive: false },
      );
      fields[which] = field;
      element.append(el("span", { class: `strip-label ${which}`, text: label }));
      const press = (sign) => (event) => step(which, sign * stepOf(event));
      add(button(document, "−", `Lowers the ${label} offset by ${steps}.`, { "data-control": `${which}_minus` }, press(-1)));
      add(field);
      add(button(document, "+", `Raises the ${label} offset by ${steps}.`, { "data-control": `${which}_plus` }, press(1)));
    }
    // Not among the controls that Auto holds ('CL-039-35').
    element.append(
      button(
        document,
        "Free",
        "Moves the Tx offset to the quietest free slot, clear of the station in the QSO. A transmission on the air stays where it is.",
        { "data-act": "move_to_free_slot" },
        () => change("tx_offset", true, "move_to_free_slot", {}),
      ),
    );
    function showField(which, always) {
      const field = fields[which];
      const text = Number.isFinite(offsets[which]) ? String(Math.round(offsets[which])) : "";
      const isTyping = place.ownerDocument.activeElement === field && field.value !== field.wsjtRustShown;
      if (isTyping && !always) return;
      field.wsjtRustShown = text;
      if (field.value !== text) field.value = text;
    }
    return {
      element,
      show() {
        showField("rx", false);
        showField("tx", false);
        for (const control of controls) setDisabled(control, auto ? AUTO_HOLDS : null);
      },
    };
  }

  const Observer = document.defaultView?.ResizeObserver;
  if (Observer) new Observer(() => redraw()).observe(stage);

  return {
    row: take,
    redraw,
    show(shown, shack, names) {
      const values = shown.values;
      const time = shack.values.get("current_time_ms");
      if (Number.isFinite(time) && time !== tick?.shackMs) tick = { shackMs: time, atMs: performance.now() };
      const before = settings;
      settings = shack.values.get("display_settings") ?? null;
      const nextBand = values.get("band");
      const nextMode = values.get("operating_mode");
      const isOther = (last, next) => last !== undefined && next !== undefined && last !== next;
      // WSJT-X keeps the plot when setRxBand changes its label. Clear rows on a band or mode
      // change so old signals cannot be mistaken for activity on the new band or mode.
      const isEmptied = isOther(band, nextBand) || isOther(mode, nextMode);
      const otherRows = before && settings && before.waterfall_rows !== settings.waterfall_rows;
      if (isEmptied || otherRows) {
        rows = [];
        lastPeriod = null;
        zeroTime = null;
      }
      if (isEmptied) {
        for (const [period, { signs }] of signals) for (const key of signs.keys()) passed.set(key, period);
        signals.clear();
        for (const message of shown.messages.values()) passed.set(signalKey(message), message.period_start_ms);
      }
      band = nextBand ?? (nextBand === null ? null : band);
      mode = nextMode ?? mode;
      auto = values.get("auto_on") === true;
      offsets = { rx: values.get("rx_offset"), tx: values.get("tx_offset") };
      showView();
      showLines();
      showSlots(values.get("free_slot_status"));
      showReceive(values);
      strip.show();
      stage.classList.toggle("held", auto);
      slots.classList.toggle("held", auto);
      const isOfMessages = shown !== shownBefore || names.includes("ranked_message") || names.includes("ranked_list");
      shownBefore = shown;
      const areOthers = isOfMessages && takeSignals(shown);
      const isRedrawn = isEmptied || JSON.stringify(before) !== JSON.stringify(settings);
      // A hidden page draws at each call: the next row brings the callsigns there.
      const areSeen = areOthers && place.ownerDocument.visibilityState !== "hidden";
      if (isRedrawn || areSeen || names.includes("redraw")) redraw();
    },
  };
}

/** The key of a decoded message among the callsigns. The sources begin anew with a new start of the
 * program, while the rows stay, so its period belongs to it. */
const signalKey = (message) => `${message.period_start_ms}/${message.source}/${message.message_number}`;

/** A callsign to be placed: x is the middle of its signal, length that of its text.
 * @typedef {{callsign: string, hz: number, snr: number, x: number, length: number}} Sign */

const covers = (one, other) =>
  one.left < other.right && other.left < one.right && one.top < other.bottom && other.top < one.bottom;

/** Where the callsigns of one period stand. Each stands on the middle of its signal, moved only as far as
 * the edge of the waterfall asks. Of those that would cover each other the two strongest stand beside
 * each other where they are turned, else one above the other if the period is high enough; the others
 * are left out.
 * @param {Sign[]} signs
 * @param {{width: number, height: number, isTurned: boolean}} room the width of the waterfall and the
 *   height of the period
 * @returns {{sign: Sign, box: {left: number, right: number, top: number, bottom: number}}[]} a box is
 *   from the left edge and from the middle of the period */
export function placesOf(signs, { width, height, isTurned }) {
  const boxAt = (sign, x, y) => {
    const [across, down] = isTurned ? [CALLSIGN_LINE_PX, sign.length] : [sign.length, CALLSIGN_LINE_PX];
    const left = Math.max(0, Math.min(width - across, x - across / 2));
    return { left, right: left + across, top: y - down / 2, bottom: y + down / 2 };
  };
  const placed = [];
  const strongest = [...signs].sort((one, other) => other.snr - one.snr || one.hz - other.hz);
  for (const sign of strongest) {
    const box = boxAt(sign, sign.x, 0);
    const met = placed.filter((one) => covers(one.box, box));
    if (met.length === 0) {
      placed.push({ sign, box, isPaired: false });
      continue;
    }
    const [other] = met;
    // A Fox sends several messages at one place: one callsign names it.
    if (met.length > 1 || other.isPaired || other.sign.callsign === sign.callsign) continue;
    if (!isTurned && 2 * CALLSIGN_LINE_PX > height) continue;
    const pair = [sign, other.sign].sort((one, two) => one.hz - two.hz || two.snr - one.snr);
    const middle = Math.max(CALLSIGN_LINE_PX, Math.min(width - CALLSIGN_LINE_PX, (sign.x + other.sign.x) / 2));
    const boxes = pair.map((one, at) => {
      const aside = (at - 0.5) * CALLSIGN_LINE_PX;
      return isTurned ? boxAt(one, middle + aside, 0) : boxAt(one, one.x, aside);
    });
    const rest = placed.filter((one) => one !== other);
    if (rest.some((one) => boxes.some((own) => covers(one.box, own)))) continue;
    other.box = boxes[pair.indexOf(other.sign)];
    other.isPaired = true;
    placed.push({ sign, box: boxes[pair.indexOf(sign)], isPaired: true });
  }
  return placed.map(({ sign, box }) => ({ sign, box }));
}

/** Whether the first button acts with no key held. */
const isPlainPress = (event) =>
  event.button === 0 && !event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey;

const stringsOf = (range) =>
  Object.fromEntries(Object.entries(range).map(([name, value]) => [name, String(value)]));

/** The levels of a row: its list of numbers, or their bytes as base64 text. */
function levelsOf(given) {
  if (Array.isArray(given)) return Uint8Array.from(given);
  if (typeof given !== "string") return null;
  try {
    return Uint8Array.from(atob(given), (letter) => letter.charCodeAt(0));
  } catch {
    return null;
  }
}

/** The grey of a gap, in every theme. */
export const GAP_COLOUR = Object.freeze([96, 96, 96]);

/** The dark red of the band of a transmit run, in every theme. */
export const TRANSMIT_COLOUR = Object.freeze([96, 0, 0]);

/** The settings by which levels become colours.
 * @typedef {object} LevelDisplay
 * @property {number} zero_db
 * @property {number} gain_db
 * @property {boolean} flattened whether the setting flatten was on when the row came; a row keeps it */

/** The level that is black: the reference of a row that is not flattened stands in dB
 * above -120 dBFS, as every level does. */
const blackOf = (display) =>
  (display.flattened ? 0 : LEVEL_MAX + DISPLAY_LEVELS.REFERENCE_DBFS) - display.zero_db;

// WSJT-X multiplies levels by Gain to brighten the plot. Here Gain is a span in dB,
// so increasing it weakens colours and lets the operator compare a wider range of levels.
/** The colour index of each level of a row, 0 to 255: 0 at black and below it, 255 at
 * gain_db above black and higher, and between them the share of gain_db in 255ths, rounded to the
 * nearest whole number. Black is the level -zero_db for a flattened row, else 35 - zero_db.
 * @param {Uint8Array} levels
 * @param {LevelDisplay} display
 * @returns {Uint8Array} */
export function colourIndexes(levels, display) {
  const black = blackOf(display);
  return Uint8Array.from(levels, (level) => {
    const share = (level - black) / display.gain_db;
    return Math.round(255 * Math.min(1, Math.max(0, share)));
  });
}

/** The colours between which the others lie: dark blue, blue, cyan, yellow, orange, red. */
const STOPS = Object.freeze([
  [0, [2, 4, 24]],
  [75, [0, 50, 150]],
  [145, [0, 175, 190]],
  [203, [250, 215, 60]],
  [230, [255, 130, 0]],
  [255, [255, 30, 20]],
]);

/** The colour of a colour index: dark at 0, the strongest at 255, no two indexes alike and none
 * GAP_COLOUR or TRANSMIT_COLOUR.
 * @param {number} index
 * @returns {number[]} */
export function colour(index) {
  const at = Math.min(255, Math.max(0, Math.round(index)));
  const above = Math.max(
    1,
    STOPS.findIndex(([stop]) => stop >= at),
  );
  const [low, from] = STOPS[above - 1];
  const [high, to] = STOPS[above];
  const share = (at - low) / (high - low);
  return from.map((value, part) => Math.round(value + (to[part] - value) * share));
}

/** A colour as a pixel of a canvas, whose bytes are red, green, blue and opaque on every PC a browser
 * runs on. */
const packed = ([red, green, blue]) => ((255 << 24) | (blue << 16) | (green << 8) | red) >>> 0;

const PALETTE = Uint32Array.from({ length: 256 }, (_, index) => packed(colour(index)));

/** Where a frequency lies, from the left edge; outside 0 to width for one beyond the scale.
 * @param {number} hz
 * @param {number} width
 * @returns {number} */
export function hzToX(hz, width) {
  return (hz / SCALE_HZ) * width;
}

/** The frequency at a place, not rounded: the inverse of hzToX. An offset given by a click is it
 * rounded to the nearest whole Hz.
 * @param {number} x
 * @param {number} width
 * @returns {number} */
export function xToHz(x, width) {
  return (x / width) * SCALE_HZ;
}

/** The height on the canvas of the SliceAudio of `ms`: 1000 for a spectrum row, 200 for a detailed
 * one. A whole period is equally high in every OperatingMode ('CL-054-02').
 * @param {number} ms
 * @param {number} periodMs the length of a period of the OperatingMode
 * @param {number} speed the setting speed
 * @returns {number} */
export function rowHeight(ms, periodMs, speed) {
  return (ms / periodMs) * PERIOD_PX * speed;
}

/** Where the spectrum line lies at a level, from the top of its canvas: `height` at black and below
 * it, 0 at the level 120. Its black is that of colourIndexes.
 * @param {number} level
 * @param {LevelDisplay} display
 * @param {number} height
 * @returns {number} */
export function spectrumLineY(level, display, height) {
  const black = blackOf(display);
  const share = (level - black) / (LEVEL_MAX - black);
  return height * (1 - Math.min(1, Math.max(0, share)));
}
