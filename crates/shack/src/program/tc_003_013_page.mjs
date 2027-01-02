// The page's end of the courses of TC-003-013: for each course the open page and one opened now, both of
// the page's own code, without a DOM. The test writes a batch of lines and then "."; the answer is a
// batch of the same form. "@<number>" names the course the lines behind it are of.
//
//   to here                                 from here
//   k<name> <section>  given with a tab     ><text>  the open page sends
//   ><text>  to the open page               <<text>  the page opened now sends
//   <<text>  to the page opened now         =        both show the same
//   o        the connection is lost         !<what>\t<where>\t<open page>\t<page opened now>
//   b        it is back
//   t<section>  a tab of Settings opens, or closes without a name
//   l<letter><0|1>  whether the operator has the StationUI in view
//   f<section>  a page is opened now, with that tab
//                                           +<UI> <name>  before "=": this value was another before the
//                                                    connection was lost, and nothing gave it since
//   ?        compare, where neither page has sent anything in this batch
//   x        the course is over

import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [directory, rowsAtOpening] = process.argv.slice(2);
const ofPage = (file) => import(pathToFileURL(join(directory, file)).href);
const { openLink } = await ofPage("link.mjs");
const { isLate, periodsOf, tallyOf } = await ofPage("lists.mjs");

const LETTERS = ["A", "B", "C", "D", "E", "F"];
/** As page.mjs has it. */
const DETAILS = { detailed: "detail", thin: "thin", off: "off" };

const sectionOf = new Map();
const courses = new Map();
let answer = [];
let hasSent = false;

/** What `give` gives for the ShackUI (null) and for each OwnStation. */
const ofEach = (give) => new Map([null, ...LETTERS].map((ownStation) => [ownStation, give(ownStation)]));

function openPage(mark) {
  // before: the values at the last loss of the connection, by OwnStation; turns: those of the
  // opening after it.
  const page = { socket: null, timer: null, tab: null, hidden: new Set(), link: null, before: null, turns: null };
  // What page.mjs does at each change of the ShackUI and at the end of an OwnStation
  // (placeStations).
  const askRows = () => {
    const values = page.link.shown(null).values;
    const active = values.get("attached_letters") ?? [];
    const detail = DETAILS[values.get("display_settings")?.waterfall_rows] ?? "off";
    for (const letter of LETTERS) {
      const isShown = active.includes(letter) && !page.hidden.has(letter);
      page.link.spectrum(letter, isShown ? detail : "off");
    }
  };
  page.askRows = askRows;
  page.link = openLink({
    openSocket() {
      const socket = {
        close() {},
        send(text) {
          hasSent = true;
          answer.push(mark + text);
        },
      };
      page.socket = socket;
      return socket;
    },
    after(call) {
      page.timer = call;
      return () => {
        if (page.timer === call) page.timer = null;
      };
    },
    now: () => 0,
    changed({ ownStation }) {
      if (ownStation === null) askRows();
    },
    ended: askRows,
    connected() {},
    opened() {
      if (page.before) page.turns = ofEach((ownStation) => new Map(page.link.shown(ownStation).turns));
    },
  });
  return page;
}

function chooseTab(page, section) {
  page.tab = section === "" ? null : section;
  page.link.settings(page.tab);
}

/** Whether two values of JSON are the same; the order of the members does not count. */
function same(one, other) {
  if (one === other) return true;
  if (one === null || other === null || typeof one !== "object" || typeof other !== "object") return false;
  if (Array.isArray(one) !== Array.isArray(other)) return false;
  const names = Object.keys(one);
  if (names.length !== Object.keys(other).length) return false;
  return names.every((name) => Object.hasOwn(other, name) && same(one[name], other[name]));
}

const messageOf = ({ ranked_messages, ...message }) => message;

/** A row of Rx Frequency with the facts the page takes for it. */
const rxRow = (row) =>
  row.ranked_messages ? { message: messageOf(row), ranked: row.ranked_messages[0] ?? null } : { message: row, ranked: null };

function periodShown(period) {
  if (!period) return null;
  const rows = period.messages.map(({ message, ranked }) => ({ message: messageOf(message), ranked }));
  return { start: period.start, source: period.source, rows };
}

/** What a page shows of the ShackUI (null) or of an OwnStation, by the name of each thing. */
function shownBy(page, ownStation, tab) {
  const shown = page.link.shown(ownStation);
  const all = new Map();
  for (const [name, value] of shown.values) {
    const section = ownStation === null ? sectionOf.get(name) : undefined;
    if (section === undefined || section === tab) all.set(`value ${name}`, value);
  }
  if (ownStation === null) {
    if (tab !== null) all.set("values of the tab still to be answered", [...shown.stale].sort());
    return all;
  }
  const { received, sent } = periodsOf(shown, null);
  all.set("Band Activity, the period received", periodShown(received));
  all.set("Band Activity, the period transmitted in since", periodShown(sent));
  all.set("Rx Frequency", shown.rx_frequency.slice(-rowsAtOpening).map(rxRow));
  all.set("tally", tallyOf(shown));
  all.set("Decoding fell behind", isLate(shown));
  return all;
}

const NOT_GIVEN = "not given yet";

function textOf(value) {
  if (value === undefined) return NOT_GIVEN;
  if (value === null) return "absent (null)";
  const rowText = ({ message, ranked }) => `${message.content} [${JSON.stringify({ source: message.source, ...ranked })}]`;
  const rowsText = (rows) => (rows.length === 0 ? "no row" : rows.map(rowText).join(" | "));
  if (Array.isArray(value?.rows)) return `period ${value.start}, source ${value.source}: ${rowsText(value.rows)}`;
  if (Array.isArray(value) && value[0]?.message) return rowsText(value);
  return JSON.stringify(value);
}

function compare({ open, now }) {
  const before = answer.length;
  for (const ownStation of [null, ...LETTERS]) {
    const one = shownBy(open, ownStation, now.tab);
    const other = shownBy(now, ownStation, now.tab);
    for (const name of new Set([...one.keys(), ...other.keys()])) {
      if (one.has(name) === other.has(name) && same(one.get(name), other.get(name))) continue;
      const what = name.startsWith("value ") ? "a value" : name;
      const where = `${ownStation === null ? "ShackUI" : `OwnStation ${ownStation}`}, ${name}`;
      answer.push(`!${what}\t${where}\t${textOf(one.get(name))}\t${textOf(other.get(name))}`);
    }
  }
  if (answer.length !== before) return;
  tellJudged(open);
  answer.push("=");
}

/** Tells each value that this comparison would have shown wrong, had the page kept it over the loss of
 * the connection. */
function tellJudged(page) {
  if (!page.turns) return;
  for (const [ownStation, values] of page.before) {
    const shown = page.link.shown(ownStation);
    for (const [name, value] of values) {
      const section = ownStation === null ? sectionOf.get(name) : undefined;
      // The values of a tab come after the opening, those of another tab are not compared.
      const isJudged =
        section === undefined ? shown.turns.get(name) === page.turns.get(ownStation).get(name) : section === page.tab;
      if (!isJudged || !shown.values.has(name) || same(value, shown.values.get(name))) continue;
      answer.push(`+${ownStation === null ? "ShackUI" : "StationUI"} ${name}`);
    }
  }
  page.before = null;
  page.turns = null;
}

function take(lines) {
  let course = null;
  let number = "";
  for (const line of lines) {
    const rest = line.slice(1);
    switch (line[0]) {
      case "k": {
        const [name, section] = rest.split(" ");
        sectionOf.set(name, section);
        break;
      }
      case "@":
        number = rest;
        answer.push(line);
        hasSent = false;
        course = courses.get(number);
        if (!course) {
          course = { open: openPage(">"), now: null };
          courses.set(number, course);
        }
        break;
      case ">":
        course.open.socket.onmessage({ data: rest });
        break;
      case "<":
        course.now.socket.onmessage({ data: rest });
        break;
      case "o":
        course.open.before = ofEach((ownStation) => new Map(course.open.link.shown(ownStation).values));
        course.open.turns = null;
        course.open.socket.onclose();
        break;
      case "b":
        course.open.timer();
        break;
      case "t":
        chooseTab(course.open, rest);
        break;
      case "l":
        if (rest[1] === "1") course.open.hidden.delete(rest[0]);
        else course.open.hidden.add(rest[0]);
        course.open.askRows();
        break;
      case "f":
        course.now = openPage("<");
        chooseTab(course.now, rest);
        break;
      case "?":
        if (!hasSent) compare(course);
        break;
      case "x":
        courses.delete(number);
        break;
      default:
        throw new Error(`no line of a course: ${line}`);
    }
  }
}

let given = "";
process.stdin.setEncoding("utf8");
for await (const chunk of process.stdin) {
  given += chunk;
  // The next batch comes only after the answer to this one.
  if (!given.endsWith("\n.\n")) continue;
  const lines = given.slice(0, -3).split("\n");
  given = "";
  answer = [];
  take(lines);
  answer.push(".", "");
  process.stdout.write(answer.join("\n"));
}
