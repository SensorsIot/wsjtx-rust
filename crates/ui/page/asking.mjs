// What both UIs have alike: a request given once with its answer in words, the list of problems, the
// Emergency halt and a question.

import { ask, button, make, openOverlay, setMark, setRows, setText } from "./dom.mjs";
import { ERROR_ENTRIES, words } from "./words.mjs";

/** What shows where a refusal would, when the link fails before the answer comes ('CL-073-01'). */
export const NO_ANSWER = "No answer from the server";

/** Builds the result line and the way every request of a UI takes ('CL-010-16', 'CL-073-01').
 * @param {Document} document
 * @param {(name: string, features: object) => Promise<object>} act
 * @returns {{line: HTMLElement, say(text: string): void, follow(textNow: () => string): void,
 *   showFollowed(): void, endFollowed(): void,
 *   give(name: string, features: object, refused?: (text: string, answer: object) => void):
 *   Promise<object>}} give never rejects; `refused` shows a refusal elsewhere than in the line.
 *   After follow the line shows what textNow gives, anew at each showFollowed, until the next
 *   request or say; endFollowed empties it of that and leaves any other text */
export function buildAsking(document, act) {
  const line = make(document, "output", { class: "result", "data-text": "result" });
  /** Gives the text of a value the line follows; null while it follows none. */
  let followed = null;
  const say = (text) => {
    followed = null;
    setText(line, text);
  };
  const showFollowed = () => {
    if (followed) setText(line, followed());
  };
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
    async give(name, features, refused = say) {
      say("");
      let answer;
      try {
        answer = await act(name, features);
      } catch {
        answer = { taken: false, features: {}, code: "noAnswer", message: NO_ANSWER };
      }
      // A refusal while something uses the value says what runs ('CL-227-01', 'CL-097-12').
      const runs = answer.features?.what_runs;
      const text = runs && !answer.taken ? `${answer.message} · ${words("what_runs", runs)}` : answer.message;
      if (!answer.taken) refused(text, answer);
      return answer;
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
