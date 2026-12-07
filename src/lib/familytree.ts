// Lays out the whole family tree top to bottom: the oldest generation in the top row,
// partners side by side, and each family's children in the row below, under their parents.
// Unconnected families are laid out separately and placed side by side, largest first.
//
// Left to right, each couple's descendants are laid out as a tidy tree (parents centred over
// their children, blocks packed row by row). Where a marriage joins two family trees, the
// partner's family is placed alongside as a guest, and the couple slides toward the middle
// of both sets of parents. Each family's line to its children then gets its own height in
// the gap between rows. Every step takes about linear time, so very large files lay out
// in a second or two.

import type { Family, Person, Snapshot } from "./tree";

export const TREE_BOX = {
  width: 168,
  height: 48,
  /** Space between partners in one couple. */
  partnerGap: 20,
  /** Space between neighbouring couples or single people in a row. */
  gap: 28,
  /** Space between cousins and other neighbours from different families in a row. */
  familyGap: 56,
  /** Space between unconnected groups of people. */
  groupGap: 80,
  /** Vertical space between rows. */
  rowGap: 72,
  /** Vertical space between the joining lines of different families in one gap. */
  laneGap: 10,
  /** Least space between a box and the nearest joining line. */
  lanePad: 24,
  /** Joining lines closer than this end to end are kept at different heights. */
  laneMargin: 16,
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
  /** Each child, with the top centre of their box. */
  children: { id: string; x: number; y: number }[];
}

export interface TreeLayout {
  width: number;
  height: number;
  rows: number;
  boxes: TreeBox[];
  links: TreeLink[];
}

/** Families cut down to the people in the file, and which families each person is in. */
interface Links {
  families: { id: string; partners: string[]; children: string[] }[];
  asPartner: Map<string, number[]>;
  asChild: Map<string, number[]>;
}

function linksOf(s: Snapshot): Links {
  const known = new Set(s.people.map((p) => p.id));
  const asPartner = new Map<string, number[]>(s.people.map((p) => [p.id, []]));
  const asChild = new Map<string, number[]>(s.people.map((p) => [p.id, []]));
  const families = s.families.map((f, i) => {
    // A name listed twice in one family counts once.
    const partners = [...new Set(f.partners)].filter((id) => known.has(id));
    const children = [...new Set(f.children)].filter(
      (id) => known.has(id) && !partners.includes(id),
    );
    for (const id of partners) asPartner.get(id)!.push(i);
    for (const id of children) asChild.get(id)!.push(i);
    return { id: f.id, partners, children };
  });
  return { families, asPartner, asChild };
}

/** Rows (generations) for every person: parents one row above children, partners in one row. */
export function generations(s: Snapshot): Map<string, number> {
  return rowsOf(s, linksOf(s));
}

function rowsOf(s: Snapshot, L: Links): Map<string, number> {
  // Partners share a row, so everyone joined by partnerships is one node.
  const index = new Map(s.people.map((p, i) => [p.id, i]));
  const root = s.people.map((_, i) => i);
  const find = (i: number): number => {
    while (root[i] !== i) i = root[i] = root[root[i]];
    return i;
  };
  for (const f of L.families) {
    for (const id of f.partners.slice(1)) {
      root[find(index.get(id)!)] = find(index.get(f.partners[0])!);
    }
  }
  const node = s.people.map((_, i) => find(i));
  const down: number[][] = s.people.map(() => []);
  for (const f of L.families) {
    if (f.partners.length === 0) continue;
    const from = node[index.get(f.partners[0])!];
    for (const id of f.children) {
      const to = node[index.get(id)!];
      // Someone partnered with their own child is bad data; that link is left out.
      if (to !== from) down[from].push(to);
    }
  }

  // Order the nodes parents first. A link that would make someone their own ancestor
  // (a loop in bad data) is left out.
  const state = new Uint8Array(s.people.length); // 0 new, 1 being visited, 2 done
  const order: number[] = [];
  const keep: number[][] = s.people.map(() => []);
  for (let start = 0; start < s.people.length; start++) {
    if (node[start] !== start || state[start]) continue;
    const stack: [number, number][] = [[start, 0]];
    state[start] = 1;
    while (stack.length) {
      const top = stack[stack.length - 1];
      const [n, i] = top;
      if (i < down[n].length) {
        top[1]++;
        const m = down[n][i];
        if (state[m] === 1) continue;
        keep[n].push(m);
        if (state[m] === 0) {
          state[m] = 1;
          stack.push([m, 0]);
        }
      } else {
        state[n] = 2;
        order.push(n);
        stack.pop();
      }
    }
  }
  order.reverse();

  const rank = new Int32Array(s.people.length);
  const hasParents = new Uint8Array(s.people.length);
  for (const n of order) {
    for (const m of keep[n]) {
      rank[m] = Math.max(rank[m], rank[n] + 1);
      hasParents[m] = 1;
    }
  }
  // People with no recorded parents move down to sit just above their children, so a
  // couple whose child married into a later generation doesn't float at the top.
  for (const n of order) {
    if (hasParents[n] || keep[n].length === 0) continue;
    rank[n] = minOf(keep[n].map((m) => rank[m])) - 1;
  }
  return new Map(s.people.map((p, i) => [p.id, rank[node[i]]]));
}

/** Groups of people joined by any parent, partner or child link, largest first. */
function components(s: Snapshot, L: Links): { ids: string[]; families: number[] }[] {
  const index = new Map(s.people.map((p, i) => [p.id, i]));
  const root = s.people.map((_, i) => i);
  const find = (i: number): number => {
    while (root[i] !== i) i = root[i] = root[root[i]];
    return i;
  };
  for (const f of L.families) {
    const ids = [...f.partners, ...f.children].map((id) => index.get(id)!);
    for (const i of ids.slice(1)) root[find(i)] = find(ids[0]);
  }
  const groups = new Map<number, { ids: string[]; families: number[] }>();
  s.people.forEach((p, i) => {
    const r = find(i);
    if (!groups.has(r)) groups.set(r, { ids: [], families: [] });
    groups.get(r)!.ids.push(p.id);
  });
  L.families.forEach((f, i) => {
    const first = f.partners[0] ?? f.children[0];
    if (first !== undefined) groups.get(find(index.get(first)!))!.families.push(i);
  });
  return [...groups.values()].sort((a, b) => b.ids.length - a.ids.length);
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
  for (let head = 0; head < queue.length; head++) {
    const id = queue[head];
    if (seen.has(id)) continue;
    seen.add(id);
    out.push(id);
    queue.push(...near(id));
  }
  return out;
}

/** Puts each row's units in order, then works out where they go from left to right. */
function layoutGroup(
  ids: string[],
  familyIndexes: number[],
  gen: Map<string, number>,
  L: Links,
  people: Map<string, Person>,
): { boxes: Map<string, { x: number; row: number }>; width: number } {
  const B = TREE_BOX;
  const families = familyIndexes.map((i) => L.families[i]);
  const partners = new Map<string, Set<string>>(ids.map((id) => [id, new Set()]));
  const parents = new Map<string, Set<string>>(ids.map((id) => [id, new Set()]));
  const children = new Map<string, Set<string>>(ids.map((id) => [id, new Set()]));
  for (const f of families) {
    for (const p of f.partners) {
      for (const q of f.partners) if (q !== p) partners.get(p)!.add(q);
      for (const c of f.children) children.get(p)!.add(c);
    }
    for (const c of f.children) for (const p of f.partners) parents.get(c)!.add(p);
  }
  const partnersOf = (id: string) => [...partners.get(id)!];
  const parentsOf = (id: string) => [...parents.get(id)!];
  const childrenOf = (id: string) => [...children.get(id)!];
  const birth = (id: string) => people.get(id)!.birthYear ?? 1e9;

  // Visit order: a walk through the family from the oldest person, used for the first order.
  const top = ids.reduce((a, b) => (gen.get(b)! < gen.get(a)! ? b : a));
  const visit = new Map<string, number>();
  const queue = [top];
  for (let head = 0; head < queue.length; head++) {
    const id = queue[head];
    if (visit.has(id)) continue;
    visit.set(id, visit.size);
    const kids = childrenOf(id).sort((a, b) => birth(a) - birth(b));
    for (const n of [...partnersOf(id), ...kids, ...parentsOf(id)]) {
      if (!visit.has(n)) queue.push(n);
    }
  }

  // Couples: partners in the same row become one unit.
  const unitOf = new Map<string, Unit>();
  const units: Unit[] = [];
  for (const id of [...ids].sort((a, b) => visit.get(a)! - visit.get(b)!)) {
    if (unitOf.has(id)) continue;
    const row = gen.get(id)!;
    const members = new Set<string>();
    const stack = [id];
    while (stack.length) {
      const m = stack.pop()!;
      if (members.has(m)) continue;
      members.add(m);
      for (const p of partners.get(m)!) if (gen.get(p) === row) stack.push(p);
    }
    const list = [...members];
    const unit: Unit = { row, members: orderPartners(list, partnersOf), x: 0, order: 0 };
    for (const m of list) unitOf.set(m, unit);
    units.push(unit);
  }

  const mean = (xs: number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;
  const widthOf = (u: Unit) => u.members.length * B.width + (u.members.length - 1) * B.partnerGap;
  const offset = (u: Unit, id: string) => u.members.indexOf(id) * (B.width + B.partnerGap);
  const visitOf = new Map(units.map((u) => [u, Math.min(...u.members.map((m) => visit.get(m)!))]));

  // Each unit hangs under one parent unit, making a set of trees. A couple whose partners
  // both have parents hangs under the nearer (then the first found) of the two; the line to
  // the other parents is still drawn.
  const treeParent = new Map<Unit, Unit>();
  const viaChild = new Map<Unit, string>();
  const sortKey = new Map<Unit, number[]>();
  for (const u of units) {
    let best: { p: Unit; family: number; child: string } | null = null;
    for (const m of u.members) {
      for (const fi of L.asChild.get(m)!) {
        for (const id of L.families[fi].partners) {
          const p = unitOf.get(id);
          if (!p || p.row >= u.row) continue;
          if (
            !best ||
            p.row > best.p.row ||
            (p.row === best.p.row && visitOf.get(p)! < visitOf.get(best.p)!)
          ) {
            best = { p, family: fi, child: m };
          }
        }
      }
    }
    if (!best) continue;
    const { p, family, child } = best;
    treeParent.set(u, p);
    viaChild.set(u, child);
    // Children of the left partnership first, then by birth year.
    const famPlace = mean(
      L.families[family].partners.filter((id) => unitOf.get(id) === p).map((id) => offset(p, id)),
    );
    sortKey.set(u, [famPlace, birth(child), visitOf.get(u)!]);
  }
  const kidsOf = new Map<Unit, Unit[]>();
  for (const [u, p] of treeParent) {
    if (!kidsOf.has(p)) kidsOf.set(p, []);
    kidsOf.get(p)!.push(u);
  }
  const rootOf = new Map<Unit, Unit>();
  for (const u of [...units].sort((a, b) => a.row - b.row)) {
    const p = treeParent.get(u);
    rootOf.set(u, p ? rootOf.get(p)! : u);
  }

  // Joining the trees. A couple whose partners come from two trees hangs in one of them;
  // the other tree (say, the wife's family) is placed right beside that couple's parents
  // as a guest, so the line to her parents stays short. Its branch leading to her parents
  // goes on its left edge, and the branch leading to the couple goes on the right edge of
  // the host's block, so the two meet.
  const crossLinks = new Map<Unit, { host: Unit; guest: Unit; via: Unit }[]>();
  for (const x of units) {
    const p1 = treeParent.get(x);
    if (!p1) continue;
    for (const m of x.members) {
      for (const fi of L.asChild.get(m)!) {
        for (const id of L.families[fi].partners) {
          const y = unitOf.get(id);
          if (!y || y.row >= x.row || rootOf.get(y) === rootOf.get(p1)) continue;
          const a = rootOf.get(p1)!;
          const b = rootOf.get(y)!;
          if (!crossLinks.has(a)) crossLinks.set(a, []);
          if (!crossLinks.has(b)) crossLinks.set(b, []);
          crossLinks.get(a)!.push({ host: p1, guest: y, via: x });
          crossLinks.get(b)!.push({ host: y, guest: p1, via: x });
        }
      }
    }
  }
  /** Where each unit is placed from: its parent unit, or for a guest tree, its host. */
  const placeParent = new Map<Unit, Unit | null>();
  const guestsAfter = new Map<Unit, Unit[]>();
  const guestRow = new Map<Unit, number>();
  /** For a partner in a couple that a guest tree was placed by: the families of both
   * sets of parents, which are near each other. */
  const nearGuest = new Map<string, Set<number>>();
  const topLevel: Unit[] = [];
  const side = new Map<Unit, number>(); // -1 leftmost among brothers and sisters, 1 rightmost
  // Where the two wishes clash, a couple goes on the side of the partner's parents, so it
  // sits between both sets of parents.
  const lean = (from: Unit, to: Unit | undefined, way: number) => {
    for (let u: Unit | undefined = from; u && u !== to; u = treeParent.get(u)) {
      if (way > 0 || !side.has(u)) side.set(u, way);
    }
  };
  for (const [u, p] of treeParent) placeParent.set(u, p);
  const roots = units
    .filter((u) => !treeParent.has(u))
    .sort((a, b) => visitOf.get(a)! - visitOf.get(b)!);
  const placed = new Set<Unit>();
  for (const first of roots) {
    if (placed.has(first)) continue;
    placed.add(first);
    topLevel.push(first);
    placeParent.set(first, null);
    const queue = [first];
    for (let head = 0; head < queue.length; head++) {
      for (const { host, guest, via } of crossLinks.get(queue[head]) ?? []) {
        const root = rootOf.get(guest)!;
        if (placed.has(root)) continue;
        placed.add(root);
        queue.push(root);
        // Hang the guest tree beside the host's branch, under the nearest unit above the
        // guest tree's top row.
        let branch = host;
        let over = placeParent.get(host) ?? null;
        while (over && over.row >= root.row) {
          branch = over;
          over = placeParent.get(over) ?? null;
        }
        placeParent.set(root, over);
        if (!guestsAfter.has(branch)) guestsAfter.set(branch, []);
        guestsAfter.get(branch)!.push(root);
        guestRow.set(root, via.row);
        for (const m of via.members) {
          for (const fi of L.asChild.get(m)!) {
            const ps = L.families[fi].partners.map((id) => unitOf.get(id));
            if (ps.includes(guest) || ps.includes(host)) {
              (nearGuest.get(m) ?? nearGuest.set(m, new Set()).get(m)!).add(fi);
            }
          }
        }
        lean(via, branch, 1);
        lean(guest, undefined, -1);
      }
    }
  }
  const byKey = (a: Unit, b: Unit) => {
    const ka = sortKey.get(a)!;
    const kb = sortKey.get(b)!;
    return (
      ka[0] - kb[0] || (side.get(a) ?? 0) - (side.get(b) ?? 0) || ka[1] - kb[1] || ka[2] - kb[2]
    );
  };
  // The blocks packed under each unit: its children, each followed by any guest trees
  // hung beside it (and their own guests), the one joining nearest the top first.
  const blocksOf = (u: Unit | null): Unit[] => {
    const out: Unit[] = [];
    const add = (k: Unit) => {
      out.push(k);
      const guests = (guestsAfter.get(k) ?? []).filter((g) => (placeParent.get(g) ?? null) === u);
      guests.sort((a, b) => guestRow.get(a)! - guestRow.get(b)!).forEach(add);
    };
    (u ? [...(kidsOf.get(u) ?? [])].sort(byKey) : topLevel).forEach(add);
    return out;
  };

  // Tidy-tree layout. Each unit's descendants form a block whose outline is kept row by
  // row; brothers' and sisters' blocks are pushed together as far as their outlines allow,
  // and the parents are centred over their children. Blocks from different families are
  // kept a little further apart than brothers and sisters.
  const rel = new Map<Unit, number>();
  /** The blocks placed under each unit. */
  const placed2 = new Map<Unit, Unit[]>();
  const pack = (blocks: Unit[], shapes: Shape[], top: number) => {
    const acc: Shape = {
      row0: shapes[0].row0,
      left: [...shapes[0].left],
      right: [...shapes[0].right],
    };
    const pos = [0];
    for (let k = 1; k < shapes.length; k++) {
      const b = shapes[k];
      // Brothers and sisters sit closer together than anyone else.
      const siblings =
        treeParent.get(blocks[k]) === treeParent.get(blocks[k - 1]) && treeParent.has(blocks[k]);
      let dx = -Infinity;
      for (let i = 0; i < b.left.length; i++) {
        const row = b.row0 + i;
        const j = row - acc.row0;
        if (
          j < 0 ||
          j >= acc.right.length ||
          acc.right[j] === -Infinity ||
          b.left[i] === Infinity
        ) {
          continue;
        }
        const gap = siblings && row === top ? B.gap : B.familyGap;
        dx = Math.max(dx, acc.right[j] + gap - b.left[i]);
      }
      if (dx === -Infinity) dx = pos[k - 1];
      pos.push(dx);
      mergeShape(acc, b, dx);
    }
    return { acc, pos };
  };
  const shape = (u: Unit): Shape => {
    const W = widthOf(u);
    const blocks = blocksOf(u);
    placed2.set(u, blocks);
    if (blocks.length === 0) return { row0: u.row, left: [0], right: [W] };
    const top = minOf(blocks.map((k) => k.row));
    const { acc, pos } = pack(blocks, blocks.map(shape), top);
    // Centre the parents over their own children; guest trees don't count.
    const centres = blocks
      .map((k, i) =>
        treeParent.get(k) === u ? pos[i] + offset(k, viaChild.get(k)!) + B.width / 2 : null,
      )
      .filter((c): c is number => c !== null);
    const ux = centres.length ? (minOf(centres) + maxOf(centres)) / 2 - W / 2 : 0;
    blocks.forEach((k, i) => rel.set(k, pos[i] - ux));
    const out: Shape = { row0: u.row, left: [0], right: [W] };
    mergeShape(out, acc, -ux);
    return out;
  };

  const tops = blocksOf(null);
  const { pos } = pack(tops, tops.map(shape), -1);
  tops.forEach((r, i) => (r.x = pos[i]));
  for (const u of [...units].sort((a, b) => a.row - b.row)) {
    const p = placeParent.get(u);
    if (p) u.x = p.x + rel.get(u)!;
  }

  // Polish. A couple whose partners come from two trees hangs under one set of parents
  // only. Slide the couple, with everything placed under it, toward the middle of both
  // sets of parents, as far as the free space beside it in every row allows. Nothing else
  // moves, so the rest of the tree stays tidy.
  const byRow: Unit[][] = [];
  for (const u of units) (byRow[u.row] ??= []).push(u);
  for (const r of byRow) if (r) r.sort((a, b) => a.x - b.x).forEach((u, i) => (u.order = i));
  const centre = (id: string) => {
    const u = unitOf.get(id)!;
    return u.x + offset(u, id) + B.width / 2;
  };
  for (const x of [...units].sort((a, b) => a.row - b.row)) {
    const p1 = treeParent.get(x);
    if (!p1 || !x.members.some((m) => nearGuest.has(m))) continue;
    // How far each line from a set of parents is out of true.
    const pulls: number[] = [];
    for (const m of x.members) {
      for (const fi of L.asChild.get(m)!) {
        const ps = L.families[fi].partners.filter((id) => gen.get(id)! < x.row);
        if (ps.length === 0) continue;
        const near = ps.some((id) => unitOf.get(id) === p1) || !!nearGuest.get(m)?.has(fi);
        if (near) pulls.push(mean(ps.map(centre)) - centre(m));
      }
    }
    if (pulls.length < 2) continue;
    const want = mean(pulls);
    if (Math.abs(want) < 1) continue;
    // Everything placed under the couple moves with it.
    const block: Unit[] = [];
    const stack = [x];
    while (stack.length) {
      const u = stack.pop()!;
      block.push(u);
      stack.push(...(placed2.get(u) ?? []));
    }
    const rows = new Map<number, Unit[]>();
    for (const u of block) (rows.get(u.row) ?? rows.set(u.row, []).get(u.row)!).push(u);
    let left = Infinity;
    let right = Infinity;
    for (const [row, us] of rows) {
      const r = byRow[row];
      const lo = minOf(us.map((u) => u.order));
      const hi = maxOf(us.map((u) => u.order));
      if (hi - lo + 1 !== us.length) {
        left = right = 0; // Not one run of the row; leave it be.
        break;
      }
      if (lo > 0) left = Math.min(left, r[lo].x - (r[lo - 1].x + widthOf(r[lo - 1])) - B.familyGap);
      if (hi < r.length - 1)
        right = Math.min(right, r[hi + 1].x - (r[hi].x + widthOf(r[hi])) - B.familyGap);
    }
    const shift = Math.max(-Math.max(0, left), Math.min(Math.max(0, right), want));
    for (const u of block) u.x += shift;
  }

  let minX = Infinity;
  let maxX = -Infinity;
  for (const u of units) {
    minX = Math.min(minX, u.x);
    maxX = Math.max(maxX, u.x + widthOf(u));
  }
  const boxes = new Map<string, { x: number; row: number }>();
  for (const u of units) {
    for (const m of u.members) boxes.set(m, { x: u.x - minX + offset(u, m), row: u.row });
  }
  return { boxes, width: maxX - minX };
}
/** The outline of a block of rows: the left and right edge of each row, from row0 down. */
interface Shape {
  row0: number;
  left: number[];
  right: number[];
}

/** Adds shape b, moved right by dx, to shape a. */
function mergeShape(a: Shape, b: Shape, dx: number) {
  const start = Math.min(a.row0, b.row0);
  if (start < a.row0) {
    const pad = a.row0 - start;
    a.left.unshift(...new Array(pad).fill(Infinity));
    a.right.unshift(...new Array(pad).fill(-Infinity));
    a.row0 = start;
  }
  for (let i = 0; i < b.left.length; i++) {
    const j = b.row0 + i - a.row0;
    while (a.left.length <= j) {
      a.left.push(Infinity);
      a.right.push(-Infinity);
    }
    a.left[j] = Math.min(a.left[j], b.left[i] + dx);
    a.right[j] = Math.max(a.right[j], b.right[i] + dx);
  }
}

/** A family's child lines, before the rows have heights. */
interface Route {
  familyId: string;
  partners: { x: number; row: number }[];
  kids: { id: string; x: number; row: number }[];
  /** The gap (counted by the row above it) that the joining line runs through. */
  gap: number;
  anchorX: number;
  /** The children's centres, left to right. */
  kidXs: number[];
  lo: number;
  hi: number;
  lane: number;
  /** How many heights this line's cluster of overlapping lines uses. */
  lanes: number;
}

/**
 * Gives each family's joining line its own height in the gap between two rows, so lines
 * from neighbouring families never run along each other. Where two lines overlap, the one
 * that crosses fewer of the other's lines goes on top. Returns how many heights each gap needs.
 */
function assignLanes(routes: Route[]): Map<number, number> {
  const B = TREE_BOX;
  const lanes = new Map<number, number>();
  const byGap = new Map<number, Route[]>();
  for (const r of routes) {
    if (r.kids.length === 0) continue;
    if (!byGap.has(r.gap)) byGap.set(r.gap, []);
    byGap.get(r.gap)!.push(r);
  }
  // Lines this close end to end would read as one line, so they count as overlapping.
  const overlaps = (a: Route, b: Route) => a.lo < b.hi + B.laneMargin && b.lo < a.hi + B.laneMargin;
  // How many of xs (sorted) lie strictly inside r's line.
  const within = (xs: number[], r: Route) => below(xs, r.hi - 0.5) - below(xs, r.lo + 0.5, true);
  // Crossings made by putting a above b: a's child lines drop through b's line, and b's
  // line from its parents drops through a's.
  const cost = (a: Route, b: Route) => within(a.kidXs, b) + within([b.anchorX], a);

  for (const [gap, rs] of byGap) {
    rs.sort((a, b) => a.lo - b.lo || a.hi - b.hi);
    // Overlapping pairs, found by sweeping from left to right. near[i] lists the lines that
    // overlap line i; under[i] the lines that should sit below it.
    const near: number[][] = rs.map(() => []);
    const under: number[][] = rs.map(() => []);
    const waiting = new Int32Array(rs.length); // lines that should sit above, not yet placed
    let open: number[] = [];
    for (let j = 0; j < rs.length; j++) {
      open = open.filter((i) => rs[i].hi + B.laneMargin > rs[j].lo);
      for (const i of open) {
        if (!overlaps(rs[i], rs[j])) continue;
        near[i].push(j);
        near[j].push(i);
        const [top, low] = cost(rs[j], rs[i]) < cost(rs[i], rs[j]) ? [j, i] : [i, j];
        under[top].push(low);
        waiting[low]++;
      }
      open.push(j);
    }
    // Place lines top down, each just below the overlapping lines already placed, leftmost
    // first among those that are free to go.
    const ready = new MinHeap();
    rs.forEach((_, i) => waiting[i] === 0 && ready.push(i));
    const done = new Uint8Array(rs.length);
    let count = 0;
    let fallback = 0;
    for (let placed = 0; placed < rs.length; placed++) {
      let i = ready.pop();
      while (i !== undefined && done[i]) i = ready.pop();
      if (i === undefined) {
        // The wishes go round in a circle: take the leftmost line left to break it.
        while (done[fallback]) fallback++;
        i = fallback;
      }
      done[i] = 1;
      let lane = 0;
      for (const k of near[i]) if (done[k] && k !== i) lane = Math.max(lane, rs[k].lane + 1);
      rs[i].lane = lane;
      count = Math.max(count, lane + 1);
      for (const k of under[i]) if (--waiting[k] === 0 && !done[k]) ready.push(k);
    }
    lanes.set(gap, count);
    // Lines that overlap, directly or through others, form a cluster that is centred in the
    // gap on its own, so a family whose line overlaps no other keeps it halfway down.
    for (let i = 0; i < rs.length;) {
      let end = rs[i].hi;
      let j = i + 1;
      while (j < rs.length && rs[j].lo < end + B.laneMargin) end = Math.max(end, rs[j++].hi);
      const cluster = rs.slice(i, j);
      const n = maxOf(cluster.map((r) => r.lane)) + 1;
      for (const r of cluster) r.lanes = n;
      i = j;
    }
  }
  return lanes;
}

export function layoutFamilyTree(s: Snapshot): TreeLayout {
  const B = TREE_BOX;
  const L = linksOf(s);
  const gen = rowsOf(s, L);
  const people = new Map(s.people.map((p) => [p.id, p]));
  const placed = new Map<string, { x: number; row: number }>();
  let x = 0;
  for (const { ids, families } of components(s, L)) {
    const group = layoutGroup(ids, families, gen, L, people);
    for (const [id, b] of group.boxes) placed.set(id, { x: b.x + x, row: b.row });
    x += group.width + B.groupGap;
  }

  const routes: Route[] = [];
  for (const f of s.families as Family[]) {
    const partners = f.partners
      .map((id) => placed.get(id))
      .filter((b) => !!b)
      .sort((a, b) => a.x - b.x);
    const kids = f.children
      .filter((id) => placed.has(id))
      .map((id) => ({ id, x: placed.get(id)!.x + B.width / 2, row: placed.get(id)!.row }));
    if (partners.length === 0) continue;
    if (partners.length < 2 && kids.length === 0) continue;
    const anchorX =
      partners.length >= 2
        ? (partners[0].x + B.width + partners[partners.length - 1].x) / 2
        : partners[0].x + B.width / 2;
    const xs = [anchorX, ...kids.map((k) => k.x)];
    const kidRow = kids.length ? Math.min(...kids.map((k) => k.row)) : partners[0].row + 1;
    routes.push({
      familyId: f.id,
      partners,
      kids,
      gap: kidRow - 1,
      anchorX,
      kidXs: kids.map((k) => k.x).sort((a, b) => a - b),
      lo: Math.min(...xs),
      hi: Math.max(...xs),
      lane: 0,
      lanes: 1,
    });
  }
  const lanes = assignLanes(routes);

  // Each gap grows to fit its lines; a row's top is the sum of the rows and gaps above it.
  const rows = placed.size ? maxOf([...placed.values()].map((b) => b.row)) + 1 : 0;
  const gapHeight = (g: number) =>
    Math.max(B.rowGap, 2 * B.lanePad + ((lanes.get(g) ?? 1) - 1) * B.laneGap);
  const top: number[] = [];
  for (let r = 0, y = 0; r < rows; r++) {
    top.push(y);
    y += B.height + gapHeight(r);
  }
  const boxes: TreeBox[] = [...placed].map(([id, b]) => ({
    person: people.get(id)!,
    row: b.row,
    x: b.x,
    y: top[b.row],
  }));

  const links: TreeLink[] = routes.map((r) => {
    const p = r.partners;
    const y = top[p[0].row];
    const couple =
      p.length >= 2 ? { x1: p[0].x + B.width, x2: p[p.length - 1].x, y: y + B.height / 2 } : null;
    const anchor = { x: r.anchorX, y: couple ? couple.y : y + B.height };
    // A cluster's lines sit together in the middle of the gap, top lane first.
    const n = r.lanes;
    const gapTop = (top[r.gap] ?? y) + B.height;
    const busY = gapTop + (gapHeight(r.gap) - (n - 1) * B.laneGap) / 2 + r.lane * B.laneGap;
    return {
      familyId: r.familyId,
      couple,
      anchor,
      busY,
      children: r.kids.map((k) => ({ id: k.id, x: k.x, y: top[k.row] })),
    };
  });

  return {
    width: Math.max(0, x - B.groupGap),
    height: rows ? top[rows - 1] + B.height : 0,
    rows,
    boxes,
    links,
  };
}

/** How many of the sorted xs are below x (or at most x, with orEqual). */
function below(xs: number[], x: number, orEqual = false): number {
  let lo = 0;
  let hi = xs.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (xs[mid] < x || (orEqual && xs[mid] === x)) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** A small binary heap of numbers, smallest first. */
class MinHeap {
  private items: number[] = [];
  push(n: number) {
    const a = this.items;
    a.push(n);
    for (let i = a.length - 1; i > 0;) {
      const p = (i - 1) >> 1;
      if (a[p] <= a[i]) break;
      [a[p], a[i]] = [a[i], a[p]];
      i = p;
    }
  }
  pop(): number | undefined {
    const a = this.items;
    if (a.length === 0) return undefined;
    const top = a[0];
    const last = a.pop()!;
    if (a.length) {
      a[0] = last;
      for (let i = 0; ;) {
        const l = 2 * i + 1;
        const r = l + 1;
        let m = i;
        if (l < a.length && a[l] < a[m]) m = l;
        if (r < a.length && a[r] < a[m]) m = r;
        if (m === i) break;
        [a[m], a[i]] = [a[i], a[m]];
        i = m;
      }
    }
    return top;
  }
}

// Loops rather than Math.max(...xs), which fails on very long lists.
function maxOf(xs: number[]): number {
  let m = -Infinity;
  for (const x of xs) if (x > m) m = x;
  return m;
}

function minOf(xs: number[]): number {
  let m = Infinity;
  for (const x of xs) if (x < m) m = x;
  return m;
}
