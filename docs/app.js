// Heritara product page: live previews of the Tree, Pedigree, date and search views, and the download links.
"use strict";

// ---------- A made-up sample family (no real people) ----------
// id: [given, surname, born, died, father, mother]
const PEOPLE = {
  james: ["James", "Ashworth", 1858, 1921],
  maryann: ["Mary Ann", "Dodd", 1861, 1930],
  george: ["George", "Clarke", 1862, 1935],
  sarah: ["Sarah", "Walker", 1866, 1940],
  william: ["William", "Hale", 1870, 1940],
  emily: ["Emily", "Rowntree", 1872, 1945],
  john: ["John", "Pickering", 1871, null],
  hannah: ["Hannah", "Wood", 1875, 1950],
  henry: ["Henry", "Ashworth", 1890, 1962, "james", "maryann"],
  edith: ["Edith", "Clarke", 1893, 1971, "george", "sarah"],
  arthur: ["Arthur", "Hale", 1897, 1958, "william", "emily"],
  ada: ["Ada", "Pickering", 1899, 1980, "john", "hannah"],
  walter: ["Walter", "Ashworth", 1921, 1994, "henry", "edith"],
  margaret: ["Margaret", "Hale", 1924, 2011, "arthur", "ada"],
  eleanor: ["Eleanor", "Ashworth", 1952, null, "walter", "margaret"],
  david: ["David", "Lowe", 1949, null],
  peter: ["Peter", "Ashworth", 1955, null, "walter", "margaret"],
  thomas: ["Thomas", "Lowe", 1978, null, "david", "eleanor"],
  clara: ["Clara", "Lowe", 1981, null, "david", "eleanor"],
  zoe: ["Zoë", "Ashworth", 1984, null, "peter"],
};

const person = (id) => {
  const [given, surname, born, died, father, mother] = PEOPLE[id];
  return { id, given, surname, born, died, father, mother };
};
const fullName = (p) => `${p.given} ${p.surname}`;
// Life span in the app's register style.
const span = (p) =>
  p.born && p.died ? `${p.born}–${p.died}` : p.born ? `b. ${p.born}` : p.died ? `d. ${p.died}` : "";
const sorted = Object.keys(PEOPLE)
  .map(person)
  .sort((a, b) => a.surname.localeCompare(b.surname) || a.given.localeCompare(b.given));

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Waits, and keeps waiting while the tab is hidden, so nothing runs in the background. */
function sleep(ms) {
  return new Promise((resolve) => {
    const tick = () => (document.hidden ? setTimeout(tick, 500) : resolve());
    setTimeout(tick, ms);
  });
}

function el(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html !== undefined) e.innerHTML = html;
  return e;
}

function listRow(p) {
  return `<span class="one-line"><b>${p.surname}</b>, ${p.given}</span><span class="yrs">${span(p)}</span>`;
}

function personBox(p, x, y, w, h) {
  const b = el(
    "div",
    "pbox",
    `<span class="n">${fullName(p)}</span><span class="y">${span(p)}</span>`,
  );
  Object.assign(b.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` });
  return b;
}

// ---------- Hero: the Tree view ----------
// Box centres (x) by row, on a 960 px wide chart, as the app lays this family out.
const TREE_ROWS = [
  {
    james: 59,
    maryann: 181,
    george: 299,
    sarah: 421,
    william: 539,
    emily: 661,
    john: 779,
    hannah: 901,
  },
  { henry: 179, edith: 301, arthur: 659, ada: 781 },
  { walter: 419, margaret: 541 },
  { eleanor: 419, david: 541, peter: 684 },
  { thomas: 419, clara: 541, zoe: 684 },
];
const TREE_FAMILIES = [
  [["james", "maryann"], ["henry"]],
  [["george", "sarah"], ["edith"]],
  [["william", "emily"], ["arthur"]],
  [["john", "hannah"], ["ada"]],
  [["henry", "edith"], ["walter"]],
  [["arthur", "ada"], ["margaret"]],
  [
    ["walter", "margaret"],
    ["eleanor", "peter"],
  ],
  [
    ["eleanor", "david"],
    ["thomas", "clara"],
  ],
  [["peter"], ["zoe"]],
];
const BOX_W = 116;
const BOX_H = 44;
const ROW_STEP = 88;
// The people someone selects in turn while browsing the chart.
const BROWSE = ["eleanor", "walter", "henry", "edith", "margaret", "ada", "peter", "zoe", "clara"];

function buildTree() {
  const tree = document.getElementById("hero-tree");
  const pos = {};
  TREE_ROWS.forEach((row, r) => {
    for (const [id, cx] of Object.entries(row)) pos[id] = { cx, top: r * ROW_STEP };
  });

  const lines = [];
  for (const [partners, children] of TREE_FAMILIES) {
    const ps = partners.map((id) => pos[id]);
    const mid = ps[0].top + BOX_H / 2;
    let dropX = ps[0].cx;
    let dropY = ps[0].top + BOX_H;
    if (ps.length === 2) {
      const [a, b] = ps[0].cx < ps[1].cx ? ps : [ps[1], ps[0]];
      lines.push(`M${a.cx + BOX_W / 2} ${mid}H${b.cx - BOX_W / 2}`);
      dropX = (a.cx + b.cx) / 2;
      dropY = mid;
    }
    const busY = ps[0].top + BOX_H + (ROW_STEP - BOX_H) / 2;
    const xs = children.map((id) => pos[id].cx);
    lines.push(`M${dropX} ${dropY}V${busY}H${Math.min(dropX, ...xs)}H${Math.max(dropX, ...xs)}`);
    for (const id of children) lines.push(`M${pos[id].cx} ${busY}V${pos[id].top}`);
  }
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("width", "960");
  svg.setAttribute("height", "460");
  svg.innerHTML = `<path d="${lines.join("")}"/>`;
  tree.append(svg);

  const boxes = {};
  for (const [id, p] of Object.entries(pos)) {
    boxes[id] = personBox(person(id), p.cx - BOX_W / 2, p.top, BOX_W, BOX_H);
    tree.append(boxes[id]);
  }

  const list = document.getElementById("hero-list");
  const rows = {};
  for (const p of sorted) {
    rows[p.id] = el("li", "", listRow(p));
    list.append(rows[p.id]);
  }

  // Zoom the chart to fit its area, as the app's Fit does, but never so far that text drops below 11 px.
  const wrap = tree.parentElement;
  const zoomLabel = document.getElementById("hero-zoom");
  const fit = () => {
    const scale = Math.max(0.92, Math.min(1, (wrap.clientWidth - 24) / 960));
    tree.style.transform = `scale(${scale})`;
    zoomLabel.textContent = `${Math.round(scale * 100)}%`;
  };
  fit();
  new ResizeObserver(fit).observe(wrap);

  let step = 0;
  const select = (id) => {
    for (const b of Object.values(boxes)) b.classList.remove("sel");
    for (const r of Object.values(rows)) r.classList.remove("sel");
    boxes[id].classList.add("sel");
    rows[id].classList.add("sel");
    // Scroll the list (by transform, so nothing reflows) to keep the selected row in view.
    const visible = Math.floor(list.parentElement.clientHeight / 30);
    const index = sorted.findIndex((p) => p.id === id);
    const first = Math.max(0, Math.min(index - Math.floor(visible / 2), sorted.length - visible));
    list.style.transform = `translateY(${-first * 30}px)`;
  };
  select(BROWSE[0]);
  if (reduceMotion) return;
  setInterval(() => {
    if (document.hidden) return;
    step = (step + 1) % BROWSE.length;
    select(BROWSE[step]);
  }, 2600);
}

// ---------- Pedigree ----------
const PED_FOCUS = ["eleanor", "walter", "margaret", "henry", "eleanor", "clara"];

function buildPedigree() {
  const box = document.getElementById("pedigree");
  const title = document.getElementById("ped-title");
  let slots = [];
  let links = [];
  let focus = PED_FOCUS[0];

  function layout() {
    box.innerHTML = "";
    const W = box.clientWidth;
    const H = box.clientHeight;
    const cols = W < 420 ? 2 : W < 680 ? 3 : 4;
    const colW = W / cols;
    const gap = 28;
    const w = colW - gap;
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    box.append(svg);
    slots = [];
    links = [];
    for (let c = 0; c < cols; c++) {
      const n = 2 ** c;
      const slotH = H / n;
      const h = Math.min(46, slotH - 6);
      for (let i = 0; i < n; i++) {
        const k = n + i; // Ahnentafel number: person 1, father 2k, mother 2k + 1.
        const x = gap / 2 + c * colW;
        const cy = (i + 0.5) * slotH;
        const b = personBox({ given: "", surname: "" }, x, cy - h / 2, w, h);
        box.append(b);
        slots[k] = b;
        if (c < cols - 1) {
          const nextH = H / (n * 2);
          const fy = (2 * i + 0.5) * nextH;
          const my = (2 * i + 1.5) * nextH;
          const xm = x + w + gap / 2;
          const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
          path.setAttribute(
            "d",
            `M${x + w} ${cy}H${xm}M${xm} ${fy}V${my}M${xm} ${fy}H${xm + gap / 2}M${xm} ${my}H${xm + gap / 2}`,
          );
          svg.append(path);
          links[k] = path; // The lines from slot k to its two parents.
        }
      }
    }
    fill();
  }

  function fill() {
    const ids = [];
    ids[1] = focus;
    for (let k = 1; k < slots.length; k++) {
      const b = slots[k];
      if (!b) continue;
      const id = ids[k];
      const child = ids[k >> 1];
      if (id) {
        const p = person(id);
        ids[2 * k] = p.father;
        ids[2 * k + 1] = p.mother;
      }
      b.className = "pbox";
      b.style.visibility = "visible";
      if (id) {
        const p = person(id);
        b.querySelector(".n").textContent = fullName(p);
        b.querySelector(".y").textContent = span(p);
        if (k === 1) b.classList.add("sel");
      } else if (child && k > 1) {
        b.classList.add("empty");
        b.querySelector(".n").textContent = k % 2 === 0 ? "+ Add Father" : "+ Add Mother";
        b.querySelector(".y").textContent = "";
      } else {
        b.style.visibility = "hidden";
      }
      if (links[k]) links[k].style.visibility = id ? "visible" : "hidden";
    }
    title.textContent = `Ancestors of ${fullName(person(focus))}`;
  }

  layout();
  let width = box.clientWidth;
  new ResizeObserver(() => {
    if (box.clientWidth !== width) {
      width = box.clientWidth;
      layout();
    }
  }).observe(box);
  if (reduceMotion) return;
  let step = 0;
  setInterval(async () => {
    if (document.hidden) return;
    step = (step + 1) % PED_FOCUS.length;
    box.classList.add("fading");
    await new Promise((r) => setTimeout(r, 260));
    focus = PED_FOCUS[step];
    fill();
    box.classList.remove("fading");
  }, 3400);
}

// ---------- Dates typed in plain words ----------
const DATES = [
  { typed: "12 March 1890", saved: "12 MAR 1890", status: "Saved as a standard date" },
  { typed: "about 1890", saved: "ABT 1890", status: "Saved as a standard date" },
  {
    typed: "between 1889 and 1891",
    saved: "BET 1889 AND 1891",
    status: "Saved as a standard date",
  },
  {
    typed: "the winter of the big snow",
    saved: "the winter of the big snow",
    status: "Saved as text",
  },
];

async function runDates() {
  const text = document.getElementById("date-text");
  const status = document.getElementById("date-status");
  const caret = document.getElementById("caret");
  const show = (d) => {
    text.textContent = d.saved;
    status.innerHTML = `<span class="tag">${d.status}</span>`;
    caret.classList.add("hidden");
  };
  if (reduceMotion) return show(DATES[0]);
  for (let i = 0; ; i = (i + 1) % DATES.length) {
    const d = DATES[i];
    text.textContent = "";
    status.innerHTML = "&nbsp;";
    caret.classList.remove("hidden");
    await sleep(700);
    for (const ch of d.typed) {
      text.textContent += ch;
      await sleep(70 + Math.random() * 60);
    }
    await sleep(700);
    show(d);
    await sleep(2600);
  }
}

// ---------- Search ----------
const QUERIES = ["ashworth", "zoe", "1921", "hale"];

function fold(s) {
  return s
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase();
}
function matches(p, q) {
  const hay = fold(`${p.given} ${p.surname} ${p.born ?? ""} ${p.died ?? ""}`);
  return fold(q)
    .split(/\s+/)
    .filter(Boolean)
    .every((w) => hay.includes(w));
}

async function runSearch() {
  const text = document.getElementById("search-text");
  const count = document.getElementById("search-count");
  const list = document.getElementById("search-list");
  const render = (q) => {
    const shown = sorted.filter((p) => matches(p, q));
    count.textContent = q.trim()
      ? `${shown.length} of ${sorted.length}`
      : `${sorted.length} people`;
    list.innerHTML = shown
      .slice(0, 6)
      .map((p) => `<li>${listRow(p)}</li>`)
      .join("");
  };
  if (reduceMotion) {
    text.textContent = "zoe";
    return render("zoe");
  }
  for (let i = 0; ; i = (i + 1) % QUERIES.length) {
    const q = QUERIES[i];
    text.textContent = "";
    render("");
    await sleep(900);
    for (const ch of q) {
      text.textContent += ch;
      render(text.textContent);
      await sleep(140 + Math.random() * 80);
    }
    await sleep(2600);
  }
}

// ---------- Keyboard shortcuts in the platform's form ----------
function localiseKeys(os) {
  if (os === "macos" || os === null) return;
  for (const k of document.querySelectorAll("kbd[data-key]"))
    k.textContent = `Ctrl+${k.dataset.key}`;
}

// ---------- Downloads ----------
const REPO = "TariqMK/Heritara";
const ASSET = {
  windows: /windows-x64\.exe$/i,
  macos: /macos-arm64\.zip$/i,
  linux: /linux-x64\.tar\.gz$/i,
};
const OS_NAME = { windows: "Windows", macos: "macOS", linux: "Linux" };

function detectOS() {
  const platform = (navigator.userAgentData?.platform || navigator.platform || "").toLowerCase();
  const ua = navigator.userAgent.toLowerCase();
  if (/android|iphone|ipad|ipod/.test(ua)) return null; // Phones and tablets get no direct download.
  if (platform.includes("win")) return "windows";
  if (platform.includes("mac")) return "macos";
  if (platform.includes("linux")) return "linux";
  return null;
}

async function wireDownloads(os) {
  const hero = document.getElementById("hero-download");
  if (os) {
    hero.textContent = `Download for ${OS_NAME[os]}`;
    document.querySelector(`.platform[data-os="${os}"]`)?.classList.add("detected");
  }
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) return;
    const rel = await res.json();
    for (const [key, pattern] of Object.entries(ASSET)) {
      const asset = rel.assets?.find((a) => pattern.test(a.name));
      if (!asset) continue;
      const card = document.querySelector(`.platform[data-os="${key}"]`);
      card.href = asset.browser_download_url;
      card.querySelector(".size").textContent =
        `${Math.max(1, Math.round(asset.size / 1048576))} MB`;
      if (key === os) hero.href = asset.browser_download_url;
    }
    const date = new Date(rel.published_at).toLocaleDateString("en-GB", {
      day: "numeric",
      month: "short",
      year: "numeric",
    });
    document.getElementById("dl-version").textContent = `${rel.tag_name} · released ${date}`;
    document.getElementById("hero-meta").textContent =
      `${rel.tag_name} · Free · Offline · No tracking · Windows, macOS, Linux`;
  } catch {
    // Offline, rate-limited (60 requests an hour) or no release yet: change nothing.
  }
}

const os = detectOS();
localiseKeys(os);
buildTree();
buildPedigree();
runDates();
runSearch();
wireDownloads(os);
