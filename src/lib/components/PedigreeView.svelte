<!-- Pedigree chart: the focus person on the left and their ancestors in columns to the right.
     Click a person to centre the chart on them; empty slots add a missing parent.
     Export Image… saves the chart as a PNG or SVG file. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { BOX, buildPedigree, layoutPedigree, type Placed } from "$lib/pedigree";
  import { displayName, lifeSpan, type Snapshot } from "$lib/tree";
  import { pedigreeImage } from "$lib/chartimage";
  import type { ImageSource } from "./ExportImage.svelte";

  let {
    snapshot,
    rootId,
    generations = $bindable(4),
    canBack,
    canForward,
    onfocus,
    onedit,
    onaddparent,
    onback,
    onforward,
    onexportimage,
  }: {
    snapshot: Snapshot;
    rootId: string;
    generations?: number;
    canBack: boolean;
    canForward: boolean;
    onfocus: (id: string) => void;
    onedit: (id: string) => void;
    onaddparent: (childId: string, role: "father" | "mother") => void;
    onback: () => void;
    onforward: () => void;
    onexportimage: () => void;
  } = $props();

  const layout = $derived(layoutPedigree(buildPedigree(snapshot, rootId, generations)));
  const root = $derived(snapshot.people.find((p) => p.id === rootId));
  const PAD = 24;
  let canvas = $state<HTMLDivElement>();

  // Keep the focus person in view: when the chart is taller than the window, scroll so they
  // sit in the middle. Runs whenever the person or the number of generations changes.
  $effect(() => {
    void rootId;
    void generations;
    untrack(() => {
      const focus = layout.boxes[0];
      if (!canvas || !focus) return;
      const centre = focus.y + PAD + BOX.height / 2;
      canvas.scrollTo({ top: Math.max(0, centre - canvas.clientHeight / 2), left: 0 });
    });
  });

  /** Elbow from the right edge of a child to the left edge of a parent. */
  function elbow(from: Placed, to: Placed): string {
    const x1 = from.x + BOX.width;
    const y1 = from.y + BOX.height / 2;
    const x2 = to.x;
    const y2 = to.y + BOX.height / 2;
    const mid = x1 + BOX.gap / 2;
    return `M${x1} ${y1} H${mid} V${y2} H${x2}`;
  }

  /** The chart for Export Image. The image has 8 px more padding than the screen (32, not 24). */
  export function imageSource(): ImageSource {
    const screenW = layout.width + PAD * 2;
    const screenH = layout.height + PAD * 2;
    // A screen edge maps to the image edge; a point inside moves by the extra padding.
    const map = (p: number, full: number) => (p <= 0 ? 0 : p >= full ? full + 16 : p + 8);
    return {
      title: "Pedigree",
      fileName: root ? `Ancestors of ${displayName(root)}` : "Pedigree",
      chart: () => pedigreeImage(layout),
      visible: () => {
        const l = canvas?.scrollLeft ?? 0;
        const t = canvas?.scrollTop ?? 0;
        const x1 = map(l, screenW);
        const y1 = map(t, screenH);
        const x2 = map(l + (canvas?.clientWidth ?? screenW), screenW);
        const y2 = map(t + (canvas?.clientHeight ?? screenH), screenH);
        return { x: x1, y: y1, width: x2 - x1, height: y2 - y1 };
      },
    };
  }

  function slotLabel(b: Placed): string {
    if (b.number === 1) return "Focus person";
    const g = b.generation;
    const side = b.role === "father" ? "father" : "mother";
    if (g === 1) return side === "father" ? "Father" : "Mother";
    const greats = g > 2 ? "great-".repeat(g - 2) : "";
    return `${greats}grand${side}`.replace(/^./, (c) => c.toUpperCase());
  }
</script>

<section class="pedigree" aria-label={`Ancestors of ${root ? displayName(root) : "nobody"}`}>
  <div class="toolbar">
    <div class="nav">
      <button class="icon" title="Back" aria-label="Back" disabled={!canBack} onclick={onback}>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10 3.5 5.5 8l4.5 4.5" /></svg>
      </button>
      <button
        class="icon"
        title="Forward"
        aria-label="Forward"
        disabled={!canForward}
        onclick={onforward}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5" /></svg>
      </button>
      {#if root}
        <h1>Ancestors of {displayName(root)}</h1>
      {/if}
    </div>
    <div class="right">
      <div class="seg" role="radiogroup" aria-label="Generations">
        {#each [3, 4, 5, 6] as g (g)}
          <button
            role="radio"
            aria-checked={generations === g}
            class:on={generations === g}
            title={`Show ${g} generations`}
            onclick={() => (generations = g)}
          >
            {g}
          </button>
        {/each}
      </div>
      <span class="seg-label">generations</span>
      <button class="btn" title="Save the chart as a PNG or SVG image" onclick={onexportimage}>
        Export Image…
      </button>
      {#if root}
        <button class="btn" onclick={() => onedit(root.id)}>Edit Person</button>
      {/if}
    </div>
  </div>

  <div class="canvas" bind:this={canvas}>
    <div
      class="chart"
      style:width={`${layout.width + PAD * 2}px`}
      style:height={`${layout.height + PAD * 2}px`}
    >
      <svg
        class="lines"
        width={layout.width + PAD * 2}
        height={layout.height + PAD * 2}
        aria-hidden="true"
      >
        <g transform={`translate(${PAD} ${PAD})`}>
          {#each layout.lines as l (l.to.number)}
            <path d={elbow(l.from, l.to)} class:faint={!l.to.person} />
          {/each}
        </g>
      </svg>

      {#each layout.boxes as b (b.number)}
        <div
          class="slot"
          style:left={`${b.x + PAD}px`}
          style:top={`${b.y + PAD}px`}
          style:width={`${BOX.width}px`}
          style:height={`${BOX.height}px`}
        >
          {#if b.person}
            <button
              class="person"
              class:focus={b.number === 1}
              class:repeat={b.repeatOf !== null}
              title={b.repeatOf !== null
                ? `${displayName(b.person)} also appears closer in. Their ancestors are shown there.`
                : `${slotLabel(b)}. Select to centre the chart on ${displayName(b.person)}.`}
              aria-current={b.number === 1 ? "true" : undefined}
              ondblclick={() => b.person && onedit(b.person.id)}
              onclick={() => b.person && b.number !== 1 && onfocus(b.person.id)}
            >
              <span class="name">{displayName(b.person)}</span>
              <span class="meta">
                <span class="years">{lifeSpan(b.person)}</span>
                {#if b.repeatOf !== null}<span class="tag">Repeated</span>{/if}
              </span>
              {#if b.hasMore}<span class="more" aria-label="More ancestors">›</span>{/if}
            </button>
          {:else if b.childOf}
            <button
              class="empty"
              onclick={() =>
                b.childOf && onaddparent(b.childOf.id, b.role === "mother" ? "mother" : "father")}
            >
              <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3.5v9M3.5 8h9" /></svg>
              Add {b.role === "mother" ? "Mother" : "Father"}
            </button>
          {/if}
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .pedigree {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 24px;
    border-bottom: 1px solid var(--border);
  }

  .nav,
  .right {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  h1 {
    margin: 0 0 0 8px;
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .icon:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--text);
  }

  .icon:disabled {
    opacity: 0.35;
    cursor: default;
  }

  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .seg {
    display: inline-flex;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .seg button {
    min-width: 28px;
    min-height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
    font-variant-numeric: tabular-nums;
  }

  .seg button.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--border);
  }

  .seg-label {
    font-size: 12px;
    color: var(--text-muted);
    margin-right: 8px;
  }

  .canvas {
    flex: 1;
    overflow: auto;
    min-height: 0;
  }

  .chart {
    position: relative;
    margin: 0 auto;
  }

  .lines {
    position: absolute;
    inset: 0;
    width: auto;
    height: auto;
    stroke: var(--border);
    stroke-width: 1;
  }

  .lines .faint {
    stroke-dasharray: 3 3;
  }

  .slot {
    position: absolute;
  }

  .person,
  .empty {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: center;
    width: 100%;
    height: 100%;
    padding: 4px 24px 4px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    text-align: left;
    cursor: pointer;
  }

  .person:hover {
    border-color: var(--accent);
  }

  .person.focus {
    border-color: var(--accent);
    background: var(--selected);
    cursor: default;
  }

  .person.repeat {
    border-style: dashed;
  }

  .name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }

  .years {
    font-size: 12px;
  }

  .tag {
    font-size: 11px;
    color: var(--text-muted);
  }

  .more {
    position: absolute;
    right: 10px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--text-muted);
    font-size: 16px;
  }

  .empty {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    border-style: dashed;
    background: none;
    color: var(--text-muted);
  }

  .empty:hover {
    color: var(--accent);
    border-color: var(--accent);
  }
</style>
