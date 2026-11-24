<!-- Sidebar list of everyone in the tree, with search and Add Person.
     Each row shows the name and the life span in register-style figures. -->
<script lang="ts">
  import { displayName, lifeSpan, matches, sortPeople, UNNAMED, type Person } from "$lib/tree";

  let {
    people,
    selectedId,
    query = $bindable(""),
    onselect,
    onadd,
    searchInput = $bindable(),
  }: {
    people: Person[];
    selectedId: string | null;
    query?: string;
    onselect: (id: string) => void;
    onadd: () => void;
    searchInput?: HTMLInputElement;
  } = $props();

  const shown = $derived(sortPeople(people).filter((p) => matches(p, query)));

  /** Up and Down move the selection through the visible list. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const i = shown.findIndex((p) => p.id === selectedId);
    const next = event.key === "ArrowDown" ? Math.min(i + 1, shown.length - 1) : Math.max(i - 1, 0);
    const p = shown[next];
    if (p) {
      onselect(p.id);
      document.getElementById(`person-${p.id}`)?.focus();
    }
  }
</script>

<aside class="sidebar" aria-label="People">
  <div class="top">
    <input
      type="search"
      placeholder="Search"
      aria-label="Search people"
      bind:value={query}
      bind:this={searchInput}
    />
    <button class="btn add" onclick={onadd}>Add Person</button>
  </div>

  <div class="count">
    {#if query.trim()}
      {shown.length} of {people.length}
    {:else}
      {people.length} {people.length === 1 ? "person" : "people"}
    {/if}
  </div>

  <ul role="listbox" aria-label="People" tabindex="-1" {onkeydown}>
    {#each shown as p (p.id)}
      <li>
        <button
          id={`person-${p.id}`}
          role="option"
          aria-selected={p.id === selectedId}
          class:selected={p.id === selectedId}
          onclick={() => onselect(p.id)}
        >
          <span class="name" class:unnamed={displayName(p) === UNNAMED}>
            {#if p.surname}
              <span class="surname">{p.surname}</span>{p.given ? `, ${p.given}` : ""}
            {:else}
              {displayName(p)}
            {/if}
          </span>
          <span class="years">{lifeSpan(p)}</span>
        </button>
      </li>
    {:else}
      <li class="none">{query.trim() ? "No one matches" : "No people yet"}</li>
    {/each}
  </ul>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }

  .top {
    display: grid;
    gap: 8px;
    padding: 16px 16px 8px;
  }

  .add {
    width: 100%;
  }

  .count {
    padding: 8px 16px 4px;
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  ul {
    flex: 1;
    overflow: auto;
    margin: 0;
    padding: 0 8px 16px;
    list-style: none;
  }

  li button {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    min-height: 32px;
    padding: 6px 8px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  li button:hover {
    background: var(--surface-hover);
  }

  li button.selected {
    background: var(--selected);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .surname {
    font-weight: 500;
  }

  .unnamed {
    color: var(--text-muted);
  }

  .years {
    font-size: 12px;
  }

  .none {
    padding: 8px;
    color: var(--text-muted);
  }
</style>
