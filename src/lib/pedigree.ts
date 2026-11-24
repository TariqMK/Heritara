// Works out a pedigree chart (a person and their ancestors) from the tree: which person
// sits in each slot, where parents are missing, and where an ancestor repeats.
// Slot numbers follow the Ahnentafel system: the person is 1, their father 2, mother 3,
// the father of slot n is 2n and the mother is 2n + 1.

import type { Person, Snapshot } from "./tree";

export interface Slot {
  /** Ahnentafel number: 1 is the focus person. */
  number: number;
  /** 0 for the focus person, 1 for parents, 2 for grandparents and so on. */
  generation: number;
  person: Person | null;
  /** For an empty slot: the person whose parent is missing (to offer Add Parent). */
  childOf: Person | null;
  role: "self" | "father" | "mother";
  /** The same person already appears in a lower-numbered slot; their ancestors are not repeated. */
  repeatOf: number | null;
  /** The person has known parents beyond the last generation shown. */
  hasMore: boolean;
}

export interface Pedigree {
  generations: number;
  slots: Slot[];
}

/** The parents of a person from their first parent family, father first. */
export function parentsOf(
  s: Snapshot,
  person: Person,
): { father: Person | null; mother: Person | null } {
  const familyId = person.parentFamilies[0];
  const family = s.families.find((f) => f.id === familyId);
  if (!family) return { father: null, mother: null };
  const parents = family.partners
    .map((id) => s.people.find((p) => p.id === id))
    .filter((p): p is Person => !!p);
  let father: Person | null = null;
  let mother: Person | null = null;
  for (const p of parents) {
    if (p.sex === "F" && !mother) mother = p;
    else if (p.sex === "M" && !father) father = p;
  }
  // Parents with no sex recorded, or two of the same sex, fill the free places in order.
  for (const p of parents) {
    if (p === father || p === mother) continue;
    if (!father) father = p;
    else if (!mother) mother = p;
  }
  return { father, mother };
}

export function buildPedigree(s: Snapshot, rootId: string, generations: number): Pedigree {
  const root = s.people.find((p) => p.id === rootId) ?? null;
  const total = 2 ** generations - 1;
  const slots: Slot[] = [];
  const seen = new Map<string, number>();

  for (let n = 1; n <= total; n++) {
    const generation = Math.floor(Math.log2(n));
    const role: Slot["role"] = n === 1 ? "self" : n % 2 === 0 ? "father" : "mother";
    let person: Person | null = null;
    let childOf: Person | null = null;

    if (n === 1) {
      person = root;
    } else {
      const child = slots[Math.floor(n / 2) - 1];
      // Don't continue above an empty slot or a repeated ancestor.
      if (child.person && child.repeatOf === null) {
        const { father, mother } = parentsOf(s, child.person);
        person = role === "father" ? father : mother;
        if (!person) childOf = child.person;
      }
    }

    const repeatOf = person ? (seen.get(person.id) ?? null) : null;
    if (person && repeatOf === null) seen.set(person.id, n);

    let hasMore = false;
    if (person && repeatOf === null && generation === generations - 1) {
      const { father, mother } = parentsOf(s, person);
      hasMore = !!(father || mother);
    }
    slots.push({ number: n, generation, person, childOf, role, repeatOf, hasMore });
  }
  return { generations, slots };
}

export interface Placed extends Slot {
  x: number;
  y: number;
}

export interface Layout {
  width: number;
  height: number;
  boxes: Placed[];
  /** Elbow lines from each person to their parents. */
  lines: { from: Placed; to: Placed }[];
}

export const BOX = { width: 184, height: 48, gap: 40, pitch: 56 };

/** Positions every slot: generations left to right, each parent pair centred on its child. */
export function layoutPedigree(p: Pedigree): Layout {
  const leaves = 2 ** (p.generations - 1);
  const height = leaves * BOX.pitch;
  const boxes: Placed[] = p.slots.map((slot) => {
    const perSlot = leaves / 2 ** slot.generation;
    const index = slot.number - 2 ** slot.generation;
    const centre = (index + 0.5) * perSlot * BOX.pitch;
    return { ...slot, x: slot.generation * (BOX.width + BOX.gap), y: centre - BOX.height / 2 };
  });
  const lines: Layout["lines"] = [];
  for (const b of boxes) {
    if (b.number === 1) continue;
    const child = boxes[Math.floor(b.number / 2) - 1];
    // Draw a line to a person, or to an empty slot that offers Add Parent.
    if (b.person || b.childOf) lines.push({ from: child, to: b });
  }
  const shown = boxes.filter((b) => b.person || b.childOf || b.number === 1);
  return {
    width: p.generations * BOX.width + (p.generations - 1) * BOX.gap,
    height,
    boxes: shown,
    lines,
  };
}
