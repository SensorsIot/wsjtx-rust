// The elements the UIs are built of: a control with its help, a list of keyed rows, an overlay.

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

/** Gives a control its help, what it does and when; its title shows it on hover. */
export function setHelp(control, help) {
  control.wstxHelp = help;
  if (!control.disabled) setMark(control, "title", help);
}

/** Disables a control with the reason as its help, or enables it at null. */
export function setDisabled(control, reason) {
  control.disabled = reason !== null;
  setMark(control, "title", reason ?? control.wstxHelp);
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
  if (select.wstxChoices === signature) return;
  select.wstxChoices = signature;
  const document = select.ownerDocument;
  const groups = new Map();
  select.replaceChildren();
  for (const choice of choices) {
    const option = make(document, "option", {
      value: choice.value,
      text: choice.text,
      disabled: choice.off !== undefined,
      title: choice.off,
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

/** Shows a value in a select; one that is no choice shows as none chosen. */
export function setChosen(select, value) {
  if (value === null || value === undefined) select.selectedIndex = -1;
  else if (select.value !== value) select.value = value;
}

/** Puts keyed rows into a place in their order; a row that stays keeps its element, and with it the
 * focus.
 * @param {HTMLElement} place
 * @param {{key: string, content: unknown, build: () => HTMLElement}[]} rows a row is built again
 *   only when its content differs */
export function setRows(place, rows) {
  const known = (place.wstxRows ??= new Map());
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
  place.wstxRows = next;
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
  overlay.wstxClose = handle.close;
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

/** Esc closes the open question, else the open overlay, and does nothing else ('CL-010-08').
 * @param {Document} document
 * @returns {() => void} takes the listener away */
export function closeByEscape(document) {
  const listener = (event) => {
    if (event.key !== "Escape") return;
    const open = [...document.querySelectorAll("[data-overlay]")];
    const last = open.filter((overlay) => overlay.matches("[data-question]")).pop() ?? open.pop();
    last?.wstxClose?.();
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
