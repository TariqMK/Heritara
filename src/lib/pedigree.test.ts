// Tests the pedigree: parent order, missing parents, repeated ancestors, "more" markers and layout.

import { describe, expect, it } from "vitest";
import { BOX, buildPedigree, layoutPedigree, parentsOf } from "./pedigree";
import type { Family, Person, Sex, Snapshot } from "./tree";

function person(id: string, sex: Sex | null, parentFamilies: string[] = []): Person {
  return {
    id,
    given: id,
    surname: "",
    sex,
    birth: null,
    death: null,
    birthYear: null,
    deathYear: null,
    parentFamilies,
    partnerFamilies: [],
  };
}

function snap(people: Person[], families: Family[]): Snapshot {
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

// Rose's parents are Arthur and Edith; Arthur's parents are William and Mary.
// Edith has a mother only. Mary's father is known (one generation beyond 3).
const tree = snap(
  [
    person("Rose", "F", ["F1"]),
    person("Arthur", "M", ["F2"]),
    person("Edith", "F", ["F3"]),
    person("William", "M"),
    person("Mary", "F", ["F4"]),
    person("Ann", "F"),
    person("George", "M"),
  ],
  [
    fam("F1", ["Edith", "Arthur"], ["Rose"]),
    fam("F2", ["William", "Mary"], ["Arthur"]),
    fam("F3", ["Ann"], ["Edith"]),
    fam("F4", ["George"], ["Mary"]),
  ],
);

describe("parentsOf", () => {
  it("puts the father first whatever the file order", () => {
    const { father, mother } = parentsOf(tree, tree.people[0]);
    expect([father?.id, mother?.id]).toEqual(["Arthur", "Edith"]);
  });

  it("fills free places in order when sex is unknown or the same", () => {
    const s = snap(
      [person("Kid", null, ["F1"]), person("A", "F"), person("B", "F")],
      [fam("F1", ["A", "B"], ["Kid"])],
    );
    const { father, mother } = parentsOf(s, s.people[0]);
    expect([father?.id, mother?.id]).toEqual(["B", "A"]);
  });
});

describe("buildPedigree", () => {
  it("fills slots by Ahnentafel number", () => {
    const p = buildPedigree(tree, "Rose", 3);
    expect(p.slots.map((s) => s.person?.id ?? null)).toEqual([
      "Rose",
      "Arthur",
      "Edith",
      "William",
      "Mary",
      null,
      "Ann",
    ]);
  });

  it("offers Add Parent only where the child is known", () => {
    const p = buildPedigree(tree, "Rose", 4);
    expect(p.slots[5].childOf?.id).toBe("Edith"); // Edith's father is missing
    expect(p.slots[5].role).toBe("father");
    // Slots above William (who has no parents) offer to add his parents...
    expect(p.slots[7].childOf?.id).toBe("William");
    // ...but nothing is offered above an empty slot.
    expect(p.slots[11].childOf).toBeNull();
    expect(p.slots[11].person).toBeNull();
  });

  it("marks people whose parents go beyond the last generation", () => {
    const p = buildPedigree(tree, "Rose", 3);
    expect(p.slots.find((s) => s.person?.id === "Mary")?.hasMore).toBe(true);
    expect(p.slots.find((s) => s.person?.id === "William")?.hasMore).toBe(false);
  });

  it("draws a repeated ancestor once and does not repeat their ancestors", () => {
    // Cousins marry: Gran is the mother of both Dad's and Mum's parent.
    const s = snap(
      [
        person("Kid", null, ["F1"]),
        person("Dad", "M", ["F2"]),
        person("Mum", "F", ["F3"]),
        person("Gramps", "M", ["F4"]),
        person("Nan", "F", ["F4"]),
        person("Gran", "F"),
      ],
      [
        fam("F1", ["Dad", "Mum"], ["Kid"]),
        fam("F2", ["Gramps"], ["Dad"]),
        fam("F3", ["Nan"], ["Mum"]),
        fam("F4", ["Gran"], ["Gramps", "Nan"]),
      ],
    );
    const p = buildPedigree(s, "Kid", 4);
    const grans = p.slots.filter((x) => x.person?.id === "Gran");
    expect(grans.map((g) => g.repeatOf)).toEqual([null, grans[0].number]);
  });

  it("copes with an unknown focus person", () => {
    expect(buildPedigree(tree, "Nobody", 3).slots[0].person).toBeNull();
  });
});

describe("layoutPedigree", () => {
  it("centres each parent pair on its child and sizes the chart", () => {
    const layout = layoutPedigree(buildPedigree(tree, "Rose", 3));
    const at = (id: string) => layout.boxes.find((b) => b.person?.id === id)!;
    const mid = (id: string) => at(id).y + BOX.height / 2;
    expect(mid("Rose")).toBe((mid("Arthur") + mid("Edith")) / 2);
    expect(at("Arthur").x).toBe(BOX.width + BOX.gap);
    expect(layout.height).toBe(4 * BOX.pitch);
    expect(layout.width).toBe(3 * BOX.width + 2 * BOX.gap);
  });

  it("leaves out slots above unknown people", () => {
    const layout = layoutPedigree(buildPedigree(tree, "Rose", 4));
    expect(layout.boxes.every((b) => b.person || b.childOf || b.number === 1)).toBe(true);
    expect(layout.lines.every((l) => l.to.person || l.to.childOf)).toBe(true);
  });
});
