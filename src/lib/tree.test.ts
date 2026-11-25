// Tests the tree helpers: names, life spans, sorting, search and working out relatives.

import { describe, expect, it } from "vitest";
import {
  displayName,
  lifeSpan,
  matches,
  partnerIn,
  relativesOf,
  sortPeople,
  splitTypedName,
  treeName,
  type Person,
  type Snapshot,
} from "./tree";

function person(id: string, given: string, surname: string, extra: Partial<Person> = {}): Person {
  return {
    id,
    given,
    surname,
    sex: null,
    birth: null,
    death: null,
    birthYear: null,
    deathYear: null,
    parentFamilies: [],
    partnerFamilies: [],
    ...extra,
  };
}

const snapshot: Snapshot = {
  open: true,
  fileName: "Penrose.ged",
  path: null,
  dirty: false,
  undoLabel: null,
  redoLabel: null,
  notice: null,
  people: [
    person("I1", "Arthur", "Penrose", { partnerFamilies: ["F1"], birthYear: 1890 }),
    person("I2", "Edith", "Clarke", { partnerFamilies: ["F1"] }),
    person("I3", "Rose", "Penrose", { parentFamilies: ["F1"] }),
  ],
  families: [{ id: "F1", partners: ["I1", "I2"], children: ["I3"], marriage: null }],
};

describe("names and years", () => {
  it("shows names and life spans", () => {
    expect(displayName({ given: "Arthur", surname: "Penrose" })).toBe("Arthur Penrose");
    expect(displayName({ given: " ", surname: "" })).toBe("Unnamed person");
    expect(lifeSpan({ birthYear: 1890, deathYear: 1962 })).toBe("1890–1962");
    expect(lifeSpan({ birthYear: 1890, deathYear: null })).toBe("b. 1890");
    expect(lifeSpan({ birthYear: null, deathYear: 1962 })).toBe("d. 1962");
    expect(lifeSpan({ birthYear: null, deathYear: null })).toBe("");
  });

  it("splits typed names on the last word", () => {
    expect(splitTypedName(" Mary  Ann Smith ")).toEqual({ given: "Mary Ann", surname: "Smith" });
    expect(splitTypedName("Cher")).toEqual({ given: "Cher", surname: "" });
    expect(splitTypedName("")).toEqual({ given: "", surname: "" });
  });
});

describe("sorting and search", () => {
  it("sorts by surname, then given name, unnamed last", () => {
    const sorted = sortPeople([
      person("a", "Zed", ""),
      person("b", "Rose", "Penrose"),
      person("c", "Edith", "Clarke"),
      person("d", "Arthur", "Penrose"),
    ]);
    expect(sorted.map((p) => p.id)).toEqual(["c", "d", "b", "a"]);
  });

  it("matches every word, ignoring case and accents", () => {
    const zoe = person("z", "Zoë", "Ó Briain", { birthYear: 1952 });
    expect(matches(zoe, "zoe")).toBe(true);
    expect(matches(zoe, "o bri 1952")).toBe(true);
    expect(matches(zoe, "zoe smith")).toBe(false);
    expect(matches(zoe, "  ")).toBe(true);
  });
});

describe("relatives", () => {
  it("finds parents, partners and children", () => {
    const rose = relativesOf(snapshot, "I3");
    expect(rose.parents.map((l) => l.person.id)).toEqual(["I1", "I2"]);
    const arthur = relativesOf(snapshot, "I1");
    expect(arthur.partners.map((l) => l.person.id)).toEqual(["I2"]);
    expect(arthur.children.map((l) => l.person.id)).toEqual(["I3"]);
    expect(arthur.ownFamilies.map((f) => f.id)).toEqual(["F1"]);
    expect(partnerIn(snapshot, snapshot.families[0], "I1")?.given).toBe("Edith");
  });

  it("copes with an unknown person", () => {
    expect(relativesOf(snapshot, "I99").parents).toEqual([]);
  });
});

describe("tree name", () => {
  it("uses the file name, then the converted file's name, then Untitled", () => {
    expect(treeName(snapshot)).toBe("Penrose.ged");
    const converted: Snapshot = {
      ...snapshot,
      fileName: null,
      upgrade: {
        fromVersion: "5.5.1",
        sourceName: "Old tree.ged",
        suggestedPath: "/trees/Old tree (GEDCOM 7).ged",
        changes: [],
      },
    };
    expect(treeName(converted)).toBe("Old tree.ged");
    expect(treeName({ ...snapshot, fileName: null })).toBe("Untitled");
  });
});
