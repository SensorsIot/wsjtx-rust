// What index.html loads: it starts the BrowserPage in its own document and does nothing else.

import { browserOf, start } from "./page.mjs";

start(document, window, browserOf(document, window));
