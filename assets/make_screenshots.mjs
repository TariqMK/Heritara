// Takes Heritara's README screenshots from the real interface, in light and dark.
// Writes assets/screenshots/<view>-light.png and <view>-dark.png (1280 x 800 px, saved at 2x).
// Run from the repo root: npm run screenshots
// Needs Playwright's Chromium once: npx playwright install chromium
//
// How it works: Vite serves the real SvelteKit window. A stand-in for Tauri's IPC answers the
// window's calls with a made-up family (below), so nothing reads your real files, settings or
// log, and nothing goes online. Only the window's content is captured, with no system title bar.
// Works on Windows, macOS and Linux. Text uses each system's UI font, as the app does.

import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { chromium } from "playwright";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const outDir = join(root, "assets", "screenshots");

// Shown in the version label: the newest release, not the development version.
const VERSION = "1.0.0";
const SIZE = { width: 1280, height: 800 };

// ---------- Made-up sample family (no real people) ----------
// [id, given, surname, sex, birth date, birth place, death date, death place]
const PEOPLE = [
  ["I1", "Eleanor", "Ashworth", "F", "14 MAR 1952", "Harrogate, Yorkshire, England", "", ""],
  ["I2", "David", "Lowe", "M", "2 SEP 1949", "Leeds, Yorkshire, England", "", ""],
  ["I3", "Thomas", "Lowe", "M", "21 JUN 1978", "Harrogate, Yorkshire, England", "", ""],
  ["I4", "Clara", "Lowe", "F", "8 JAN 1981", "Harrogate, Yorkshire, England", "", ""],
  [
    "I5",
    "Walter",
    "Ashworth",
    "M",
    "3 FEB 1921",
    "Ripon, Yorkshire, England",
    "17 OCT 1994",
    "Harrogate, Yorkshire, England",
  ],
  [
    "I6",
    "Margaret",
    "Hale",
    "F",
    "30 MAY 1924",
    "York, England",
    "5 DEC 2011",
    "Harrogate, Yorkshire, England",
  ],
  [
    "I7",
    "Henry",
    "Ashworth",
    "M",
    "12 MAR 1890",
    "Ripon, Yorkshire, England",
    "1962",
    "Ripon, Yorkshire, England",
  ],
  [
    "I8",
    "Edith",
    "Clarke",
    "F",
    "ABT 1893",
    "Ripon, Yorkshire, England",
    "1971",
    "Ripon, Yorkshire, England",
  ],
  ["I9", "Arthur", "Hale", "M", "1897", "York, England", "1958", "York, England"],
  ["I10", "Ada", "Pickering", "F", "1899", "Malton, Yorkshire, England", "1980", "York, England"],
  [
    "I11",
    "James",
    "Ashworth",
    "M",
    "1858",
    "Thirsk, Yorkshire, England",
    "1921",
    "Ripon, Yorkshire, England",
  ],
  [
    "I12",
    "Mary Ann",
    "Dodd",
    "F",
    "1861",
    "Thirsk, Yorkshire, England",
    "1930",
    "Ripon, Yorkshire, England",
  ],
  [
    "I13",
    "George",
    "Clarke",
    "M",
    "1862",
    "Knaresborough, Yorkshire, England",
    "1935",
    "Ripon, Yorkshire, England",
  ],
  [
    "I14",
    "Sarah",
    "Walker",
    "F",
    "1866",
    "Knaresborough, Yorkshire, England",
    "1940",
    "Ripon, Yorkshire, England",
  ],
  ["I15", "William", "Hale", "M", "1870", "York, England", "1940", "York, England"],
  [
    "I16",
    "Emily",
    "Rowntree",
    "F",
    "1872",
    "Pickering, Yorkshire, England",
    "1945",
    "York, England",
  ],
  ["I17", "John", "Pickering", "M", "1871", "Malton, Yorkshire, England", "", ""],
  [
    "I18",
    "Hannah",
    "Wood",
    "F",
    "1875",
    "Malton, Yorkshire, England",
    "1950",
    "Malton, Yorkshire, England",
  ],
  ["I19", "Peter", "Ashworth", "M", "9 AUG 1955", "Harrogate, Yorkshire, England", "", ""],
];
// [id, partners, children, marriage date, marriage place]
const FAMILIES = [
  ["F1", ["I2", "I1"], ["I3", "I4"], "24 JUL 1976", "Harrogate, Yorkshire, England"],
  ["F2", ["I5", "I6"], ["I1", "I19"], "12 JUN 1948", "York, England"],
  ["F3", ["I7", "I8"], ["I5"], "1915", "Ripon, Yorkshire, England"],
  ["F4", ["I9", "I10"], ["I6"], "1920", "York, England"],
  ["F5", ["I11", "I12"], ["I7"], "", ""],
  ["F6", ["I13", "I14"], ["I8"], "", ""],
  ["F7", ["I15", "I16"], ["I9"], "", ""],
  ["F8", ["I17", "I18"], ["I10"], "", ""],
];

function snapshot() {
  const year = (d) => Number(d.match(/\d{4}/)?.[0]) || null;
  const event = (date, place) => (date || place ? { date, place } : null);
  const ids = (key, id) =>
    FAMILIES.filter((f) => (key === "children" ? f[2] : f[1]).includes(id)).map((f) => f[0]);
  return {
    open: true,
    fileName: "Ashworth family.ged",
    path: "/Users/alex/Documents/Family/Ashworth family.ged",
    dirty: false,
    undoLabel: null,
    redoLabel: null,
    notice: null,
    people: PEOPLE.map(([id, given, surname, sex, bd, bp, dd, dp]) => ({
      id: `@${id}@`,
      given,
      surname,
      sex,
      birth: event(bd, bp),
      death: event(dd, dp),
      birthYear: year(bd),
      deathYear: year(dd),
      parentFamilies: ids("children", id).map((f) => `@${f}@`),
      partnerFamilies: ids("partners", id).map((f) => `@${f}@`),
    })),
    families: FAMILIES.map(([id, partners, children, md, mp]) => ({
      id: `@${id}@`,
      partners: partners.map((p) => `@${p}@`),
      children: children.map((c) => `@${c}@`),
      marriage: event(md, mp),
    })),
  };
}

// ---------- Stand-in for Tauri's IPC, run in the page before the app ----------
function installMockIpc({ snap, version }) {
  let nextId = 1;
  const callbacks = new Map();
  const info = {
    name: "Heritara",
    version,
    buildKind: "release",
    os: "Sample OS",
    platform: navigator.platform.startsWith("Mac")
      ? "macos"
      : navigator.platform.startsWith("Win")
        ? "windows"
        : "linux",
    dataDir: "/Users/alex/Applications/Heritara-data",
    logFile: "/Users/alex/Applications/Heritara-data/Heritara.log",
    dataDirError: null,
  };
  window.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
    transformCallback(cb) {
      const id = nextId++;
      callbacks.set(id, cb);
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    convertFileSrc: (path) => path,
    async invoke(cmd) {
      if (cmd === "app_info") return info;
      if (cmd === "tree_state") return snap;
      if (cmd === "plugin:event|listen") return nextId++;
      return null;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
}

// ---------- The views to capture ----------
// Each one selects a person and a view, then waits for the window to settle.
const SHOTS = [
  {
    name: "person",
    async setup(page) {
      await page.getByRole("option", { name: /Ashworth, Eleanor/ }).click();
      await page.getByRole("radio", { name: "Person" }).click();
    },
  },
  {
    name: "pedigree",
    async setup(page) {
      await page.getByRole("option", { name: /Ashworth, Eleanor/ }).click();
      await page.getByRole("radio", { name: "Pedigree" }).click();
    },
  },
  {
    name: "tree",
    async setup(page) {
      await page.getByRole("option", { name: /Ashworth, Eleanor/ }).click();
      await page.getByRole("radio", { name: "Tree" }).click();
    },
  },
];

const server = await createServer({
  root,
  logLevel: "error",
  server: { port: 5199, strictPort: false, open: false },
});
await server.listen();
const url = server.resolvedUrls.local[0];
const browser = await chromium.launch();
mkdirSync(outDir, { recursive: true });
try {
  for (const theme of ["light", "dark"]) {
    const context = await browser.newContext({
      viewport: SIZE,
      deviceScaleFactor: 2,
      colorScheme: theme,
      offline: false, // Vite runs on localhost; the stand-in IPC never goes online.
    });
    await context.route(/^https?:\/\/(?!localhost|127\.0\.0\.1)/, (route) => route.abort());
    await context.addInitScript(installMockIpc, { snap: snapshot(), version: VERSION });
    const page = await context.newPage();
    page.on("pageerror", (e) => console.error(`Window error: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && console.error(`Console: ${m.text()}`));
    await page.goto(url, { waitUntil: "networkidle" });
    for (const shot of SHOTS) {
      try {
        await shot.setup(page);
      } catch (e) {
        const debug = join(tmpdir(), `heritara-screenshot-failed-${shot.name}.png`);
        await page.screenshot({ path: debug });
        console.error(`"${shot.name}" failed. The window at that moment: ${debug}`);
        throw e;
      }
      await page.waitForTimeout(400);
      const file = join(outDir, `${shot.name}-${theme}.png`);
      await page.screenshot({ path: file });
      console.log(`Wrote ${file}`);
    }
    await context.close();
  }
} finally {
  await browser.close();
  await server.close();
}
