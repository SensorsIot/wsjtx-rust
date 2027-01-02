// The elements the UIs are built of: a control with its help, a list of keyed rows, an overlay; and
// the messages between the modules of the page that their builders' arguments do not carry.
//
// A UI asks upwards (ask), and what holds it answers (answerTo):
//   say { text }            shows a text in the result line
//   reload                  loads the BrowserPage again
//   radio_list              gives a promise of the list of radios
//   settings_tab { section }   asks for the values of a tab of Settings; null closes it
//   drop_typed              drops what is typed or waits and is not given in every Settings of the page
//   has_typed               gives whether hasTyped is true of a document of the page, or a request
//                           waits in an order of the page
//   upload_log { file, progress }   uploads a log file; gives a promise of its answer
//   save_file { name, text }   gives a file to the browser as a download
//   play_sound { name }     plays an OperatorAlertSound
//   notify { title, body }  shows a notification of the browser
//   label { letter, text }  the label of a StationUI: its tab's, and its window's title
//   open_window { letter, place }   opens the window of a StationUI, or brings an open one to the
//                           front; gives whether it is open
//   tab_chosen              another tab is shown
//   after { call, ms }      calls call after ms on the timers of the page's window
//   hold_size { pointerId }   keeps the size of everything until this pointer is released
// What holds a UI tells it downwards (tell):
//   item { name, item }     an item of its OwnStation, as it came
//   updated { isUpdated }   the program is of another build than the page
//   status { version, build }   the program's version and build
//   window { letter, isOpen }   whether this page has the window of a StationUI open
//   window_back { letter }  the operator has put a StationUI back to the tabs
//   window_moved { letter, place }   a detached window has come to rest at another place
//   sized                   the size of everything has changed (sizeOf)

const eventOf = (element, name, bubbles, detail) => {
  const Event = element.ownerDocument.defaultView?.CustomEvent ?? CustomEvent;
  return new Event(`wsjt-rust-${name}`, { bubbles, detail });
};

/** Asks what holds the element.
 * @returns {unknown} its answer; undefined where nothing answers */
export function ask(element, name, detail = {}) {
  const asked = { ...detail, answer: undefined };
  element.dispatchEvent(eventOf(element, name, true, asked));
  return asked.answer;
}

/** Answers what an element inside this one asks. */
export function answerTo(element, name, give) {
  element.addEventListener(`wsjt-rust-${name}`, (event) => {
    event.stopPropagation();
    event.detail.answer = give(event.detail);
  });
}

/** Tells the UI built in this place. */
export function tell(place, name, detail) {
  place.dispatchEvent(eventOf(place, name, false, detail));
}

/** Hears what the UI in this place is told. */
export function hear(place, name, take) {
  place.addEventListener(`wsjt-rust-${name}`, (event) => {
    if (event.target === place) take(event.detail);
  });
}

/** The size everything in this document has, as a fraction of its full size. The
 * browser tells the place of a pointer and of an element (getBoundingClientRect) in pixels of the
 * window; a style and a clientWidth are in pixels at full size.
 * @returns {number} above 0, at most 1 */
export function sizeOf(document) {
  return document.wsjtRustSize ?? 1;
}

/** Builds an element.
 * @param {Document} document
 * @param {string} tag
 * @param {Record<string, string|boolean|undefined>} [attributes] `text` is its text; true stands for
 *   an attribute without a value, false and undefined for none
 * @param {...Node} children
 * @returns {HTMLElement} */
export function make(document, tag, attributes = {}, ...children) {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name === "text") element.textContent = value;
    else setMark(element, name, value);
  }
  element.append(...children);
  return element;
}

/** Sets an attribute, or takes it away at false, null or undefined. */
export function setMark(element, name, value) {
  if (value === false || value === null || value === undefined) element.removeAttribute(name);
  else if (element.getAttribute(name) !== String(value)) {
    element.setAttribute(name, value === true ? "" : String(value));
  }
}

/** Sets the text of an element, and leaves it alone where it is the same. */
export function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

// WSJT-X resolves foreground and background independently, so two rules can colour one row.
// Here one highlight identifies the reason and contrasting text keeps the callsign readable.
/** The text colour on a highlight: black or white, whichever has the higher contrast ratio of WCAG 2
 * to it, black where both are equal.
 * @param {string} background as "#rrggbb"
 * @returns {string} */
export function textOn(background) {
  const [red, green, blue] = [1, 3, 5].map((at) => {
    const part = Number.parseInt(background.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  const luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  const toBlack = (luminance + 0.05) / 0.05;
  const toWhite = 1.05 / (luminance + 0.05);
  return toBlack >= toWhite ? "#000000" : "#ffffff";
}

/** Puts an element on a highlight, or leaves it on the ground of the theme at null or undefined. The
 * page's policy refuses a style attribute, so the style is set by its properties. */
export function setHighlight(element, background) {
  setMark(element, "data-highlight", background);
  element.style.backgroundColor = background ?? "";
  element.style.color = background ? textOn(background) : "";
}

/** Gives a control its help, what it does and when; its title shows it on hover. */
export function setHelp(control, help) {
  control.wsjtRustHelp = help;
  if (!control.disabled) setMark(control, "title", help);
}

/** Disables a control with the reason as its help, or enables it at null; one that is held stays
 * disabled. */
export function setDisabled(control, reason) {
  control.wsjtRustReason = reason;
  showDisabled(control);
}

/** Holds a control disabled with the reason as its help, whatever setDisabled says meanwhile; at null
 * what setDisabled said last counts again. */
export function setHeld(control, reason) {
  control.wsjtRustHeld = reason;
  showDisabled(control);
}

function showDisabled(control) {
  const reason = control.wsjtRustHeld ?? control.wsjtRustReason ?? null;
  control.disabled = reason !== null;
  setMark(control, "title", reason ?? control.wsjtRustHelp);
}

/** Builds a button.
 * @param {Document} document
 * @param {string} label
 * @param {string} help
 * @param {Record<string, string>} attributes
 * @param {(event: MouseEvent) => void} press
 * @returns {HTMLButtonElement} */
export function button(document, label, help, attributes, press) {
  const control = make(document, "button", { type: "button", text: label, ...attributes });
  setHelp(control, help);
  control.addEventListener("click", press);
  return control;
}

/** Fills a select with its choices, and keeps them where they are the same.
 * @param {HTMLSelectElement} select
 * @param {{value: string, text: string, group?: string, off?: string, marks?: object}[]} choices
 *   `off` is why a choice cannot be taken */
export function setChoices(select, choices) {
  const signature = JSON.stringify(choices);
  if (select.wsjtRustChoices === signature) return;
  select.wsjtRustChoices = signature;
  const document = select.ownerDocument;
  const groups = new Map();
  select.replaceChildren();
  for (const choice of choices) {
    const option = make(document, "option", {
      value: choice.value,
      text: choice.text,
      disabled: choice.off !== undefined,
      title: choice.off || undefined,
      ...choice.marks,
    });
    if (choice.group === undefined) {
      select.append(option);
      continue;
    }
    if (!groups.has(choice.group)) {
      const group = make(document, "optgroup", { label: choice.group });
      groups.set(choice.group, group);
      select.append(group);
    }
    groups.get(choice.group).append(option);
  }
}

/** Shows a value in a select, first of its choices; a value not given yet shows as not known, an
 * absent one as `none`, and one that is no choice by its own name. */
export function showChoice(select, choices, value, none = "none") {
  const known = choices.some((choice) => choice.value === value);
  const first = [];
  if (value === undefined) first.push({ value: "", text: NOT_KNOWN, off: "" });
  else if (value === null) first.push({ value: "", text: none, off: "" });
  else if (!known) first.push({ value, text: value, off: "" });
  setChoices(select, known ? choices : [...first, ...choices]);
  const wanted = value ?? "";
  if (select.value !== wanted) select.value = wanted;
}

/** What stands in place of a value that is not given yet. */
export const NOT_KNOWN = "not known";

/** Puts keyed rows into a place in their order; a row that stays keeps its element, and with it the
 * focus.
 * @param {HTMLElement} place
 * @param {{key: string, content: unknown, build: () => HTMLElement}[]} rows a row is built again
 *   only when its content differs */
export function setRows(place, rows) {
  const known = (place.wsjtRustRows ??= new Map());
  const next = new Map();
  // The rows that go leave first: a row that stays is then not moved, and a field in it keeps the
  // focus.
  const keys = new Set(rows.map((row) => row.key));
  for (const [key, entry] of known) {
    if (!keys.has(key)) entry.element.remove();
  }
  let at = place.firstChild;
  for (const row of rows) {
    const signature = JSON.stringify(row.content);
    let entry = known.get(row.key);
    if (!entry || entry.signature !== signature) {
      const element = row.build();
      if (entry) {
        const hadFocus = entry.element.contains(place.ownerDocument.activeElement);
        if (at === entry.element) at = element;
        entry.element.replaceWith(element);
        // The operator may have scrolled on since: nothing scrolls back to the row ('CL-113-01').
        if (hadFocus) element.focus({ preventScroll: true });
      }
      entry = { signature, element };
    }
    next.set(row.key, entry);
    if (entry.element === at) at = at.nextSibling;
    else place.insertBefore(entry.element, at);
  }
  place.wsjtRustRows = next;
}

/** Puts the members of a list into a place as setRows, each row built once and shown anew with each
 * change, so that a text typed in it stays.
 * @template T
 * @param {HTMLElement} place
 * @param {T[]} members
 * @param {(member: T, at: number) => string} keyOf
 * @param {(key: string) => {element: HTMLElement, show(member: T, at: number): void}} build */
export function keepRows(place, members, keyOf, build) {
  const known = place.wsjtRustKept ?? new Map();
  const kept = new Map();
  members.forEach((member, at) => {
    const key = keyOf(member, at);
    kept.set(key, known.get(key) ?? build(key));
    kept.get(key).show(member, at);
  });
  place.wsjtRustKept = kept;
  setRows(place, [...kept].map(([key, row]) => ({ key, content: "", build: () => row.element })));
}

/** Keeps a field of text of a setting: it shows its owner's value, and gives a text typed once, with
 * Enter or, where Enter was not pressed on it, when the operator leaves it, as the browser's own
 * event change comes. On leaving it shows the owner's value again. In a field of several
 * lines Enter begins a new line, and only leaving it gives the text.
 * @param {HTMLInputElement|HTMLTextAreaElement} input `wsjtRustTyped` says whether a text typed in it is not given yet;
 *   `wsjtRustDrop` drops that text; `wsjtRustKeep` leaves the field and gives nothing: a text typed
 *   stays until the operator, in the field again, presses Enter or leaves it; `wsjtRustTakeBack` puts
 *   a text given back into it as one so kept, but where another has been typed since
 * @param {() => string} own the text of its owner's value
 * @param {(text: string, isStep: boolean) => boolean|void} give false where the field itself refuses
 *   the text, which is then not given; isStep says that the text came of a step of a number field
 * @param {boolean} [isAtOnce] the field shows the owner's value after Enter too, whether the text is
 *   given or refused; else a text given stays until the owner gives another value, and one refused
 *   until the field is left
 * @returns {() => void} shows the owner's value as it is now */
export function keepField(input, own, give, isAtOnce = false) {
  // Of a date the browser tells event change at every digit that makes one: Enter and the leaving are
  // seen here instead.
  const isDate = input.type === "date";
  const isEnterText = input.localName === "textarea";
  let last;
  let isKeeping = false;
  /** Whether the text typed was kept: the browser gives no event change for it. */
  let isKept = false;
  /** Whether Enter has given a text kept: what the browser tells of the same text comes after it. */
  let isFinished = false;
  let isStep = false;
  const show = () => {
    const text = own();
    // A text given with Enter stays until its owner gives another value or the field is left.
    const isGiven = input.ownerDocument.activeElement === input && input.value !== text && text === last;
    if (input.wsjtRustTyped || isGiven) return;
    if (input.value !== text) input.value = text;
    last = text;
  };
  const drop = () => {
    input.wsjtRustTyped = false;
    isKept = false;
    last = own();
    // Also where it seems the same: a number field whose text is no number has the value "".
    input.value = last;
  };
  const finish = () => {
    const text = input.value.trim();
    input.wsjtRustTyped = false;
    isKept = false;
    if (isAtOnce) drop();
    if (give(text, isStep) === false && !isAtOnce) input.wsjtRustTyped = true;
  };
  input.wsjtRustTyped = false;
  input.wsjtRustDrop = drop;
  input.wsjtRustKeep = () => {
    isKept = input.wsjtRustTyped;
    isKeeping = true;
    input.blur();
    isKeeping = false;
  };
  input.wsjtRustTakeBack = (text) => {
    if (input.wsjtRustTyped) return;
    input.value = text;
    input.wsjtRustTyped = true;
    isKept = true;
    isFinished = false;
  };
  input.addEventListener("input", (event) => {
    input.wsjtRustTyped = true;
    isFinished = false;
    isStep = isStepOf(event);
  });
  input.addEventListener("change", (event) => {
    if (isDate || isKeeping || (event.isTrusted && isFinished)) return;
    finish();
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.repeat || isEnterText) return;
    if (!isKept && !(isDate && input.wsjtRustTyped)) return;
    finish();
    isFinished = true;
  });
  input.addEventListener("blur", () => {
    // The window alone loses the focus where the field keeps it.
    const isWindowAlone = input.ownerDocument.activeElement === input;
    if (isKeeping || ((isKept || isDate) && isWindowAlone)) return;
    if (isKept || (isDate && input.wsjtRustTyped)) finish();
    drop();
  });
  show();
  return show;
}

/** Whether an event `input` of a number field came of a step, by its buttons or an arrow key: only for
 * a text typed does the browser name the kind of the input. */
export function isStepOf(event) {
  return event.target.type === "number" && !event.inputType;
}

/** The elements a text is typed in. */
const TEXT_FIELDS = "input, textarea";

/** Whether a text typed in a field inside this element has not been given yet, as its
 * `wsjtRustTyped` says. */
export function hasTypedText(element) {
  return [...element.querySelectorAll(TEXT_FIELDS)].some((field) => field.wsjtRustTyped === true);
}

const uisOf = (document) => [...document.querySelectorAll("[data-ui]")];
const overlaysOf = (document) => [...document.querySelectorAll("[data-overlay]")];

/** Whether a change has not been given yet: one of a UI that waits, as its `wsjtRustIsWaiting` says, or
 * one typed in an open overlay, a text in a field or an edit the overlay keeps, as its
 * `wsjtRustIsEdited` says. */
export function hasTyped(document) {
  return (
    uisOf(document).some((ui) => ui.wsjtRustIsWaiting?.()) ||
    overlaysOf(document).some((overlay) => overlay.wsjtRustIsEdited?.() || hasTypedText(overlay))
  );
}

/** Whether a UI or an open overlay holds the load of a new build ('CL-051-02'), as its
 * `wsjtRustHoldsLoad` says, or a change has not been given yet. */
export function holdsLoad(document) {
  return hasTyped(document) || [...uisOf(document), ...overlaysOf(document)].some((one) => one.wsjtRustHoldsLoad?.());
}

/** Drops the text of each field of keepField inside this element: its leaving then gives nothing. */
export function dropTypedText(element) {
  for (const field of element.querySelectorAll(TEXT_FIELDS)) field.wsjtRustDrop?.();
}

/** Drops what is typed in the open overlays and not given: the texts in their fields, and what a UI or
 * an overlay keeps beside them, by its `wsjtRustDrop`. */
export function dropTyped(document) {
  for (const ui of uisOf(document)) ui.wsjtRustDrop?.();
  for (const overlay of overlaysOf(document)) {
    overlay.wsjtRustDrop?.();
    dropTypedText(overlay);
  }
}

/** Counts the operator's presses, of the pointer and of a key: what follows from one press has its
 * number, such as the text a field gives when it is left and the click that left it.
 * @returns {() => number} */
export function countPresses(document) {
  if (document.wsjtRustPresses) return document.wsjtRustPresses;
  let count = 0;
  const next = () => {
    count += 1;
  };
  document.addEventListener("pointerdown", next, true);
  document.addEventListener("keydown", next, true);
  document.wsjtRustPresses = () => count;
  return document.wsjtRustPresses;
}

/** The layers that cover what is behind them and let it show through. */
const COVERS = ".overlay, .question-stack";

/** Gives a click on a cover to the Emergency halt that shows through it there ('CL-037-03'); one
 * behind a drawer or a question itself does not show, and one that is inert takes nothing.
 * @param {MouseEvent} event
 * @returns {boolean} whether one showed there */
export function pressHaltBehind(event) {
  const met = event.target.ownerDocument
    .elementsFromPoint(event.clientX, event.clientY)
    .find((element) => !element.matches(COVERS));
  const halt = met?.closest("[data-act=emergency_halt_request]");
  halt?.click();
  return Boolean(halt);
}

/** Opens an overlay over a UI and puts the focus into it. A click beside its content closes it, but
 * for one on an Emergency halt that shows through, which acts and leaves it open.
 * @param {HTMLElement} layer
 * @param {object} with_
 * @param {string} with_.name its data-overlay
 * @param {string} [with_.ownStation]
 * @param {string} [with_.title] the heading of one with a close control; none for a question
 * @param {boolean} [with_.question] it asks the operator something
 * @param {() => boolean} [with_.stays] whether it stays open for now, whatever asks it to close
 * @param {() => void} [with_.closing] called as it closes, once its field has been left; isOpen is
 *   false from the leaving on
 * @param {HTMLElement} [with_.halt] an Emergency halt of its own ('CL-037-03')
 * @param {boolean} [with_.keepsPage] the page stays where it is as it opens and closes; else the browser
 *   scrolls the page to what gets the focus, which on a phone brings the overlay into sight, and at its
 *   end the button that opened it
 * @param {Node[]} content
 * @returns {{element: HTMLElement, close(): void, isOpen(): boolean}} */
export function openOverlay(layer, with_, content) {
  const document = layer.ownerDocument;
  const before = document.activeElement;
  const focusing = { preventScroll: with_.keepsPage === true };
  const panel = make(document, "div", { class: with_.question ? "question" : "drawer" });
  const overlay = make(
    document,
    "div",
    {
      class: with_.question ? "overlay asks" : "overlay",
      role: "dialog",
      "aria-label": with_.title ?? with_.name.replaceAll("_", " "),
      "data-overlay": with_.name,
      "data-station": with_.ownStation,
      "data-question": with_.question,
    },
    panel,
  );
  let isClosing = false;
  const handle = {
    element: overlay,
    isOpen: () => overlay.isConnected && !isClosing,
    close() {
      if (!handle.isOpen() || with_.stays?.()) return;
      isClosing = true;
      // Closing leaves the field, which gives the text typed in it.
      if (overlay.contains(document.activeElement)) document.activeElement.blur();
      with_.closing?.();
      overlay.remove();
      if (before?.isConnected) before.focus(focusing);
    },
  };
  overlay.wsjtRustClose = handle.close;
  if (with_.title !== undefined) {
    const head = make(
      document,
      "div",
      { class: "drawer-head" },
      make(document, "h2", { text: with_.title }),
      button(document, "Close", "Closes this.", { "data-control": "close" }, handle.close),
    );
    if (with_.halt) head.lastChild.before(with_.halt);
    panel.append(head);
  }
  panel.append(...content);
  if (with_.question && with_.halt) panel.append(with_.halt);
  overlay.addEventListener("click", (event) => {
    if (event.target === overlay && !pressHaltBehind(event)) handle.close();
  });
  layer.append(overlay);
  const first = panel.querySelector(with_.question ? "button" : "[data-control=close]");
  first?.focus(focusing);
  return handle;
}

// WSJT-X binds shortcuts in its main window and Esc stops transmission and aborts the QSO.
// The page keeps browser keys for navigation so dismissing a question cannot halt a contact.
/** Esc closes the open question, else the open overlay, and does nothing else ('CL-010-08'); what is
 * inert behind a question stays.
 * @param {Document} document
 * @returns {() => void} takes the listener away */
export function closeByEscape(document) {
  const listener = (event) => {
    if (event.key !== "Escape") return;
    const open = [...document.querySelectorAll("[data-overlay]")].filter((overlay) => !overlay.closest("[inert]"));
    const last = open.filter((overlay) => overlay.matches("[data-question]")).pop() ?? open.pop();
    last?.wsjtRustClose?.();
  };
  document.addEventListener("keydown", listener);
  return () => document.removeEventListener("keydown", listener);
}

// The browser marks a clicked control too, once a further key is pressed or an overlay closed with Esc
// gives the focus back to it. There the mark reads as a sign that the control is on.
/** Keeps the mark of the focus to a control reached with the keyboard: from a press of the pointer to
 * the next Tab the root has data-pointer-last, by which the style sheet draws no mark.
 * @param {Document} document
 * @returns {() => void} takes the listeners away */
export function markKeyboardFocus(document) {
  const root = document.documentElement;
  const pointed = () => setMark(root, "data-pointer-last", true);
  const keyed = (event) => {
    // With these keys Tab changes the window or the browser's tab and reaches no control.
    if (event.key === "Tab" && !event.altKey && !event.ctrlKey && !event.metaKey) setMark(root, "data-pointer-last", false);
  };
  document.addEventListener("pointerdown", pointed, true);
  document.addEventListener("keydown", keyed, true);
  return () => {
    document.removeEventListener("pointerdown", pointed, true);
    document.removeEventListener("keydown", keyed, true);
  };
}

/** Shows the help of the control that has the keyboard's focus beside it, as hovering shows its
 * title.
 * @param {Document} document
 * @returns {() => void} takes it away */
export function helpOnFocus(document) {
  const tip = make(document, "div", { class: "focus-help", role: "tooltip", hidden: true });
  document.body.append(tip);
  const show = (event) => {
    const control = event.target;
    const help = control.title;
    if (!help || !control.matches?.(":focus-visible")) return;
    setText(tip, help);
    tip.hidden = false;
    const place = control.getBoundingClientRect();
    const view = document.defaultView;
    const size = sizeOf(document);
    const own = tip.getBoundingClientRect();
    const left = Math.min(place.left, view.innerWidth - own.width - 4);
    const below = place.bottom + 4;
    const isRoom = below + own.height < view.innerHeight;
    tip.style.left = `${Math.max(4, left) / size}px`;
    tip.style.top = `${(isRoom ? below : Math.max(4, place.top - own.height - 4)) / size}px`;
  };
  const hide = () => {
    tip.hidden = true;
  };
  document.addEventListener("focusin", show);
  document.addEventListener("focusout", hide);
  return () => {
    document.removeEventListener("focusin", show);
    document.removeEventListener("focusout", hide);
    tip.remove();
  };
}
