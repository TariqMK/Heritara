// The open family tree as the window sees it: types from Rust, the commands that change
// the tree, and helpers that work out names, life spans, search results and relatives.

import { invoke } from "@tauri-apps/api/core";

export type Sex = "M" | "F" | "X" | "U";

export interface Event {
  date: string;
  place: string;
  dateIsText?: boolean;
}

export interface Person {
  id: string;
  given: string;
  surname: string;
  sex: Sex | null;
  birth: Event | null;
  death: Event | null;
  birthYear: number | null;
  deathYear: number | null;
  parentFamilies: string[];
  partnerFamilies: string[];
}

export interface Family {
  id: string;
  partners: string[];
  children: string[];
  marriage: Event | null;
}

export interface Snapshot {
  open: boolean;
  fileName: string | null;
  path: string | null;
  dirty: boolean;
  undoLabel: string | null;
  redoLabel: string | null;
  people: Person[];
  families: Family[];
  notice: string | null;
  /** Set while the tree was converted from an older GEDCOM file and not saved yet. */
  upgrade?: Upgrade | null;
}

/** An older GEDCOM file (5.5, 5.5.1) converted to GEDCOM 7 when it was opened. */
export interface Upgrade {
  fromVersion: string;
  /** The original file's name. Heritara never changes that file. */
  sourceName: string;
  /** Beside the original, named "<name> (GEDCOM 7).ged". */
  suggestedPath: string;
  changes: string[];
}

/** The name shown in the title bar and dialogs. */
export function treeName(s: Snapshot): string {
  if (s.fileName) return s.fileName;
  if (s.upgrade) return s.upgrade.sourceName;
  return "Untitled";
}

export interface PersonEdit {
  given: string;
  surname: string;
  sex: Sex | null;
  birth: Event;
  death: Event;
}

export const UNNAMED = "Unnamed person";

export function displayName(p: Pick<Person, "given" | "surname">): string {
  return [p.given, p.surname].filter((s) => s.trim()).join(" ") || UNNAMED;
}

/** Life span in register style: "1890–1962", "b. 1890", "d. 1962" or "". */
export function lifeSpan(p: Pick<Person, "birthYear" | "deathYear">): string {
  if (p.birthYear && p.deathYear) return `${p.birthYear}–${p.deathYear}`;
  if (p.birthYear) return `b. ${p.birthYear}`;
  if (p.deathYear) return `d. ${p.deathYear}`;
  return "";
}

/** People sorted by surname, then given name; unnamed people last. */
export function sortPeople(people: Person[]): Person[] {
  const key = (p: Person) => [p.surname.trim() === "" ? 1 : 0, p.surname, p.given] as const;
  return [...people].sort((a, b) => {
    const [ua, sa, ga] = key(a);
    const [ub, sb, gb] = key(b);
    return ua - ub || sa.localeCompare(sb) || ga.localeCompare(gb) || a.id.localeCompare(b.id);
  });
}

/** Matches every word of the query against the name and years, ignoring case and accents. */
export function matches(p: Person, query: string): boolean {
  const fold = (s: string) =>
    s
      .normalize("NFD")
      .replace(/\p{Diacritic}/gu, "")
      .toLowerCase();
  const hay = fold(`${p.given} ${p.surname} ${p.birthYear ?? ""} ${p.deathYear ?? ""}`);
  return fold(query)
    .split(/\s+/)
    .filter(Boolean)
    .every((w) => hay.includes(w));
}

/** Splits typed text into given names and surname: the last word is the surname. */
export function splitTypedName(text: string): { given: string; surname: string } {
  const words = text.trim().split(/\s+/).filter(Boolean);
  if (words.length < 2) return { given: words[0] ?? "", surname: "" };
  return { given: words.slice(0, -1).join(" "), surname: words[words.length - 1] };
}

export interface Link {
  person: Person;
  family: Family;
}

export interface Relatives {
  parents: Link[];
  partners: Link[];
  /** Children with the family they belong to. */
  children: Link[];
  /** This person's families as a partner, for adding children. */
  ownFamilies: Family[];
}

export function relativesOf(s: Snapshot, id: string): Relatives {
  const people = new Map(s.people.map((p) => [p.id, p]));
  const families = new Map(s.families.map((f) => [f.id, f]));
  const me = people.get(id);
  const result: Relatives = {
    parents: [],
    partners: [],
    children: [],
    ownFamilies: [],
  };
  if (!me) return result;
  for (const fid of me.parentFamilies) {
    const f = families.get(fid);
    if (!f) continue;
    for (const pid of f.partners) {
      const p = people.get(pid);
      if (p) result.parents.push({ person: p, family: f });
    }
  }
  for (const fid of me.partnerFamilies) {
    const f = families.get(fid);
    if (!f) continue;
    result.ownFamilies.push(f);
    for (const pid of f.partners) {
      const p = people.get(pid);
      if (p && pid !== id) result.partners.push({ person: p, family: f });
    }
    for (const cid of f.children) {
      const c = people.get(cid);
      if (c) result.children.push({ person: c, family: f });
    }
  }
  return result;
}

/** The partner who shares a family with `id`, for labels like "with Edith Clarke". */
export function partnerIn(s: Snapshot, family: Family, id: string): Person | undefined {
  const other = family.partners.find((p) => p !== id);
  return s.people.find((p) => p.id === other);
}

type Reply = Promise<Snapshot>;

/** Someone already in the tree, or a new person to add and link in one step. */
export type Relative = { existing: string } | { new: PersonEdit };

export const tree = {
  state: (): Reply => invoke("tree_state"),
  create: (): Reply => invoke("tree_new"),
  open: (path: string): Reply => invoke("tree_open", { path }),
  save: (): Reply => invoke("tree_save"),
  saveAs: (path: string): Reply => invoke("tree_save_as", { path }),
  /** Writes a GEDCOM 5.5.1 copy. Returns what 5.5.1 couldn't hold in a standard field. */
  export551: (path: string): Promise<string[]> => invoke("tree_export_551", { path }),
  /** Saves a chart image. Returns the saved file's name. */
  exportImage: (path: string, bytes: Uint8Array): Promise<string> =>
    invoke("export_image", bytes, { headers: { path: encodeURIComponent(path) } }),
  close: (): Reply => invoke("tree_close"),
  undo: (): Reply => invoke("tree_undo"),
  redo: (): Reply => invoke("tree_redo"),
  addPerson: (edit: PersonEdit): Promise<{ snapshot: Snapshot; id: string }> =>
    invoke("person_add", { edit }),
  updatePerson: (id: string, edit: PersonEdit): Reply => invoke("person_update", { id, edit }),
  removePerson: (id: string): Reply => invoke("person_remove", { id }),
  linkParent: (child: string, parent: Relative): Reply => invoke("link_parent", { child, parent }),
  linkPartner: (person: string, partner: Relative): Reply =>
    invoke("link_partner", { person, partner }),
  linkChild: (parent: string, child: Relative, family: string | null): Reply =>
    invoke("link_child", { parent, child, family }),
  unlink: (family: string, person: string): Reply => invoke("unlink", { family, person }),
  setMarriage: (family: string, event: Event): Reply =>
    invoke("family_set_marriage", { family, event }),
};

export function emptyEdit(): PersonEdit {
  return {
    given: "",
    surname: "",
    sex: null,
    birth: { date: "", place: "" },
    death: { date: "", place: "" },
  };
}

export function editOf(p: Person): PersonEdit {
  return {
    given: p.given,
    surname: p.surname,
    sex: p.sex,
    birth: { date: p.birth?.date ?? "", place: p.birth?.place ?? "" },
    death: { date: p.death?.date ?? "", place: p.death?.place ?? "" },
  };
}
