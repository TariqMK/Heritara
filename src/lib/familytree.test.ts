// Tests the whole-tree layout: rows by generation, partners side by side, children under
// their parents, no overlapping boxes, and unconnected people kept apart.

import { describe, expect, it } from "vitest";
import { TREE_BOX, generations, layoutFamilyTree } from "./familytree";
import type { Family, Person, Sex, Snapshot } from "./tree";

export function person(id: string, sex: Sex | null, birthYear: number | null = null): Person {
  return {
    id,
    given: id,
    surname: "",
    sex,
    birth: null,
    death: null,
    birthYear,
    deathYear: null,
    parentFamilies: [],
    partnerFamilies: [],
  };
}

/** Builds a snapshot and fills in each person's family links from the families. */
export function snap(people: Person[], families: Family[]): Snapshot {
  const byId = new Map(people.map((p) => [p.id, p]));
  for (const f of families) {
    for (const id of f.partners) byId.get(id)!.partnerFamilies.push(f.id);
    for (const id of f.children) byId.get(id)!.parentFamilies.push(f.id);
  }
  return {
    open: true,
    fileName: null,
    path: null,
    dirty: false,
    undoLabel: null,
    redoLabel: null,
    notice: null,
    people,
    families,
  };
}

const fam = (id: string, partners: string[], children: string[]): Family => ({
  id,
  partners,
  children,
  marriage: null,
});

// Made-up family. William and Mary have Arthur and Jane. Arthur marries Edith, whose
// parents are not recorded; they have Rose, Tom and Lily. Jane marries Henry and has Sam.
// Sam marries Rose's daughter Nell's generation through Kate (parents unknown).
// Rose has Nell with Frank. Arthur later marries Grace and has Ivy. Otto is on his own.
export function sample(): Snapshot {
  return snap(
    [
      person("William", "M", 1850),
      person("Mary", "F", 1852),
      person("Arthur", "M", 1875),
      person("Jane", "F", 1878),
      person("Edith", "F", 1877),
      person("Henry", "M", 1876),
      person("Grace", "F", 1885),
      person("Rose", "F", 1900),
      person("Tom", "M", 1902),
      person("Lily", "F", 1905),
      person("Ivy", "F", 1912),
      person("Sam", "M", 1903),
      person("Kate", "F", 1904),
      person("Frank", "M", 1898),
      person("Nell", "F", 1925),
      person("Ben", "M", 1930),
      person("Otto", null),
    ],
    [
      fam("F1", ["William", "Mary"], ["Arthur", "Jane"]),
      fam("F2", ["Arthur", "Edith"], ["Rose", "Tom", "Lily"]),
      fam("F3", ["Henry", "Jane"], ["Sam"]),
      fam("F4", ["Arthur", "Grace"], ["Ivy"]),
      fam("F5", ["Frank", "Rose"], ["Nell"]),
      fam("F6", ["Sam", "Kate"], ["Ben"]),
    ],
  );
}

describe("generations", () => {
  it("puts ancestors above descendants and partners level", () => {
    const g = generations(sample());
    expect(g.get("William")).toBe(0);
    expect(g.get("Mary")).toBe(0);
    expect(g.get("Arthur")).toBe(1);
    expect(g.get("Edith")).toBe(1);
    expect(g.get("Grace")).toBe(1);
    expect(g.get("Henry")).toBe(1);
    expect(g.get("Rose")).toBe(2);
    expect(g.get("Frank")).toBe(2);
    expect(g.get("Nell")).toBe(3);
    expect(g.get("Ben")).toBe(3);
  });

  it("moves parents without recorded parents down to just above their children", () => {
    // Ann has no parents; her child Joe marries Kim, who is two generations down.
    const s = snap(
      [
        person("Top", "M"),
        person("Mid", "F"),
        person("Kim", "F"),
        person("Ann", "F"),
        person("Joe", "M"),
        person("Kid", null),
      ],
      [
        fam("A", ["Top"], ["Mid"]),
        fam("B", ["Mid"], ["Kim"]),
        fam("C", ["Ann"], ["Joe"]),
        fam("D", ["Joe", "Kim"], ["Kid"]),
      ],
    );
    const g = generations(s);
    expect(g.get("Kim")).toBe(2);
    expect(g.get("Joe")).toBe(2);
    expect(g.get("Ann")).toBe(1);
  });

  it("stops on a loop in bad data", () => {
    const s = snap(
      [person("A", "M"), person("B", "F")],
      [fam("X", ["A"], ["B"]), fam("Y", ["B"], ["A"])],
    );
    expect(() => generations(s)).not.toThrow();
  });
});

describe("layoutFamilyTree", () => {
  const layout = layoutFamilyTree(sample());
  const box = (id: string) => layout.boxes.find((b) => b.person.id === id)!;
  const mid = (id: string) => box(id).x + TREE_BOX.width / 2;

  it("places everyone once", () => {
    expect(layout.boxes).toHaveLength(17);
    expect(new Set(layout.boxes.map((b) => b.person.id)).size).toBe(17);
    expect(layout.rows).toBe(4);
  });

  it("has no overlapping boxes", () => {
    for (const a of layout.boxes) {
      for (const b of layout.boxes) {
        if (a === b || a.row !== b.row) continue;
        expect(Math.abs(a.x - b.x)).toBeGreaterThanOrEqual(TREE_BOX.width);
      }
    }
  });

  it("draws rows top to bottom, oldest first", () => {
    expect(box("William").y).toBeLessThan(box("Arthur").y);
    expect(box("Arthur").y).toBeLessThan(box("Rose").y);
    expect(box("Rose").y).toBeLessThan(box("Nell").y);
  });

  it("keeps partners next to each other", () => {
    const gap = Math.abs(box("William").x - box("Mary").x);
    expect(gap).toBe(TREE_BOX.width + TREE_BOX.partnerGap);
    expect(Math.abs(box("Frank").x - box("Rose").x)).toBe(TREE_BOX.width + TREE_BOX.partnerGap);
  });

  it("puts someone with two partners between them", () => {
    const xs = ["Edith", "Arthur", "Grace"].map((id) => box(id).x);
    const arthur = box("Arthur").x;
    expect(xs.filter((x) => x < arthur)).toHaveLength(1);
    expect(xs.filter((x) => x > arthur)).toHaveLength(1);
  });

  it("orders brothers and sisters by birth year", () => {
    expect(box("Rose").x).toBeLessThan(box("Tom").x);
    expect(box("Tom").x).toBeLessThan(box("Lily").x);
  });

  it("centres an only child under the couple", () => {
    const f = layout.links.find((l) => l.familyId === "F5")!;
    expect(Math.abs(mid("Nell") - f.anchor.x)).toBeLessThan(1);
  });

  it("keeps an unconnected person to the side", () => {
    const others = layout.boxes.filter((b) => b.person.id !== "Otto");
    const right = Math.max(...others.map((b) => b.x + TREE_BOX.width));
    expect(box("Otto").x).toBeGreaterThanOrEqual(right + TREE_BOX.groupGap - 1);
  });

  it("links each family to its children", () => {
    const f2 = layout.links.find((l) => l.familyId === "F2")!;
    expect(f2.children).toHaveLength(3);
    expect(f2.couple).not.toBeNull();
    expect(f2.busY).toBeGreaterThan(box("Arthur").y + TREE_BOX.height);
    expect(f2.busY).toBeLessThan(box("Rose").y);
  });

  it("keeps overlapping family lines at different heights", () => {
    expectLinesApart(layout);
    expectLinesApart(layoutFamilyTree(cousins()));
  });

  it("centres every couple over their children in a large family", () => {
    const big = layoutFamilyTree(descendants(6));
    expect(big.boxes.length).toBeGreaterThan(20000);
    expectNoOverlaps(big);
    for (const l of big.links) {
      if (l.children.length === 0) continue;
      const xs = l.children.map((c) => c.x);
      expect(Math.abs((Math.min(...xs) + Math.max(...xs)) / 2 - l.anchor.x)).toBeLessThan(1);
    }
  });

  it("puts each couple between the husband's and the wife's parents", () => {
    const s = ancestry(6);
    const tree = layoutFamilyTree(s);
    expectNoOverlaps(tree);
    expectLinesApart(tree);
    const at = new Map(tree.boxes.map((b) => [b.person.id, b]));
    const anchorOf = new Map(tree.links.map((l) => [l.familyId, l.anchor.x]));
    let checked = 0;
    for (const f of s.families) {
      const parents = f.partners.map((id) => s.families.find((g) => g.children.includes(id)));
      if (f.partners.length < 2 || parents.some((g) => !g)) continue;
      const [a, b] = parents.map((g) => anchorOf.get(g!.id)!).sort((x, y) => x - y);
      const centre = (at.get(f.partners[0])!.x + at.get(f.partners[1])!.x) / 2 + TREE_BOX.width / 2;
      expect(centre).toBeGreaterThanOrEqual(a);
      expect(centre).toBeLessThanOrEqual(b);
      checked++;
    }
    expect(checked).toBeGreaterThan(20);
  });

  it("lays out an empty tree", () => {
    const empty = layoutFamilyTree(snap([], []));
    expect(empty.boxes).toHaveLength(0);
    expect(empty.width).toBe(0);
  });
});

// Three brothers marry and have four children each, so the children's rows are wide and
// the lines from neighbouring couples overlap.
function cousins(): Snapshot {
  const people = [person("A", "M", 1900), person("B", "F", 1900)];
  const families = [fam("F0", ["A", "B"], ["S0", "S1", "S2"])];
  for (let i = 0; i < 3; i++) {
    people.push(person(`S${i}`, "M", 1925 + i), person(`W${i}`, "F", 1926));
    const kids = [0, 1, 2, 3].map((k) => `K${i}${k}`);
    for (const k of kids) people.push(person(k, null, 1950));
    families.push(fam(`F${i + 1}`, [`S${i}`, `W${i}`], kids));
  }
  return snap(people, families);
}

/** No two joining lines that overlap share a height, and each stays between its rows. */
function expectLinesApart(layout: ReturnType<typeof layoutFamilyTree>) {
  const lines = layout.links
    .filter((l) => l.children.length > 0)
    .map((l) => {
      const xs = [l.anchor.x, ...l.children.map((c) => c.x)];
      return { l, lo: Math.min(...xs), hi: Math.max(...xs) };
    });
  for (const { l } of lines) {
    expect(l.busY).toBeGreaterThan(l.anchor.y);
    expect(l.busY).toBeLessThan(Math.min(...l.children.map((c) => c.y)));
  }
  for (const a of lines) {
    for (const b of lines) {
      if (a === b || a.lo > b.hi || b.lo > a.hi) continue;
      expect(Math.abs(a.l.busY - b.l.busY)).toBeGreaterThanOrEqual(TREE_BOX.laneGap);
    }
  }
}

/** Each row's boxes are at least a box width apart. */
function expectNoOverlaps(layout: ReturnType<typeof layoutFamilyTree>) {
  const rows = new Map<number, number[]>();
  for (const b of layout.boxes) {
    if (!rows.has(b.row)) rows.set(b.row, []);
    rows.get(b.row)!.push(b.x);
  }
  for (const xs of rows.values()) {
    xs.sort((a, b) => a - b);
    for (let i = 1; i < xs.length; i++) {
      expect(xs[i] - xs[i - 1]).toBeGreaterThanOrEqual(TREE_BOX.width);
    }
  }
}

// A couple's descendants over `gens` generations: one to five children per couple, each
// child marrying someone whose parents are not recorded.
function descendants(gens: number): Snapshot {
  const people = [person("A", "M", 1700), person("B", "F", 1700)];
  const families: Family[] = [];
  let couples = [["A", "B"]];
  let n = 0;
  for (let g = 1; g <= gens; g++) {
    const next: string[][] = [];
    for (const pair of couples) {
      const kids: string[] = [];
      for (let k = 0; k <= n % 5 && kids.length < 5; k++) {
        const id = `C${n++}`;
        people.push(person(id, null, 1700 + g * 28 + k));
        kids.push(id);
        if (g < gens) {
          people.push(person(`S${id}`, null, 1700 + g * 28));
          next.push([id, `S${id}`]);
        }
      }
      families.push(fam(`F${families.length}`, pair, kids));
    }
    couples = next;
  }
  return snap(people, families);
}

// Someone's parents, grandparents and so on, `depth` generations back. Every couple also
// has one other child, who has a family of their own.
function ancestry(depth: number): Snapshot {
  const people: Person[] = [person("Me", null, 2000)];
  const families: Family[] = [];
  let n = 0;
  const up = (child: string, year: number, d: number) => {
    if (d === 0) return;
    const [dad, mum, sib, inLaw, nephew] = ["D", "M", "S", "L", "N"].map((p) => `${p}${n}`);
    n++;
    for (const id of [dad, mum, sib, inLaw]) people.push(person(id, null, year - 28));
    people.push(person(nephew, null, year));
    families.push(fam(`F${families.length}`, [dad, mum], [child, sib]));
    families.push(fam(`F${families.length}`, [sib, inLaw], [nephew]));
    up(dad, year - 28, d - 1);
    up(mum, year - 28, d - 1);
  };
  up("Me", 2000, depth);
  return snap(people, families);
}
