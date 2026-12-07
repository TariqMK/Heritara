// Helpers for drawing the Family Tree on screen: finding the boxes and lines inside the
// visible part of the chart (so a tree of any size only draws what can be seen), and the
// lines that lead from a person up through all their ancestors.

import { TREE_BOX as B, type TreeBox, type TreeLayout, type TreeLink } from "./familytree";
import type { Snapshot } from "./tree";

/** A rectangle in chart coordinates. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface TreeIndex {
  /** Each row's boxes, left to right. */
  rows: { y: number; boxes: TreeBox[] }[];
  links: TreeLink[];
  /** Each link's bounding box: left, top, right, bottom. */
  bounds: Float64Array;
  /** Each family's link, by family id. */
  linkOf: Map<string, TreeLink>;
}

export function indexLayout(layout: TreeLayout): TreeIndex {
  const byRow = new Map<number, TreeBox[]>();
  for (const b of layout.boxes) {
    if (!byRow.has(b.row)) byRow.set(b.row, []);
    byRow.get(b.row)!.push(b);
  }
  const rows = [...byRow.values()]
    .map((boxes) => ({ y: boxes[0].y, boxes: boxes.sort((a, b) => a.x - b.x) }))
    .sort((a, b) => a.y - b.y);
  const bounds = new Float64Array(layout.links.length * 4);
  layout.links.forEach((l, i) => {
    let left = l.anchor.x;
    let right = l.anchor.x;
    let top = Math.min(l.anchor.y, l.busY);
    let bottom = Math.max(l.anchor.y, l.busY);
    if (l.couple) {
      left = Math.min(left, l.couple.x1);
      right = Math.max(right, l.couple.x2);
      top = Math.min(top, l.couple.y);
    }
    for (const c of l.children) {
      left = Math.min(left, c.x);
      right = Math.max(right, c.x);
      bottom = Math.max(bottom, c.y);
    }
    bounds.set([left, top, right, bottom], i * 4);
  });
  const linkOf = new Map(layout.links.map((l) => [l.familyId, l]));
  return { rows, links: layout.links, bounds, linkOf };
}

/** The boxes that overlap the rectangle. */
export function boxesIn(index: TreeIndex, r: Rect): TreeBox[] {
  const out: TreeBox[] = [];
  for (const row of index.rows) {
    if (row.y + B.height < r.y || row.y > r.y + r.height) continue;
    // The first box whose right edge reaches the rectangle.
    const boxes = row.boxes;
    let lo = 0;
    let hi = boxes.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (boxes[mid].x + B.width < r.x) lo = mid + 1;
      else hi = mid;
    }
    for (let i = lo; i < boxes.length && boxes[i].x <= r.x + r.width; i++) out.push(boxes[i]);
  }
  return out;
}

/** The family lines that pass through the rectangle. */
export function linksIn(index: TreeIndex, r: Rect): TreeLink[] {
  const out: TreeLink[] = [];
  const { bounds } = index;
  const right = r.x + r.width;
  const bottom = r.y + r.height;
  for (let i = 0; i < index.links.length; i++) {
    const k = i * 4;
    if (
      bounds[k] <= right &&
      bounds[k + 2] >= r.x &&
      bounds[k + 1] <= bottom &&
      bounds[k + 3] >= r.y
    ) {
      out.push(index.links[i]);
    }
  }
  return out;
}

/** Lines from a family's parents down to each child. */
export function childLines(l: TreeLink): string {
  if (l.children.length === 0) return "";
  let lo = l.anchor.x;
  let hi = l.anchor.x;
  for (const c of l.children) {
    lo = Math.min(lo, c.x);
    hi = Math.max(hi, c.x);
  }
  let d = `M${l.anchor.x} ${l.anchor.y} V${l.busY} M${lo} ${l.busY} H${hi}`;
  for (const c of l.children) d += ` M${c.x} ${l.busY} V${c.y}`;
  return d;
}

/**
 * The lines from a person up to their parents, from those parents up to theirs, and so on:
 * for each family on the way, the marriage line and the line down to the one child on the
 * way. Each family is followed once, so a loop in bad data ends.
 */
export function ancestryLines(s: Snapshot, index: TreeIndex, id: string): string[] {
  const parentFamilies = new Map(s.people.map((p) => [p.id, p.parentFamilies]));
  const partners = new Map(s.families.map((f) => [f.id, f.partners]));
  const out: string[] = [];
  const seen = new Set<string>();
  const queue = [id];
  for (let head = 0; head < queue.length; head++) {
    const child = queue[head];
    for (const fid of parentFamilies.get(child) ?? []) {
      const l = index.linkOf.get(fid);
      if (!l) continue;
      const key = `${fid}>${child}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const c = l.children.find((k) => k.id === child);
      if (c) out.push(`M${l.anchor.x} ${l.anchor.y} V${l.busY} H${c.x} V${c.y}`);
      if (seen.has(fid)) continue;
      seen.add(fid);
      if (l.couple) out.push(`M${l.couple.x1} ${l.couple.y} H${l.couple.x2}`);
      queue.push(...(partners.get(fid) ?? []));
    }
  }
  return out;
}
