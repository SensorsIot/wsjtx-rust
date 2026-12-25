// The elements the UIs are built of: a control with its help, a list of keyed rows, an overlay; and
// the messages between the modules of the page that their builders' arguments do not carry.
//
// A UI asks upwards (ask), and what holds it answers (answerTo):
//   say { text }            shows a text in the result line
//   reload                  loads the BrowserPage again
//   radio_list              gives a promise of the list of radios
//   upload_log { file, progress }   uploads a log file; gives a promise of its answer
//   save_file { name, text }   gives a file to the browser as a download
//   play_sound { name }     plays an OperatorAlertSound
//   notify { title, body }  shows a notification of the browser
//   label { letter, text }  the label of a StationUI: its tab's, and its window's title
//   open_window { letter, place }   opens the window of a StationUI, or brings an open one to the
//                           front; gives whether it is open
//   tab_chosen              another tab is shown
//   after { call, ms }      calls call after ms on the timers of the page's window
// What holds a UI tells it downwards (tell):
//   item { name, item }     an item of its station, as it came
//   updated { isUpdated }   the program is of another build than the page
//   status { version, build }   the program's version and build
//   window { letter, isOpen }   whether this page has the window of a StationUI open
//   window_back { letter }  the operator has put a StationUI back to the tabs
//   window_moved { letter, place }   a detached window has come to rest at another place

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

/** The text colour on a highlight: black or white, whichever has the higher contrast ratio of WCAG 2
 * to it, black where both are equal ('CL-010-16').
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

/** Disables a control with the reason as its help, or enables it at null. */
export function setDisabled(control, reason) {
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
        if (hadFocus) element.focus();
      }
      entry = { signature, element };
    }
    next.set(row.key, entry);
    if (entry.element === at) at = at.nextSibling;
    else place.insertBefore(entry.element, at);
  }
  for (const [key, entry] of known) {
    if (!next.has(key)) entry.element.remove();
  }
  place.wsjtRustRows = next;
}

/** Opens an overlay over a UI and puts the focus into it.
 * @param {HTMLElement} layer
 * @param {object} with_
 * @param {string} with_.name its data-overlay
 * @param {string} [with_.station]
 * @param {string} [with_.title] the heading of one with a close control; none for a question
 * @param {boolean} [with_.question] it asks the operator something
 * @param {() => boolean|void} [with_.closing] called before it closes; false keeps it open
 * @param {HTMLElement} [with_.halt] an Emergency halt of its own ('CL-037-03')
 * @param {Node[]} content
 * @returns {{element: HTMLElement, close(): void, isOpen(): boolean}} */
export function openOverlay(layer, with_, content) {
  const document = layer.ownerDocument;
  const before = document.activeElement;
  const panel = make(document, "div", { class: with_.question ? "question" : "drawer" });
  const overlay = make(
    document,
    "div",
    {
      class: with_.question ? "overlay asks" : "overlay",
      role: "dialog",
      "aria-label": with_.title ?? with_.name.replaceAll("_", " "),
      "data-overlay": with_.name,
      "data-station": with_.station,
      "data-question": with_.question,
    },
    panel,
  );
  const handle = {
    element: overlay,
    isOpen: () => overlay.isConnected,
    close() {
      if (!overlay.isConnected || with_.closing?.() === false) return;
      overlay.remove();
      if (before?.isConnected) before.focus();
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
    if (event.target === overlay) handle.close();
  });
  layer.append(overlay);
  const first = panel.querySelector(with_.question ? "button" : "[data-control=close]");
  first?.focus();
  return handle;
}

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

/** Shows the help of the control that has the keyboard's focus beside it, as hovering shows its
 * title ('CL-010-16').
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
    const left = Math.min(place.left, view.innerWidth - tip.offsetWidth - 4);
    const below = place.bottom + 4;
    const isRoom = below + tip.offsetHeight < view.innerHeight;
    tip.style.left = `${Math.max(4, left)}px`;
    tip.style.top = `${isRoom ? below : Math.max(4, place.top - tip.offsetHeight - 4)}px`;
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
