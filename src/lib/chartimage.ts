// Turns the Family Tree and Pedigree charts into images: an SVG file, or a PNG drawn from it.
// The image is built from the chart's layout, not copied from the screen, so it holds the whole
// chart (or a chosen part) at full sharpness, in a light or dark theme, with no buttons in it.

import { BOX, type Layout as PedigreeLayout, type Placed } from "./pedigree";
import { TREE_BOX, type TreeLayout } from "./familytree";
import { displayName, lifeSpan } from "./tree";

export type ImageTheme = "light" | "dark";
export type ImageFormat = "png" | "svg";

/** A part of the chart, in chart units. */
export interface Area {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface ImageBox {
  x: number;
  y: number;
  width: number;
  height: number;
  name: string;
  years: string;
  tag?: string;
  dashed?: boolean;
  highlight?: boolean;
  more?: boolean;
}

interface ImageLine {
  d: string;
  strong?: boolean;
}

/** A chart ready to draw: boxes and lines in chart units, padding included. */
export interface ChartImage {
  width: number;
  height: number;
  boxes: ImageBox[];
  lines: ImageLine[];
}

/** The app's own colours (see +layout.svelte), so an image looks like the chart on screen. */
const PALETTE = {
  light: {
    bg: "#f7f7f8",
    surface: "#ffffff",
    border: "#e4e4e7",
    text: "#18181b",
    muted: "#63636b",
    accent: "#2f5d8a",
    selected: "#e9eef4",
  },
  dark: {
    bg: "#111113",
    surface: "#1a1a1d",
    border: "#2e2e33",
    text: "#ededf0",
    muted: "#a0a0a8",
    accent: "#8fb3d9",
    selected: "#23303d",
  },
};

export const FONT =
  '-apple-system, BlinkMacSystemFont, "Segoe UI Variable", "Segoe UI", system-ui, Ubuntu, Cantarell, "Noto Sans", sans-serif';
const NAME_FONT = `500 14px ${FONT}`;
const PAD = 32;

/** Measures text in pixels. The window passes a canvas; tests pass a simple estimate. */
export type Measure = (text: string, font: string) => number;

/** The Family Tree chart, everyone in the file. No one is highlighted. */
export function treeImage(layout: TreeLayout): ChartImage {
  const lines: ImageLine[] = [];
  for (const l of layout.links) {
    if (l.couple) {
      lines.push({ d: `M${l.couple.x1} ${l.couple.y} H${l.couple.x2}`, strong: true });
    }
    if (l.children.length > 0) {
      const xs = [l.anchor.x, ...l.children.map((c) => c.x)];
      let d = `M${l.anchor.x} ${l.anchor.y} V${l.busY} M${Math.min(...xs)} ${l.busY} H${Math.max(...xs)}`;
      for (const c of l.children) d += ` M${c.x} ${l.busY} V${c.y}`;
      lines.push({ d });
    }
  }
  return {
    width: layout.width + PAD * 2,
    height: layout.height + PAD * 2,
    lines: lines.map((l) => ({ ...l, d: shift(l.d, PAD) })),
    boxes: layout.boxes.map((b) => ({
      x: b.x + PAD,
      y: b.y + PAD,
      width: TREE_BOX.width,
      height: TREE_BOX.height,
      name: displayName(b.person),
      years: lifeSpan(b.person),
    })),
  };
}

/** The Pedigree chart. Empty "Add Father / Add Mother" slots are left out: they are buttons. */
export function pedigreeImage(layout: PedigreeLayout): ChartImage {
  const elbow = (from: Placed, to: Placed) => {
    const x1 = from.x + BOX.width;
    const y1 = from.y + BOX.height / 2;
    const y2 = to.y + BOX.height / 2;
    return `M${x1} ${y1} H${x1 + BOX.gap / 2} V${y2} H${to.x}`;
  };
  return {
    width: layout.width + PAD * 2,
    height: layout.height + PAD * 2,
    lines: layout.lines
      .filter((l) => l.to.person)
      .map((l) => ({ d: shift(elbow(l.from, l.to), PAD) })),
    boxes: layout.boxes
      .filter((b) => b.person)
      .map((b) => ({
        x: b.x + PAD,
        y: b.y + PAD,
        width: BOX.width,
        height: BOX.height,
        name: displayName(b.person!),
        years: lifeSpan(b.person!),
        tag: b.repeatOf !== null ? "Repeated" : undefined,
        dashed: b.repeatOf !== null,
        highlight: b.number === 1,
        more: b.hasMore,
      })),
  };
}

/** Moves every coordinate in an SVG path made of M, H and V commands by `by`. */
function shift(d: string, by: number): string {
  return d.replace(/([MHV])(-?[\d.]+)(?: (-?[\d.]+))?/g, (_, cmd: string, a: string, b?: string) =>
    b !== undefined ? `${cmd}${+a + by} ${+b + by}` : `${cmd}${+a + by}`,
  );
}

/** Shortens text with "…" so it fits `max` pixels. */
export function fit(text: string, max: number, font: string, measure: Measure): string {
  if (measure(text, font) <= max) return text;
  let lo = 0;
  let hi = text.length;
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2);
    if (measure(text.slice(0, mid).trimEnd() + "…", font) <= max) lo = mid;
    else hi = mid - 1;
  }
  return text.slice(0, lo).trimEnd() + "…";
}

function esc(text: string): string {
  return text.replace(
    /[&<>"]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!,
  );
}

/** Keeps an area inside the chart. Returns the whole chart when no area is given. */
export function clampArea(chart: ChartImage, area?: Area): Area {
  if (!area) return { x: 0, y: 0, width: chart.width, height: chart.height };
  const x = Math.max(0, Math.min(chart.width, area.x));
  const y = Math.max(0, Math.min(chart.height, area.y));
  return {
    x,
    y,
    width: Math.max(1, Math.min(chart.width - x, area.width)),
    height: Math.max(1, Math.min(chart.height - y, area.height)),
  };
}

/** The chart as an SVG document, in the chosen theme, cropped to `area` if given. */
export function toSvg(chart: ChartImage, theme: ImageTheme, measure: Measure, area?: Area): string {
  const c = PALETTE[theme];
  const a = clampArea(chart, area);
  const r = (n: number) => Math.round(n * 100) / 100;
  const out: string[] = [];
  out.push(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${r(a.width)}" height="${r(a.height)}" viewBox="${r(a.x)} ${r(a.y)} ${r(a.width)} ${r(a.height)}" font-family='${FONT}'>`,
    `<rect x="${r(a.x)}" y="${r(a.y)}" width="${r(a.width)}" height="${r(a.height)}" fill="${c.bg}"/>`,
  );
  // Lines are a mix of the muted text colour and the background, as on screen.
  out.push(`<g fill="none" stroke="${c.muted}" stroke-opacity="0.55" stroke-width="1">`);
  for (const l of chart.lines) {
    out.push(`<path d="${l.d}"${l.strong ? ' stroke-width="2"' : ""}/>`);
  }
  out.push("</g>");
  for (const b of chart.boxes) {
    // Skip boxes wholly outside the area, so a cropped SVG stays small.
    if (
      b.x > a.x + a.width ||
      b.x + b.width < a.x ||
      b.y > a.y + a.height ||
      b.y + b.height < a.y
    ) {
      continue;
    }
    const right = b.more ? 24 : 12;
    const name = fit(b.name, b.width - 12 - right, NAME_FONT, measure);
    const stroke = b.highlight ? c.accent : c.border;
    out.push(
      `<g>`,
      `<rect x="${b.x + 0.5}" y="${b.y + 0.5}" width="${b.width - 1}" height="${b.height - 1}" rx="7.5" fill="${b.highlight ? c.selected : c.surface}" stroke="${stroke}"${b.dashed ? ' stroke-dasharray="4 3"' : ""}/>`,
      `<text x="${b.x + 12}" y="${b.y + 21}" font-size="14" font-weight="500" fill="${c.text}">${esc(name)}</text>`,
    );
    let years = `<tspan fill="${c.muted}">${esc(b.years)}</tspan>`;
    if (b.tag) years += `<tspan dx="8" font-size="11" fill="${c.muted}">${esc(b.tag)}</tspan>`;
    out.push(
      `<text x="${b.x + 12}" y="${b.y + 38}" font-size="12" font-variant-numeric="tabular-nums">${years}</text>`,
    );
    if (b.more) {
      out.push(
        `<text x="${b.x + b.width - 10}" y="${b.y + b.height / 2 + 5}" font-size="16" text-anchor="end" fill="${c.muted}">›</text>`,
      );
    }
    out.push(`</g>`);
  }
  out.push("</svg>");
  return out.join("\n");
}

/** Largest canvas the webviews draw reliably: 16,000 px a side and 100 million pixels. */
const MAX_SIDE = 16000;
const MAX_PIXELS = 100_000_000;

/** PNG scale: 2x for sharp text, smaller when a big chart would pass the canvas limits. */
export function pngScale(area: Area): number {
  const bySide = MAX_SIDE / Math.max(area.width, area.height);
  const byPixels = Math.sqrt(MAX_PIXELS / (area.width * area.height));
  return Math.min(2, bySide, byPixels);
}

/** Draws an SVG document to a PNG file's bytes. */
export async function svgToPng(svg: string, area: Area): Promise<Uint8Array> {
  const scale = pngScale(area);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(area.width * scale));
  canvas.height = Math.max(1, Math.round(area.height * scale));
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("This computer couldn't make a drawing surface for the image.");
  const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    const img = new Image();
    img.decoding = "async";
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("The chart couldn't be drawn as an image."));
      img.src = url;
    });
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
  } finally {
    URL.revokeObjectURL(url);
  }
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  if (!blob) throw new Error("The chart is too big to save as a PNG. Try SVG, or Visible Part.");
  return new Uint8Array(await blob.arrayBuffer());
}

/** Measures text with a canvas, as the window draws it. */
export function canvasMeasure(): Measure {
  const ctx = document.createElement("canvas").getContext("2d");
  return (text, font) => {
    if (!ctx) return text.length * 8;
    ctx.font = font;
    return ctx.measureText(text).width;
  };
}
