<!-- Dialog for choosing a relative: pick someone already in the tree, or type a name to add
     a new person. When a person has several partner families, it also asks which family. -->
<script lang="ts" module>
  export type PickResult =
    { id: string; family: string | null } | { name: string; family: string | null };

  export interface PickRequest {
    title: string;
    exclude: string[];
    /** Families to choose from (for Add Child); the first is preselected. */
    families?: { id: string; label: string }[];
  }
</script>

<script lang="ts">
  import { displayName, lifeSpan, matches, sortPeople, type Person } from "$lib/tree";

  let { people }: { people: Person[] } = $props();

  let dialog: HTMLDialogElement;
  let input = $state<HTMLInputElement>();
  let request = $state<PickRequest | null>(null);
  let query = $state("");
  let family = $state<string | null>(null);
  let resolve: ((r: PickResult | null) => void) | null = null;

  const candidates = $derived(
    request
      ? sortPeople(people)
          .filter((p) => !request!.exclude.includes(p.id) && matches(p, query))
          .slice(0, 50)
      : [],
  );

  /** Opens the picker and waits for a choice; null when cancelled. */
  export function pick(r: PickRequest): Promise<PickResult | null> {
    request = r;
    query = "";
    family = r.families?.[0]?.id ?? null;
    dialog.showModal();
    queueMicrotask(() => input?.focus());
    return new Promise((res) => (resolve = res));
  }

  function finish(result: PickResult | null) {
    resolve?.(result);
    resolve = null;
    dialog.close();
  }

  function choose(p: Person) {
    finish({ id: p.id, family });
  }

  function createNew() {
    if (query.trim()) finish({ name: query.trim(), family });
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      if (candidates.length === 1) choose(candidates[0]);
      else createNew();
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="picker-title"
  onclose={() => resolve && finish(null)}
  onclick={(e) => e.target === dialog && finish(null)}
>
  <h2 id="picker-title">{request?.title}</h2>

  {#if request?.families && request.families.length > 1}
    <label class="family">
      <span>Family</span>
      <select bind:value={family}>
        {#each request.families as f (f.id)}
          <option value={f.id}>{f.label}</option>
        {/each}
      </select>
    </label>
  {/if}

  <input
    type="search"
    placeholder="Search or type a new name"
    aria-label="Search or type a new name"
    bind:value={query}
    bind:this={input}
    {onkeydown}
  />

  <ul aria-label="People">
    {#if query.trim()}
      <li>
        <button class="new" onclick={createNew}>
          Add “{query.trim()}” as a new person
        </button>
      </li>
    {/if}
    {#each candidates as p (p.id)}
      <li>
        <button onclick={() => choose(p)}>
          <span>{displayName(p)}</span>
          <span class="years">{lifeSpan(p)}</span>
        </button>
      </li>
    {:else}
      {#if !query.trim()}
        <li class="hint">Type a name to add someone new</li>
      {/if}
    {/each}
  </ul>

  <div class="actions">
    <button class="btn" onclick={() => finish(null)}>Cancel</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(440px, calc(100vw - 32px));
    padding: 20px 24px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.3);
  }

  h2 {
    margin: 0 0 12px;
    font-size: 16px;
    font-weight: 600;
  }

  .family {
    display: grid;
    gap: 4px;
    margin-bottom: 12px;
    font-size: 12px;
    color: var(--text-muted);
  }

  select {
    font: inherit;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 8px;
  }

  ul {
    max-height: 280px;
    overflow: auto;
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
  }

  li button {
    display: flex;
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

  li button:hover,
  li button:focus-visible {
    background: var(--surface-hover);
  }

  .new {
    color: var(--accent);
  }

  .hint {
    padding: 8px;
    color: var(--text-muted);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
</style>
