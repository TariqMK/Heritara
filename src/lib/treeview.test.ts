// Tests drawing only the visible part of the Family Tree, and the lines up through a
// person's ancestors.

import { describe, expect, it } from "vitest";
import { TREE_BOX as B, layoutFamilyTree } from "./familytree";
import { sample } from "./familytree.test";
import { ancestryLines, boxesIn, indexLayout, linksIn, type Rect } from "./treeview";

const s = sample();
const layout = layoutFamilyTree(s);
const index = indexLayout(layout);
const box = (id: string) => layout.boxes.find((b) => b.person.id === id)!;

describe("boxesIn", () => {
  it("finds exactly the boxes that overlap a rectangle", () => {
    const rects: Rect[] = [
      { x: 0, y: 0, width: layout.width, height: layout.height },
      { x: box("Rose").x + 10, y: box("Rose").y + 10, width: 1, height: 1 },
      { x: -500, y: -500, width: 100, height: 100 },
      { x: layout.width / 3, y: 0, width: layout.width / 3, height: layout.height / 2 },
    ];
    for (const r of rects) {
      const want = layout.boxes.filter(
        (b) =>
          b.x <= r.x + r.width &&
          b.x + B.width >= r.x &&
          b.y <= r.y + r.height &&
          b.y + B.height >= r.y,
      );
      const got = boxesIn(index, r);
      expect(new Set(got.map((b) => b.person.id))).toEqual(new Set(want.map((b) => b.person.id)));
    }
  });
});

describe("linksIn", () => {
  it("finds every line in view and none far away", () => {
    const all = { x: 0, y: 0, width: layout.width, height: layout.height };
    expect(linksIn(index, all)).toHaveLength(layout.links.length);
    expect(linksIn(index, { x: -1000, y: -1000, width: 10, height: 10 })).toHaveLength(0);
  });

  it("includes a line that only passes through the view", () => {
    const f2 = layout.links.find((l) => l.familyId === "F2")!;
    const xs = f2.children.map((c) => c.x);
    const mid = (Math.min(...xs) + Math.max(...xs)) / 2;
    const seen = linksIn(index, { x: mid - 1, y: f2.busY - 1, width: 2, height: 2 });
    expect(seen.map((l) => l.familyId)).toContain("F2");
  });
});

describe("ancestryLines", () => {
  it("leads from a person up through parents and grandparents", () => {
    // Nell's parents are Frank and Rose (F5); Rose's are Arthur and Edith (F2); Arthur's
    // are William and Mary (F1). Each family gives a drop line and a marriage line.
    const lines = ancestryLines(s, index, "Nell");
    expect(lines).toHaveLength(6);
    const rose = box("Rose");
    expect(
      lines.some((d) => d.endsWith(`V${rose.y}`) && d.includes(`H${rose.x + B.width / 2}`)),
    ).toBe(true);
  });

  it("has nothing for someone with no recorded parents", () => {
    expect(ancestryLines(s, index, "William")).toHaveLength(0);
    expect(ancestryLines(s, index, "nobody")).toHaveLength(0);
  });
});
