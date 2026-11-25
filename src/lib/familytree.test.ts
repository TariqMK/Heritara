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
  for (const f of families) {
    for (const id of f.partners) people.find((p) => p.id === id)!.partnerFamilies.push(f.id);
    for (const id of f.children) people.find((p) => p.id === id)!.parentFamilies.push(f.id);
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

  it("lays out an empty tree", () => {
    const empty = layoutFamilyTree(snap([], []));
    expect(empty.boxes).toHaveLength(0);
    expect(empty.width).toBe(0);
  });
});
