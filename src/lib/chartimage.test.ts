// Tests the chart images: which boxes and lines go in, text shortening, cropping, themes,
// escaping and the PNG size limits.

import { describe, expect, it } from "vitest";
import { clampArea, fit, pedigreeImage, pngScale, toSvg, treeImage } from "./chartimage";
import { layoutFamilyTree } from "./familytree";
import { person, snap } from "./familytree.test";
import { buildPedigree, layoutPedigree } from "./pedigree";

/** About 7 px a character, close enough to test shortening. */
const measure = (text: string) => text.length * 7;

function family() {
  const people = [person("Dad", "M", 1900), person("Mum", "F", 1902), person("Kid", "F", 1930)];
  return snap(people, [{ id: "F1", partners: ["Dad", "Mum"], children: ["Kid"], marriage: null }]);
}

describe("treeImage", () => {
  it("has a box per person and padding around the layout", () => {
    const layout = layoutFamilyTree(family());
    const chart = treeImage(layout);
    expect(chart.boxes.map((b) => b.name).sort()).toEqual(["Dad", "Kid", "Mum"]);
    expect(chart.width).toBe(layout.width + 64);
    expect(chart.height).toBe(layout.height + 64);
    const first = layout.boxes[0];
    const box = chart.boxes.find((b) => b.name === first.person.given)!;
    expect([box.x, box.y]).toEqual([first.x + 32, first.y + 32]);
  });

  it("moves the lines by the padding as well", () => {
    const layout = layoutFamilyTree(family());
    const chart = treeImage(layout);
    const couple = layout.links[0].couple!;
    expect(chart.lines[0]).toEqual({
      d: `M${couple.x1 + 32} ${couple.y + 32} H${couple.x2 + 32}`,
      strong: true,
    });
  });
});

describe("pedigreeImage", () => {
  it("leaves out empty Add Father / Add Mother slots and their lines", () => {
    const s = family();
    const layout = layoutPedigree(buildPedigree(s, "Dad", 3));
    expect(layout.boxes.some((b) => !b.person)).toBe(true);
    const chart = pedigreeImage(layout);
    expect(chart.boxes.map((b) => b.name)).toEqual(["Dad"]);
    expect(chart.lines).toEqual([]);
  });

  it("highlights the focus person only", () => {
    const chart = pedigreeImage(layoutPedigree(buildPedigree(family(), "Kid", 3)));
    expect(chart.boxes.filter((b) => b.highlight).map((b) => b.name)).toEqual(["Kid"]);
    expect(chart.lines).toHaveLength(2);
  });
});

describe("fit", () => {
  it("keeps text that fits and shortens text that doesn't", () => {
    expect(fit("Short", 100, "", measure)).toBe("Short");
    const out = fit("Bartholomew Featherstonehaugh", 100, "", measure);
    expect(out.endsWith("…")).toBe(true);
    expect(measure(out)).toBeLessThanOrEqual(100);
    expect(measure(fit("Bartholomew Featherstonehaugh", 107, "", measure))).toBeGreaterThan(93);
  });
});

describe("toSvg", () => {
  it("draws every name in the chosen theme", () => {
    const chart = treeImage(layoutFamilyTree(family()));
    const light = toSvg(chart, "light", measure);
    const dark = toSvg(chart, "dark", measure);
    for (const n of ["Dad", "Mum", "Kid"]) expect(light).toContain(`>${n}</text>`);
    expect(light).toContain('fill="#f7f7f8"');
    expect(dark).toContain('fill="#111113"');
    expect(light).toMatch(/^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" width="\d+"/);
  });

  it("escapes names", () => {
    const s = family();
    s.people[0].given = 'Tom <"&"> Jones';
    const svg = toSvg(treeImage(layoutFamilyTree(s)), "light", measure);
    expect(svg).toContain("Tom &lt;&quot;&amp;&quot;&gt; Jones");
    expect(svg).not.toContain('<"&">');
  });

  it("crops to an area and leaves out boxes outside it", () => {
    const chart = treeImage(layoutFamilyTree(family()));
    const kid = chart.boxes.find((b) => b.name === "Kid")!;
    const area = { x: kid.x - 4, y: kid.y - 4, width: kid.width + 8, height: kid.height + 8 };
    const svg = toSvg(chart, "light", measure, area);
    expect(svg).toContain(`viewBox="${area.x} ${area.y} ${area.width} ${area.height}"`);
    expect(svg).toContain(">Kid</text>");
    expect(svg).not.toContain(">Dad</text>");
  });
});

describe("clampArea and pngScale", () => {
  const chart = { width: 1000, height: 500, boxes: [], lines: [] };

  it("keeps the area inside the chart", () => {
    expect(clampArea(chart)).toEqual({ x: 0, y: 0, width: 1000, height: 500 });
    expect(clampArea(chart, { x: -50, y: 400, width: 2000, height: 300 })).toEqual({
      x: 0,
      y: 400,
      width: 1000,
      height: 100,
    });
  });

  it("uses 2x, and less for charts past the canvas limits", () => {
    expect(pngScale({ x: 0, y: 0, width: 1000, height: 500 })).toBe(2);
    expect(pngScale({ x: 0, y: 0, width: 20000, height: 400 })).toBeCloseTo(0.8);
    const big = { x: 0, y: 0, width: 12000, height: 12000 };
    const s = pngScale(big);
    expect(big.width * s * big.height * s).toBeLessThanOrEqual(100_000_000 + 1);
  });
});
