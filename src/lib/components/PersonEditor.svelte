<!-- Edits one person: a small family diagram (parents, partners, children) that also adds and
     removes relatives, then name, sex, birth, death and marriages. Fields save on change. -->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    displayName,
    editOf,
    lifeSpan,
    relativesOf,
    type Event,
    type Link,
    type Person,
    type PersonEdit,
    type Sex,
    type Snapshot,
  } from "$lib/tree";

  type Kind = "parent" | "partner" | "child";

  let {
    snapshot,
    person,
    givenInput = $bindable(),
    onupdate,
    onselect,
    onadd,
    onunlink,
    onmarriage,
    ondelete,
  }: {
    snapshot: Snapshot;
    person: Person;
    givenInput?: HTMLInputElement;
    onupdate: (edit: PersonEdit) => void;
    onselect: (id: string) => void;
    onadd: (kind: Kind) => void;
    onunlink: (family: string, personId: string, kind: Kind) => void;
    onmarriage: (family: string, event: Event) => void;
    ondelete: () => void;
  } = $props();

  // Starts from the saved values; the effect below resets it when the person changes.
  let form = $state<PersonEdit>(untrack(() => editOf(person)));
  // Show the saved values again whenever the person or the tree changes (after undo, for
  // example), except in the field being typed in, so a save that finishes late never
  // overwrites what the user is typing.
  $effect(() => {
    const saved = editOf(person);
    untrack(() => {
      const focused = (document.activeElement as HTMLElement | null)?.dataset?.field;
      if (focused) setField(saved, focused, getField(form, focused));
      form = saved;
    });
  });

  function getField(edit: PersonEdit, path: string): string {
    const [a, b] = path.split(".") as [keyof PersonEdit, "date" | "place" | undefined];
    const v = edit[a];
    return b && v && typeof v === "object" ? v[b] : (v as string);
  }

  function setField(edit: PersonEdit, path: string, value: string) {
    const [a, b] = path.split(".");
    if (b && (a === "birth" || a === "death")) edit[a][b as "date" | "place"] = value;
    else if (a === "given" || a === "surname") edit[a] = value;
  }

  const rel = $derived(relativesOf(snapshot, person.id));
  const marriages = $derived(
    rel.partners.map((l) => ({
      ...l,
      event: { date: l.family.marriage?.date ?? "", place: l.family.marriage?.place ?? "" },
    })),
  );

  const sexes: { value: Sex; label: string }[] = [
    { value: "F", label: "Female" },
    { value: "M", label: "Male" },
    { value: "X", label: "Other" },
    { value: "U", label: "Not known" },
  ];

  function commit() {
    onupdate($state.snapshot(form));
  }

  function setSex(value: Sex) {
    form.sex = form.sex === value ? null : value;
    commit();
  }

  const DATE_HINT = "For example 12 Mar 1890, about 1890 or between 1890 and 1895";
</script>

{#snippet card(link: Link, kind: Kind, relation: string)}
  <div class="card">
    <button class="card-main" onclick={() => onselect(link.person.id)}>
      <span class="card-name">{displayName(link.person)}</span>
      <span class="years">{lifeSpan(link.person) || " "}</span>
    </button>
    <button
      class="unlink"
      title={`Remove as ${relation}`}
      aria-label={`Remove ${displayName(link.person)} as ${relation}`}
      onclick={() => onunlink(link.family.id, link.person.id, kind)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
    </button>
  </div>
{/snippet}

{#snippet addSlot(kind: Kind, label: string)}
  <button class="slot" onclick={() => onadd(kind)}>
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3.5v9M3.5 8h9" /></svg>
    {label}
  </button>
{/snippet}

<article class="editor" aria-label={displayName(person)}>
  <header class="title">
    <h1>{displayName(person)}</h1>
    <span class="years">{lifeSpan(person)}</span>
  </header>

  <section class="diagram" aria-label="Family">
    <div class="row">
      <span class="row-label">Parents</span>
      <div class="cards">
        {#each rel.parents as l (l.family.id + l.person.id)}
          {@render card(l, "parent", "parent")}
        {/each}
        {@render addSlot("parent", "Add Parent")}
      </div>
    </div>

    <div class="row self-row">
      <span class="row-label">Partners</span>
      <div class="cards">
        <div class="card self" aria-current="true">
          <span class="card-name">{displayName(person)}</span>
          <span class="years">{lifeSpan(person) || " "}</span>
        </div>
        {#each rel.partners as l (l.family.id + l.person.id)}
          <span class="join" aria-hidden="true"></span>
          {@render card(l, "partner", "partner")}
        {/each}
        {@render addSlot("partner", "Add Partner")}
      </div>
    </div>

    <div class="row">
      <span class="row-label">Children</span>
      <div class="cards">
        {#each rel.children as l (l.family.id + l.person.id)}
          {@render card(l, "child", "child")}
        {/each}
        {@render addSlot("child", "Add Child")}
      </div>
    </div>
  </section>

  <section class="fields" aria-labelledby="name-h">
    <h2 id="name-h">Name</h2>
    <div class="grid two">
      <label>
        <span>Given names</span>
        <input
          type="text"
          data-field="given"
          bind:value={form.given}
          bind:this={givenInput}
          onchange={commit}
        />
      </label>
      <label>
        <span>Surname</span>
        <input type="text" data-field="surname" bind:value={form.surname} onchange={commit} />
      </label>
    </div>
    <div class="sex" role="radiogroup" aria-label="Sex">
      {#each sexes as s (s.value)}
        <button
          role="radio"
          aria-checked={form.sex === s.value}
          class:on={form.sex === s.value}
          onclick={() => setSex(s.value)}
        >
          {s.label}
        </button>
      {/each}
    </div>
  </section>

  {#each [{ key: "birth", title: "Birth" }, { key: "death", title: "Death" }] as const as ev (ev.key)}
    {@const saved = ev.key === "birth" ? person.birth : person.death}
    <section class="fields" aria-labelledby={`${ev.key}-h`}>
      <h2 id={`${ev.key}-h`}>{ev.title}</h2>
      <div class="grid date-place">
        <label>
          <span>Date</span>
          <input
            type="text"
            placeholder="e.g. 12 Mar 1890"
            title={DATE_HINT}
            data-field={`${ev.key}.date`}
            bind:value={form[ev.key].date}
            onchange={commit}
          />
        </label>
        <label>
          <span>Place</span>
          <input
            type="text"
            data-field={`${ev.key}.place`}
            bind:value={form[ev.key].place}
            onchange={commit}
          />
        </label>
      </div>
      {#if saved?.dateIsText}
        <p class="note">Saved as text, because Heritara can't read it as a date. {DATE_HINT}.</p>
      {/if}
    </section>
  {/each}

  {#each marriages as m (m.family.id)}
    <section class="fields" aria-label={`Marriage to ${displayName(m.person)}`}>
      <h2>Marriage to {displayName(m.person)}</h2>
      <div class="grid date-place">
        <label>
          <span>Date</span>
          <input
            type="text"
            placeholder="e.g. 4 Jun 1915"
            title={DATE_HINT}
            value={m.event.date}
            onchange={(e) => onmarriage(m.family.id, { ...m.event, date: e.currentTarget.value })}
          />
        </label>
        <label>
          <span>Place</span>
          <input
            type="text"
            value={m.event.place}
            onchange={(e) => onmarriage(m.family.id, { ...m.event, place: e.currentTarget.value })}
          />
        </label>
      </div>
      {#if m.family.marriage?.dateIsText}
        <p class="note">Saved as text, because Heritara can't read it as a date. {DATE_HINT}.</p>
      {/if}
    </section>
  {/each}

  <footer class="end">
    <button class="btn quiet danger" onclick={ondelete}>Delete Person</button>
  </footer>
</article>

<style>
  .editor {
    max-width: 760px;
    margin: 0 auto;
    padding: 24px 32px 48px;
  }

  .title {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-bottom: 20px;
  }

  h1 {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }

  .title .years {
    font-size: 15px;
  }

  /* Family diagram: three rows joined by a thin line down the left of the cards. */
  .diagram {
    display: grid;
    gap: 12px;
    padding: 16px;
    margin-bottom: 24px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
  }

  .row {
    display: grid;
    grid-template-columns: 72px 1fr;
    align-items: center;
    gap: 12px;
    position: relative;
  }

  .row + .row::before {
    content: "";
    position: absolute;
    left: 96px;
    top: -12px;
    height: 12px;
    border-left: 1px solid var(--border);
  }

  .row-label {
    font-size: 12px;
    color: var(--text-muted);
  }

  .cards {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .card {
    display: flex;
    align-items: stretch;
    min-height: 48px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .card.self {
    flex-direction: column;
    justify-content: center;
    padding: 6px 12px;
    border-color: var(--accent);
    background: var(--selected);
  }

  .card-main {
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 6px 4px 6px 12px;
    border: 0;
    background: none;
    text-align: left;
    cursor: pointer;
    border-radius: 8px 0 0 8px;
  }

  .card-main:hover .card-name {
    color: var(--accent);
  }

  .card-name {
    font-weight: 500;
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card .years {
    font-size: 12px;
  }

  .unlink {
    display: grid;
    place-items: center;
    width: 28px;
    border: 0;
    border-radius: 0 8px 8px 0;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
    opacity: 0;
  }

  .card:hover .unlink,
  .unlink:focus-visible {
    opacity: 1;
  }

  .unlink:hover {
    color: var(--danger);
  }

  svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .join {
    width: 12px;
    border-top: 1px solid var(--border);
  }

  .slot {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 48px;
    padding: 0 12px;
    border: 1px dashed var(--border);
    border-radius: 8px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .slot:hover {
    color: var(--accent);
    border-color: var(--accent);
  }

  .fields {
    padding: 16px 0;
    border-top: 1px solid var(--border);
  }

  h2 {
    margin: 0 0 12px;
    font-size: 13px;
    font-weight: 600;
  }

  .grid {
    display: grid;
    gap: 12px;
  }

  .two {
    grid-template-columns: 1fr 1fr;
  }

  .date-place {
    grid-template-columns: minmax(160px, 1fr) 2fr;
  }

  label {
    display: grid;
    gap: 4px;
  }

  label > span {
    font-size: 12px;
    color: var(--text-muted);
  }

  .sex {
    display: inline-flex;
    margin-top: 12px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .sex button {
    min-height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .sex button.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--border);
  }

  .note {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--text-muted);
  }

  .end {
    padding-top: 16px;
    border-top: 1px solid var(--border);
  }

  @media (max-width: 860px) {
    .editor {
      padding: 16px;
    }
    .two,
    .date-place {
      grid-template-columns: 1fr;
    }
  }
</style>
