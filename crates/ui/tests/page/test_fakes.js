// The TestFakes of the page's tests, a layer above the UI and at the browser: the operator link's
// socket and requests, the browser's sounds, notifications, windows, reload and downloads, and a
// clock for the page's timers. Each records what the page gave it; the test reads the records and
// scripts the answers. No DOM of the page is touched here.
"use strict";
(function () {
  // The names the window and the document have before the fakes and any test.
  const namesOf = (object) => Object.getOwnPropertyNames(object);
  const windowNames = new Set(namesOf(window));
  const documentNames = new Set(namesOf(document));

  const records = {
    sockets: [],
    sent: [],
    posts: [],
    gets: [],
    sounds: [],
    notes: [],
    windows: [],
    reloads: 0,
    files: [],
  };

  // The page's timers, stepped by the test alone.
  const clock = {
    now: 0,
    next: 1,
    timers: new Map(),
    set(call, ms, every) {
      const id = clock.next++;
      clock.timers.set(id, { call, at: clock.now + Math.max(0, Number(ms) || 0), every });
      return id;
    },
    clear(id) {
      clock.timers.delete(id);
    },
    advance(ms) {
      const end = clock.now + ms;
      for (;;) {
        let due = null;
        for (const [id, timer] of clock.timers) {
          if (timer.at <= end && (due === null || timer.at < due[1].at)) due = [id, timer];
        }
        if (due === null) break;
        const [id, timer] = due;
        clock.now = Math.max(clock.now, timer.at);
        if (timer.every) timer.at += Math.max(1, Number(timer.every) || 1);
        else clock.timers.delete(id);
        timer.call();
      }
      clock.now = end;
    },
    // The browser held the timers back for this long: those due run only now, each late.
    late(ms) {
      clock.now += ms;
      clock.advance(0);
    },
  };

  // The socket: the test opens it, sends it messages and loses it.
  class FakeSocket extends EventTarget {
    constructor(url, protocols) {
      super();
      this.url = String(url);
      this.protocols = protocols;
      this.protocol = "";
      this.readyState = 0;
      this.binaryType = "blob";
      this.bufferedAmount = 0;
      this.onopen = null;
      this.onmessage = null;
      this.onclose = null;
      this.onerror = null;
      this.isWhole = false;
      this.tab = null;
      this.waiting = null;
      records.sockets.push(this);
    }
    fire(type, event) {
      const handler = this["on" + type];
      if (typeof handler === "function") handler.call(this, event);
      this.dispatchEvent(event);
    }
    send(text) {
      records.sent.push({ socket: records.sockets.indexOf(this), text: String(text) });
      const message = JSON.parse(text);
      if (!String(message.type).startsWith("settings.")) return;
      this.tab = null;
      this.waiting = { id: message.id, section: message.type.slice("settings.".length) };
      if (!fakes.holdTabs) queueMicrotask(() => this.answerTab());
    }
    // The answer to the last `settings.` message, once the opening is whole. From it on the changes
    // of that tab's values go to the page.
    answerTab() {
      if (this.waiting === null || !this.isWhole || this.readyState !== 1) return;
      const { id, section } = this.waiting;
      this.waiting = null;
      const answer = { v: 1, type: "settings.subscription", id, section };
      if (section !== "off") {
        answer.values = fakes.tabs[section];
        this.tab = section;
      }
      this.give(answer);
    }
    give(message) {
      this.fire("message", new MessageEvent("message", { data: JSON.stringify(message) }));
    }
    close() {
      if (this.readyState >= 2) return;
      this.readyState = 2;
      if (!fakes.closesLate) fakes.closed(records.sockets.indexOf(this));
    }
  }
  FakeSocket.CONNECTING = 0;
  FakeSocket.OPEN = 1;
  FakeSocket.CLOSING = 2;
  FakeSocket.CLOSED = 3;

  function socket() {
    const open = records.sockets.filter((s) => s.readyState < 2);
    if (open.length === 0) throw new Error("the page has no socket");
    return open[open.length - 1];
  }

  // The answers of the acts, by the act's name, in order; after them each is taken.
  const answers = new Map();
  const held = [];

  function answerOf(name) {
    const queue = answers.get(name);
    return queue && queue.length > 0 ? queue.shift() : { status: 200, body: { v: 1 } };
  }

  function response(answer) {
    return new Response(JSON.stringify(answer.body), {
      status: answer.status,
      headers: { "content-type": "application/json" },
    });
  }

  // The answer as scripted: at once, held until `release` or `failHeld`, or none.
  function give(answer) {
    if (answer.fail) throw new TypeError("Failed to fetch");
    if (answer.hold) {
      return new Promise((resolve, reject) => held.push({ resolve, reject, answer: answer.then }));
    }
    return response(answer);
  }

  async function fakeFetch(input, init) {
    const url = new URL(typeof input === "string" ? input : input.url, location.href);
    const method = ((init && init.method) || "GET").toUpperCase();
    if (method !== "POST") {
      records.gets.push(url.pathname);
      if (url.pathname === "/shack/radio_list") {
        return give((answers.get("radio_list") || []).shift() || { status: 200, body: fakes.radioList });
      }
      return response({ status: 404, body: { v: 1, code: "notFound", message: "not found" } });
    }
    const parts = url.pathname.split("/").filter((p) => p !== "");
    const station = parts[0] === "stations" ? parts[1] : null;
    const name = parts[parts.length - 1];
    const text = init && typeof init.body === "string" ? init.body : null;
    let body = null;
    try {
      body = JSON.parse(text);
    } catch (e) {
      body = text;
    }
    records.posts.push({ station, name, body, path: url.pathname });
    return give(answerOf(name));
  }

  // The window the page is given: the real one, with the socket, the requests, the timers and the
  // time that passes of the fakes.
  const own = {
    WebSocket: FakeSocket,
    fetch: fakeFetch,
    setTimeout: (call, ms) => clock.set(call, ms, null),
    clearTimeout: (id) => clock.clear(id),
    setInterval: (call, ms) => clock.set(call, ms, ms),
    clearInterval: (id) => clock.clear(id),
    performance: { now: () => clock.now },
  };
  const pageWindow = new Proxy(window, {
    get(target, name) {
      if (Object.prototype.hasOwnProperty.call(own, name)) return own[name];
      const value = Reflect.get(target, name);
      return typeof value === "function" && !/^[A-Z]/.test(String(name)) ? value.bind(target) : value;
    },
    set(target, name, value) {
      return Reflect.set(target, name, value);
    },
  });

  // The browser's own: each act recorded; a window is a frame of this origin.
  const browser = {
    playSound(name) {
      records.sounds.push(name);
    },
    notify(title, body) {
      records.notes.push({ title, body, hidden: document.visibilityState === "hidden" });
    },
    openWindow(letter, place) {
      if (fakes.refuseWindows) {
        records.windows.push({ letter, place, refused: true });
        return null;
      }
      const frame = document.createElement("iframe");
      frame.setAttribute("data-test-window", letter);
      frame.style.cssText = "position:fixed;right:0;bottom:0;width:800px;height:600px;border:0";
      document.documentElement.appendChild(frame);
      const opened = frame.contentWindow;
      const record = { letter, place, closed: false };
      records.windows.push(record);
      opened.close = () => {
        record.closed = true;
        frame.remove();
      };
      return opened;
    },
    reload() {
      records.reloads += 1;
    },
    saveFile(name, text) {
      records.files.push({ name, text: String(text) });
    },
  };

  const fakes = {
    records,
    clock,
    window: pageWindow,
    browser,
    radioList: { v: 1, radio_list: [] },
    // The values of each tab of Settings by its section, as the shack has them now, and whether the
    // answers to `settings.` messages wait for `answerTab`.
    tabs: {},
    holdTabs: false,
    refuseWindows: false,
    // The close event of a socket the page closes comes only when the test calls `closed`, as a
    // browser fires it later; else it comes at once.
    closesLate: false,
    page: null,

    // The page starts in this document with the fakes.
    async start() {
      const page = await import("/page.mjs");
      fakes.page = page.start(document, pageWindow, browser);
      return records.sockets.length;
    },

    // The link: the socket opens, and the shack sends a message.
    open() {
      const s = records.sockets[records.sockets.length - 1];
      if (!s || s.readyState !== 0) throw new Error("the page has begun no new socket");
      s.readyState = 1;
      s.protocol = "wsjt-rust.v1";
      s.fire("open", new Event("open"));
    },
    push(message) {
      fakes.pushTo(records.sockets.indexOf(socket()), message);
    },
    // A message that comes on the socket of this number, given up or not. The opening whole, an open
    // socket answers the tab asked for before.
    pushTo(n, message) {
      const s = records.sockets[n];
      s.give(message);
      if (message.type !== "values.whole") return;
      s.isWhole = true;
      if (!fakes.holdTabs) s.answerTab();
    },
    // The shack has new values of a tab: they go to the page while that tab is open.
    pushTab(section, values) {
      fakes.tabs[section] = { ...fakes.tabs[section], ...values };
      const open = records.sockets.find((s) => s.readyState === 1);
      if (open && open.tab === section) open.give({ v: 1, type: "values", values });
    },
    // The answer to the last `settings.` message comes now, where it was held.
    answerTab() {
      socket().answerTab();
    },
    // The end of the socket of this number that the page has closed, as the browser tells it.
    closed(n) {
      const s = records.sockets[n];
      if (s.readyState !== 2) throw new Error("the page has not closed socket " + n);
      s.readyState = 3;
      s.fire("close", new CloseEvent("close", { code: 1000, wasClean: true }));
    },
    // The timers run until the page begins a new socket, and stop at that moment.
    newSocket() {
      const before = records.sockets.length;
      const end = clock.now + 600000;
      while (records.sockets.length === before) {
        const next = Math.min(...Array.from(clock.timers.values(), (timer) => timer.at));
        if (!(next <= end)) throw new Error("the page begins no new socket");
        clock.advance(Math.max(0, next - clock.now));
      }
    },
    lose() {
      const s = socket();
      s.readyState = 3;
      s.fire("close", new CloseEvent("close", { code: 1006, wasClean: false }));
    },

    // The next answer of an act of this name.
    answer(name, answer) {
      if (!answers.has(name)) answers.set(name, []);
      answers.get(name).push(answer);
    },
    // The held answers come now, or the link fails before they come.
    release() {
      for (const h of held.splice(0)) h.resolve(response(h.answer || { status: 200, body: { v: 1 } }));
    },
    failHeld() {
      for (const h of held.splice(0)) h.reject(new TypeError("Failed to fetch"));
    },

    // What the page shows. A selector names one element; null where there is none.
    one(selector, inside) {
      const root = inside ? document.querySelector(inside) : document;
      return root ? root.querySelector(selector) : null;
    },
    all(selector) {
      return Array.from(document.querySelectorAll(selector));
    },
    text(selector) {
      const e = fakes.one(selector);
      return e ? (e.innerText !== undefined ? e.innerText : e.textContent).trim() : null;
    },
    texts(selector) {
      return fakes.all(selector).map((e) => (e.innerText || e.textContent).trim());
    },
    attr(selector, name) {
      const e = fakes.one(selector);
      return e ? e.getAttribute(name) : null;
    },
    shown(selector) {
      const e = fakes.one(selector);
      if (!e) return false;
      const box = e.getBoundingClientRect();
      const style = getComputedStyle(e);
      return box.width > 0 && box.height > 0 && style.visibility !== "hidden" && style.display !== "none";
    },
    // Where the pointer acts on an element: its middle, scrolled into view.
    centre(selector) {
      const e = fakes.one(selector);
      if (!e) throw new Error("no element " + selector);
      e.scrollIntoView({ block: "center", inline: "center" });
      const box = e.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    },
    // A disabled control, by the attribute or the ARIA mark.
    disabled(selector) {
      const e = fakes.one(selector);
      if (!e) return null;
      return e.disabled === true || e.getAttribute("aria-disabled") === "true";
    },
    // The share of its place a bar fills, 0 to 1: a progress or a meter by its value, else its
    // width in that of its parent.
    share(selector) {
      const e = fakes.one(selector);
      if (!e) return null;
      if (e instanceof HTMLProgressElement || e instanceof HTMLMeterElement) return e.value / e.max;
      const parent = e.parentElement.getBoundingClientRect().width;
      return parent > 0 ? e.getBoundingClientRect().width / parent : null;
    },
    // Whether the page or an element scrolls sideways or at all.
    scrollsSideways() {
      const e = document.scrollingElement;
      return e.scrollWidth > e.clientWidth;
    },
    scrollsDown() {
      const e = document.scrollingElement;
      return e.scrollHeight > e.clientHeight;
    },
    // All of this document and these fakes that a test can leave behind, by its name; but for
    // the listeners, which only the DevTools' command line tells.
    state() {
      const e = document.scrollingElement;
      return {
        address: location.href,
        history: history.length,
        window_name: window.name,
        document: document.documentElement.outerHTML,
        typed: fakes.all("input, select, textarea").map((field) => [field.value, field.checked === true]),
        focus: document.activeElement ? document.activeElement.tagName : null,
        frames: window.length,
        variables: [
          ...namesOf(window).filter((name) => !windowNames.has(name)),
          ...namesOf(document).filter((name) => !documentNames.has(name)),
        ],
        local_storage: Object.entries(localStorage),
        session_storage: Object.entries(sessionStorage),
        size: [innerWidth, innerHeight, devicePixelRatio],
        scroll: [scrollX, scrollY, e.scrollLeft, e.scrollTop],
        touch: [navigator.maxTouchPoints, "ontouchstart" in window],
        hovered: fakes.all(":hover").map((one) => one.tagName),
        records: Object.entries(records).map(([name, all]) => [name, all.length ?? all]),
        clock: [clock.now, clock.timers.size],
        answers: [...answers].filter(([, queue]) => queue.length > 0).map(([name]) => name),
        held_answers: held.length,
        tabs: [fakes.tabs, fakes.holdTabs],
        fakes: [fakes.radioList, fakes.refuseWindows, fakes.closesLate, fakes.page !== null],
      };
    },
    // Settles the page: its promises, and two frames of the browser.
    settle() {
      return new Promise((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => window.setTimeout(resolve, 30)))
      );
    },
  };
  window.__wsjtRust = fakes;
})();
