// Lays out the whole family tree top to bottom: the oldest generation in the top row,
// partners side by side, and each family's children in the row below, under their parents.
// Unconnected families are laid out separately and placed side by side, largest first.

import type { Family, Person, Snapshot } from "./tree";

export const TREE_BOX = {
  width: 168,
  height: 48,
  /** Space between partners in one couple. */
  partnerGap: 20,
  /** Space between neighbouring couples or single people in a row. */
  gap: 28,
  /** Space between unconnected groups of people. */
  groupGap: 80,
  /** Vertical space between rows. */
  rowGap: 72,
};

export interface TreeBox {
  person: Person;
  row: number;
  x: number;
  y: number;
}

export interface TreeLink {
  familyId: string;
  /** Marriage line between partners, if the family has two placed partners. */
  couple: { x1: number; x2: number; y: number } | null;
  /** The point that the child lines come from. */
  anchor: { x: number; y: number };
  /** Height of the horizontal line that joins the children. */
  busY: number;
  /** The top centre of each child box. */
  children: { x: number; y: number }[];
}

export interface TreeLayout {
  width: number;
  height: number;
  rows: number;
  boxes: TreeBox[];
  links: TreeLink[];
}

/** Rows (generations) for every person: parents one row above children, partners in one row. */
export function generations(s: Snapshot): Map<string, number> {
  const people = new Map(s.people.map((p) => [p.id, p]));
  const families = s.families.map((f) => ({
    partners: f.partners.filter((id) => people.has(id)),
    children: f.children.filter((id) => people.has(id)),
  }));
  const hasParents = (id: string) =>
    families.some((f) => f.children.includes(id) && f.partners.length > 0);
  const gen = new Map(s.people.map((p) => [p.id, 0]));
  const limit = s.people.length + 10; // Stops a loop in bad data (someone their own ancestor).

  // Push rows down until every child is below its parents and partners share a row.
  const relax = () => {
    for (let pass = 0; pass < limit; pass++) {
      let changed = false;
      for (const f of families) {
        const top = Math.max(...f.partners.map((id) => gen.get(id)!), -1);
        for (const id of f.partners) {
          if (gen.get(id)! < top) {
            gen.set(id, top);
            changed = true;
          }
        }
        if (top < 0) continue;
        for (const id of f.children) {
          if (gen.get(id)! < top + 1) {
            gen.set(id, top + 1);
            changed = true;
          }
        }
      }
      if (!changed) return;
    }
  };

  relax();
  // A person with no recorded parents moves down to sit just above their children,
  // so a couple whose child married into a later generation doesn't float at the top.
  for (let round = 0; round < 4; round++) {
    let changed = false;
    for (const p of s.people) {
      if (hasParents(p.id)) continue;
      const own = families.filter((f) => f.partners.includes(p.id));
      // Stay level with a partner who has parents: their row is fixed by them.
      if (own.some((f) => f.partners.some((id) => id !== p.id && hasParents(id)))) continue;
      const kids = own.flatMap((f) => f.children).map((id) => gen.get(id)!);
      if (kids.length === 0) continue;
      const target = Math.min(...kids) - 1;
      if (target > gen.get(p.id)!) {
        gen.set(p.id, target);
        changed = true;
      }
    }
    if (!changed) break;
    relax();
  }
  return gen;
}

/** Groups of people joined by any parent, partner or child link. */
function components(s: Snapshot): string[][] {
  const parent = new Map(s.people.map((p) => [p.id, p.id]));
  const find = (id: string): string => {
    let r = id;
    while (parent.get(r) !== r) r = parent.get(r)!;
    parent.set(id, r);
    return r;
  };
  for (const f of s.families) {
    const ids = [...f.partners, ...f.children].filter((id) => parent.has(id));
    for (const id of ids.slice(1)) parent.set(find(id), find(ids[0]));
  }
  const groups = new Map<string, string[]>();
  for (const p of s.people) {
    const r = find(p.id);
    if (!groups.has(r)) groups.set(r, []);
    groups.get(r)!.push(p.id);
  }
  return [...groups.values()].sort((a, b) => b.length - a.length);
}

interface Unit {
  row: number;
  members: string[];
  x: number;
  order: number;
}

/** Puts partners side by side. Someone with several partners sits between them. */
function orderPartners(ids: string[], partnersOf: (id: string) => string[]): string[] {
  const set = new Set(ids);
  const near = (id: string) => partnersOf(id).filter((p) => set.has(p));
  const hub = ids.find((id) => near(id).length >= 2 && ids.length === near(id).length + 1);
  if (hub) {
    const others = near(hub);
    const half = Math.floor(others.length / 2);
    return [...others.slice(0, half), hub, ...others.slice(half)];
  }
  // A chain: start from an end (someone with one partner) and walk along.
  const start = ids.find((id) => near(id).length <= 1) ?? ids[0];
  const out: string[] = [];
  const queue = [start];
  const seen = new Set<string>();
  while (queue.length) {
    const id = queue.shift()!;
    if (seen.has(id)) continue;
    seen.add(id);
    out.push(id);
    queue.push(...near(id));
  }
  return out;
}

function layoutGroup(
  s: Snapshot,
  ids: string[],
  gen: Map<string, number>,
): { boxes: Map<string, { x: number; row: number }>; width: number } {
  const B = TREE_BOX;
  const people = new Map(s.people.map((p) => [p.id, p]));
  const inGroup = new Set(ids);
  const families = s.families.filter((f) =>
    [...f.partners, ...f.children].some((id) => inGroup.has(id)),
  );
  const partnersOf = (id: string) =>
    families
      .filter((f) => f.partners.includes(id))
      .flatMap((f) => f.partners)
      .filter((p) => p !== id && inGroup.has(p));
  const parentsOf = (id: string) =>
    families
      .filter((f) => f.children.includes(id))
      .flatMap((f) => f.partners)
      .filter((p) => inGroup.has(p));
  const childrenOf = (id: string) =>
    families
      .filter((f) => f.partners.includes(id))
      .flatMap((f) => f.children)
      .filter((c) => inGroup.has(c));

  // Visit order: a walk through the family from the oldest person, used for the first order.
  const top = [...ids].sort((a, b) => gen.get(a)! - gen.get(b)!)[0];
  const visit = new Map<string, number>();
  const queue = [top];
  while (queue.length) {
    const id = queue.shift()!;
    if (visit.has(id)) continue;
    visit.set(id, visit.size);
    const kids = childrenOf(id).sort(
      (a, b) => (people.get(a)!.birthYear ?? 1e9) - (people.get(b)!.birthYear ?? 1e9),
    );
    queue.push(...partnersOf(id), ...kids, ...parentsOf(id));
  }

  // Couples: partners in the same row become one unit.
  const unitOf = new Map<string, Unit>();
  const units: Unit[] = [];
  for (const id of [...ids].sort((a, b) => visit.get(a)! - visit.get(b)!)) {
    if (unitOf.has(id)) continue;
    const row = gen.get(id)!;
    const members: string[] = [];
    const stack = [id];
    while (stack.length) {
      const m = stack.pop()!;
      if (members.includes(m)) continue;
      members.push(m);
      stack.push(...partnersOf(m).filter((p) => gen.get(p) === row));
    }
    const unit: Unit = { row, members: orderPartners(members, partnersOf), x: 0, order: 0 };
    for (const m of members) unitOf.set(m, unit);
    units.push(unit);
  }

  const rowCount = Math.max(...units.map((u) => u.row)) + 1;
  const rows: Unit[][] = Array.from({ length: rowCount }, () => []);
  for (const u of units) rows[u.row].push(u);
  const minVisit = (u: Unit) => Math.min(...u.members.map((m) => visit.get(m)!));
  for (const r of rows) {
    r.sort((a, b) => minVisit(a) - minVisit(b));
    r.forEach((u, i) => (u.order = i));
  }

  // Fewer crossing lines: sort each row by the average place of its parents, then children.
  const mean = (xs: number[]) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null);
  // A person's place in their row, counting each partner within a couple as a fraction.
  const place0 = (id: string) => {
    const u = unitOf.get(id)!;
    return u.order + (u.members.indexOf(id) + 0.5) / u.members.length;
  };
  // Units with no links in the other row keep their place; the rest are sorted into the
  // places that are left.
  const reorder = (r: Unit[], neighbours: (id: string) => string[]) => {
    const key = new Map<Unit, number>();
    for (const u of r) {
      const k = mean(u.members.flatMap(neighbours).map(place0));
      if (k !== null) key.set(u, k);
    }
    const moving = r
      .filter((u) => key.has(u))
      .sort((a, b) => key.get(a)! - key.get(b)! || a.order - b.order);
    const next = r.map((u) => (key.has(u) ? moving.shift()! : u));
    next.forEach((u, i) => {
      u.order = i;
      r[i] = u;
    });
  };
  const above = (row: number) => (id: string) => parentsOf(id).filter((p) => gen.get(p)! < row);
  const below = (row: number) => (id: string) => childrenOf(id).filter((c) => gen.get(c)! > row);
  for (let pass = 0; pass < 4; pass++) {
    for (let g = 1; g < rowCount; g++) reorder(rows[g], above(g));
    for (let g = rowCount - 2; g >= 0; g--) reorder(rows[g], below(g));
  }

  const widthOf = (u: Unit) => u.members.length * B.width + (u.members.length - 1) * B.partnerGap;
  const offset = (u: Unit, id: string) => u.members.indexOf(id) * (B.width + B.partnerGap);
  const centre = (id: string) => {
    const u = unitOf.get(id)!;
    return u.x + offset(u, id) + B.width / 2;
  };

  // Place a row as close to each unit's wished-for left edge as the order and gaps allow.
  // Packing from the left and from the right and taking the average centres brothers and
  // sisters under their parents instead of pushing them all to one side.
  const place = (r: Unit[], wish: (u: Unit) => number | null) => {
    if (r.length === 0) return;
    const want = r.map((u) => wish(u) ?? u.x);
    const left: number[] = [];
    r.forEach((u, i) => {
      left[i] = i === 0 ? want[0] : Math.max(want[i], left[i - 1] + widthOf(r[i - 1]) + B.gap);
    });
    const right: number[] = [];
    for (let i = r.length - 1; i >= 0; i--) {
      right[i] =
        i === r.length - 1 ? want[i] : Math.min(want[i], right[i + 1] - widthOf(r[i]) - B.gap);
    }
    r.forEach((u, i) => (u.x = (left[i] + right[i]) / 2));
  };

  const fromParents = (u: Unit) => {
    const wishes = u.members.flatMap((m) => {
      const ps = above(u.row)(m);
      if (ps.length === 0) return [];
      // The family's anchor sits between its partners.
      const fams = families.filter((f) => f.children.includes(m));
      return fams
        .map((f) => mean(f.partners.filter((p) => ps.includes(p)).map(centre)))
        .filter((x): x is number => x !== null)
        .map((x) => x - offset(u, m) - B.width / 2);
    });
    return mean(wishes);
  };
  const fromChildren = (u: Unit) => {
    const wishes = families
      .filter((f) => f.partners.some((p) => u.members.includes(p)))
      .flatMap((f) => {
        const kids = f.children.filter((c) => inGroup.has(c) && gen.get(c)! > u.row);
        if (kids.length === 0) return [];
        const mine = f.partners.filter((p) => u.members.includes(p));
        const anchor = mean(mine.map((p) => offset(u, p) + B.width / 2))!;
        return [mean(kids.map(centre))! - anchor];
      });
    return mean(wishes);
  };

  for (const r of rows) {
    let x = 0;
    for (const u of r) {
      u.x = x;
      x += widthOf(u) + B.gap;
    }
  }
  for (let pass = 0; pass < 8; pass++) {
    for (let g = rowCount - 2; g >= 0; g--) place(rows[g], fromChildren);
    for (let g = 1; g < rowCount; g++) place(rows[g], fromParents);
  }

  const minX = Math.min(...units.map((u) => u.x));
  const maxX = Math.max(...units.map((u) => u.x + widthOf(u)));
  const boxes = new Map<string, { x: number; row: number }>();
  for (const u of units) {
    for (const m of u.members) boxes.set(m, { x: u.x - minX + offset(u, m), row: u.row });
  }
  return { boxes, width: maxX - minX };
}

export function layoutFamilyTree(s: Snapshot): TreeLayout {
  const B = TREE_BOX;
  const gen = generations(s);
  const people = new Map(s.people.map((p) => [p.id, p]));
  const placed = new Map<string, { x: number; row: number }>();
  let x = 0;
  for (const ids of components(s)) {
    const group = layoutGroup(s, ids, gen);
    for (const [id, b] of group.boxes) placed.set(id, { x: b.x + x, row: b.row });
    x += group.width + B.groupGap;
  }
  const pitch = B.height + B.rowGap;
  const boxes: TreeBox[] = [...placed].map(([id, b]) => ({
    person: people.get(id)!,
    row: b.row,
    x: b.x,
    y: b.row * pitch,
  }));
  const at = new Map(boxes.map((b) => [b.person.id, b]));

  const links: TreeLink[] = [];
  // Families that share a row of parents get their child lines at slightly different
  // heights, so lines from neighbouring families stay apart.
  const perRow = new Map<number, number>();
  for (const f of s.families as Family[]) {
    const partners = f.partners
      .map((id) => at.get(id))
      .filter((b): b is TreeBox => !!b)
      .sort((a, b) => a.x - b.x);
    const kids = f.children.map((id) => at.get(id)).filter((b): b is TreeBox => !!b);
    if (partners.length === 0) continue;
    const y = partners[0].y + B.height / 2;
    let couple: TreeLink["couple"] = null;
    let anchor: TreeLink["anchor"];
    if (partners.length >= 2) {
      const a = partners[0];
      const b = partners[partners.length - 1];
      couple = { x1: a.x + B.width, x2: b.x, y };
      anchor = { x: (a.x + B.width + b.x) / 2, y };
    } else {
      anchor = { x: partners[0].x + B.width / 2, y: partners[0].y + B.height };
    }
    if (!couple && kids.length === 0) continue;
    const row = partners[0].row;
    const n = perRow.get(row) ?? 0;
    perRow.set(row, n + 1);
    const firstKidY = kids.length ? Math.min(...kids.map((k) => k.y)) : partners[0].y + pitch;
    const busY = firstKidY - B.rowGap / 2 + ((n % 3) - 1) * 8;
    links.push({
      familyId: f.id,
      couple,
      anchor,
      busY,
      children: kids.map((k) => ({ x: k.x + B.width / 2, y: k.y })),
    });
  }

  const rows = boxes.length ? Math.max(...boxes.map((b) => b.row)) + 1 : 0;
  return {
    width: Math.max(0, x - B.groupGap),
    height: rows ? rows * pitch - B.rowGap : 0,
    rows,
    boxes,
    links,
  };
}
