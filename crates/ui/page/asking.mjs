// What both UIs have alike: a request given once with its answer in words, the list of problems, the
// Emergency halt and a question.

import { ask, button, make, openOverlay, setMark, setRows, setText } from "./dom.mjs";
import { ERROR_ENTRIES, words } from "./words.mjs";

/** What shows where a refusal would, when the link fails before the answer comes ('CL-073-01'). */
export const NO_ANSWER = "No answer from the server";

/** A text put into a place. isShown says whether it still stands there; clear takes it away, but no
 * text that has come in its place.
 * @typedef {{isShown(): boolean, clear(): void}} Said */

/** @returns {Said} */
function put(place, text) {
  const mine = {};
  place.wsjtRustSaid = mine;
  setText(place, text);
  const isThere = () => place.wsjtRustSaid === mine && place.textContent === text && text !== "";
  return {
    isShown: () => isThere() && place.isConnected,
    clear() {
      if (isThere()) setText(place, "");
    },
  };
}

/** Whether two values of the link are the same; an absent member is as one that is null. */
export function isSame(one, other) {
  const [first, second] = [one ?? null, other ?? null];
  if (first === second) return true;
  if (first === null || second === null || typeof first !== "object" || typeof second !== "object") return false;
  return Object.keys({ ...first, ...second }).every((name) => isSame(first[name], second[name]));
}

/** The values a UI makes its requests of: each as its owner gives it, but one the owner has taken a
 * change of and not given back yet as that change made it ('CL-073-01').
 * @param {() => import("./link.mjs").Shown|null} shownNow
 * @returns {{value(name: string): unknown, took(name: string, value: unknown): void}} */
export function buildKnown(shownNow) {
  const taken = new Map();
  return {
    value(name) {
      const own = shownNow()?.values.get(name);
      const change = taken.get(name);
      if (change === undefined) return own;
      if (shownNow().turns.get(name) === change.turn && !isSame(own, change.value)) return change.value;
      taken.delete(name);
      return own;
    },
    took(name, value) {
      taken.set(name, { value, turn: shownNow()?.turns.get(name) });
    },
  };
}

/** A change of a value, for `change` of buildAsking.
 * @typedef {object} Change
 * @property {(changes: Change[], request: (name: string, features: object) => Promise<object>) =>
 *   Promise<object>|null} give gives its request, called when it is given; `changes` are all those of
 *   the value it is given with, the oldest first. null where nothing is left to change
 * @property {string} [field] the field it changes, where the value has several; else the value itself
 * @property {boolean} [isAtOnce] it waits for nothing, and the changes of the value that wait are
 *   dropped
 * @property {boolean} [isTypedWith] the question for new settings drops it while it waits
 * @property {() => void} [clear] takes the refusals away that end with the next request; not called
 *   where the change has waited
 * @property {(text: string, answer: object) => Said} [refused] shows its refusal, else the line does
 * @property {() => boolean} [takeBack] puts its text back into its field as typed and not given, where
 *   the shack closes; false where it cannot */

/** Builds the result line and the way every request of a UI takes ('CL-010-16', 'CL-073-01').
 * @param {Document} document
 * @param {(name: string, features: object) => Promise<object>} act
 * @param {() => string|null} [closingNow] why no change is given after it has waited, else null
 * @returns {{line: HTMLElement, say(text: string): Said, follow(textNow: () => string): void,
 *   showFollowed(): void, endFollowed(): void,
 *   give(name: string, features: object, refused?: (text: string, answer: object) => void,
 *   isLater?: boolean): Promise<object>, change(key: string, change: Change): Promise<object>,
 *   isWaiting(): boolean, drop(): void, close(): void}} give and change never reject. give gives a
 *   request at once; `refused` shows a refusal elsewhere than in the line, and a request given later
 *   than the operator made it leaves the line as it is. change gives a change of the value of this key
 *   once those before it are answered; isHidden of its answer says that it was dropped, or that a
 *   refusal does not show since a further change of its field has come. isWaiting says whether a change
 *   waits; drop drops those of isTypedWith that wait, and close all, as the shack closes.
 *   After follow the line shows what textNow gives, anew at each showFollowed, until the next
 *   request or say; endFollowed empties it of that and leaves any other text */
export function buildAsking(document, act, closingNow = () => null) {
  const line = make(document, "output", { class: "result", "data-text": "result" });
  /** Gives the text of a value the line follows; null while it follows none. */
  let followed = null;
  const say = (text) => {
    followed = null;
    return put(line, text);
  };
  const showFollowed = () => {
    if (followed) setText(line, followed());
  };

  const request = async (name, features) => {
    try {
      return await act(name, features);
    } catch {
      return { taken: false, features: {}, code: "noAnswer", message: NO_ANSWER };
    }
  };
  /** A refusal while something uses the value says what runs ('CL-227-01', 'CL-097-12'). */
  const textOf = (answer) => {
    const runs = answer.features?.what_runs;
    return runs ? `${answer.message} · ${words("what_runs", runs)}` : answer.message;
  };

  /** The changes of each value by its key: `given` those whose answer is awaited, `waiting` those not
   * given yet, `last` the change of each field that counts, `said` its refusal shown. */
  const courses = new Map();
  const courseOf = (key) => {
    if (!courses.has(key)) courses.set(key, { given: [], waiting: [], last: new Map(), said: new Map() });
    return courses.get(key);
  };
  const refuse = (course, change, text, answer) => {
    course.said.set(change.field, (change.refused ?? say)(text, answer));
  };
  /** Ends a change that waited as if it had not been made: the one before it counts again. */
  const forget = (course, change, isHidden) => {
    course.last.set(change.field, course.given.findLast((one) => one.field === change.field));
    change.end({ taken: false, isHidden });
  };
  const endByClosing = (course, change) => {
    if (change.takeBack?.()) {
      forget(course, change, false);
      return;
    }
    refuse(course, change, closingNow(), {});
    change.end({ taken: false, isHidden: false });
  };

  async function run(course, changes, hasWaited) {
    if (!hasWaited) {
      say("");
      for (const change of changes) change.clear?.();
    }
    course.given.push(...changes);
    const answer = (await changes.at(-1).give(changes, request)) ?? { taken: true, features: {} };
    course.given = course.given.filter((one) => !changes.includes(one));
    for (const change of changes) {
      const isHidden = course.last.get(change.field) !== change;
      if (!answer.taken && !isHidden) refuse(course, change, textOf(answer), answer);
      change.end({ ...answer, isHidden });
    }
    if (course.given.length === 0 && course.waiting.length > 0) run(course, course.waiting.splice(0), true);
  }

  return {
    line,
    say,
    follow(textNow) {
      followed = textNow;
      showFollowed();
    },
    showFollowed,
    endFollowed() {
      if (followed) say("");
    },
    async give(name, features, refused = say, isLater = false) {
      if (!isLater) say("");
      const answer = await request(name, features);
      if (!answer.taken) refused(textOf(answer), answer);
      return answer;
    },
    change(key, given) {
      const course = courseOf(key);
      return new Promise((end) => {
        const change = { ...given, field: given.field ?? key, end };
        const isReplaced = (one) => change.isAtOnce || one.field === change.field;
        const replaced = course.waiting.filter(isReplaced);
        course.waiting = course.waiting.filter((one) => !isReplaced(one));
        for (const one of replaced) one.end({ taken: false, isHidden: true });
        course.said.get(change.field)?.clear();
        course.last.set(change.field, change);
        if (change.isAtOnce || course.given.length === 0) run(course, [change], false);
        else if (closingNow() !== null) endByClosing(course, change);
        else course.waiting.push(change);
      });
    },
    isWaiting: () => [...courses.values()].some((course) => course.waiting.length > 0),
    drop() {
      for (const course of courses.values()) {
        const dropped = course.waiting.filter((one) => one.isTypedWith);
        course.waiting = course.waiting.filter((one) => !one.isTypedWith);
        for (const change of dropped) forget(course, change, true);
      }
    },
    close() {
      for (const course of courses.values()) for (const change of course.waiting.splice(0)) endByClosing(course, change);
    },
  };
}

/** Shows the refusals of one place, a tab of Settings or another overlay, at the fields and lists of
 * it marked data-refusal, while it is open; every other, and one of the very press that closes it,
 * in the result line ('CL-010-16').
 * @param {(text: string) => Said} say
 * @param {() => number} presses of countPresses
 * @param {HTMLElement} element
 * @param {() => boolean} isOpen */
export function buildRefusals(say, presses, element, isOpen) {
  let last = null;
  const placeOf = (path) => {
    const wanted = path.replace(/["\\]/g, "\\$&");
    return element.querySelector(`[data-refusal="${wanted}"]`);
  };
  return {
    /** Another request is given there, or it closes. */
    clear() {
      last = null;
      for (const at of element.querySelectorAll("[data-refusal]")) setText(at, "");
    },
    /** Shows a refusal at the first of these paths that has a place.
     * @param {string} text
     * @param {number|null} press that of the request; null where the operator gave none
     * @param {...(string|undefined)} paths
     * @returns {Said} */
    refuse(text, press, ...paths) {
      last = { text, press };
      const at = isOpen() ? paths.filter(Boolean).map(placeOf).find(Boolean) : undefined;
      return at ? put(at, text) : say(text);
    },
    /** Whether the last refusal came of the operator's last press. */
    isOfPress: () => last !== null && last.press === presses(),
    /** It closes: what the closing press itself brought is said elsewhere. */
    leave() {
      if (last !== null && last.press === presses()) say(last.text);
    },
  };
}

/** Builds an Emergency halt ('CL-037-03'); a UI can have several. */
export function haltButton(document, give) {
  return button(
    document,
    "Emergency halt",
    "Stops every transmission of every station at once. It asks nothing.",
    { class: "halt", "data-act": "emergency_halt_request" },
    () => give("emergency_halt_request", {}),
  );
}

/** Builds the list of problems of a UI ('CL-037-02').
 * @param {Document} document
 * @returns {{element: HTMLElement, show(entries: {name: string, text: string,
 *   press?: () => void}[]): void}} show takes them in the order of ERROR_ENTRIES */
export function buildProblems(document) {
  const list = make(document, "div", { class: "problems", role: "status" });
  const build = ({ name, text, press }) => {
    const marks = { "data-entry": name, "data-severity": ERROR_ENTRIES[name].severity };
    if (!press) return make(document, "div", { class: "entry", text, ...marks });
    const help = name === "shack_updated" ? "Loads the page again." : "Opens the settings it is about.";
    return button(document, text, help, { class: "entry", ...marks }, press);
  };
  return {
    element: list,
    show(entries) {
      const rows = entries.map((entry, at) => ({
        key: `${entry.name}/${at}`,
        content: [entry.name, entry.text],
        build: () => build(entry),
      }));
      const none = { key: "none", content: "", build: () => make(document, "div", { text: "No problems" }) };
      setRows(list, rows.length > 0 ? rows : [none]);
      setMark(list, "data-none", rows.length === 0);
    },
  };
}

/** The entries of a UI with those of the link: link_lost stands alone.
 * @param {HTMLElement} element of the UI
 * @param {{isStale: boolean, isUpdated: boolean}} link
 * @param {object[]} entries */
export function withLinkEntries(element, link, entries) {
  if (link.isStale) return [{ name: "link_lost", text: ERROR_ENTRIES.link_lost.text }];
  if (!link.isUpdated) return entries;
  const press = () => ask(element, "reload");
  return [{ name: "shack_updated", text: ERROR_ENTRIES.shack_updated.text, press }, ...entries];
}

/** Asks the operator something in one line.
 * @param {HTMLElement} layer
 * @param {object} with_
 * @param {string} with_.name its data-overlay
 * @param {string} with_.text
 * @param {HTMLElement} with_.halt
 * @param {{control: string, label: string, help: string, press?: () => void}[]} with_.answers each
 *   closes the question
 * @returns {{element: HTMLElement, close(): void, isOpen(): boolean}} */
export function openQuestion(layer, { name, text, halt, answers }) {
  const document = layer.ownerDocument;
  const buttons = answers.map(({ control, label, help, press }) =>
    button(document, label, help, { "data-control": control }, () => {
      question.close();
      press?.();
    }),
  );
  const line = make(document, "p", { text });
  const question = openOverlay(layer, { name, question: true, halt }, [line, ...buttons]);
  return question;
}
