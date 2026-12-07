<!-- Family tree: everyone in the file, top to bottom, with the oldest generation at the top.
     Click a person to select them; double-click or Edit Person opens the Person view.
     Drag the chart to pan. Zoom with the toolbar, the scroll wheel or a pinch over the chart.
     Export Image… saves the chart as a PNG or SVG file. -->
<script lang="ts">
  import { flushSync, tick, untrack } from "svelte";
  import { TREE_BOX as B, layoutFamilyTree, type TreeLink } from "$lib/familytree";
  import { displayName, lifeSpan, treeName, type Snapshot } from "$lib/tree";
  import { treeImage } from "$lib/chartimage";
  import type { ImageSource } from "./ExportImage.svelte";

  let {
    snapshot,
    selectedId,
    onselect,
    onedit,
    onexportimage,
  }: {
    snapshot: Snapshot;
    selectedId: string | null;
    onselect: (id: string) => void;
    onedit: (id: string) => void;
    onexportimage: () => void;
  } = $props();

  const PAD = 32;
  const MIN = 0.2;
  const MAX = 1.5;
  const layout = $derived(layoutFamilyTree(snapshot));
  const selected = $derived(snapshot.people.find((p) => p.id === selectedId) ?? null);
  const fullWidth = $derived(layout.width + PAD * 2);
  const fullHeight = $derived(layout.height + PAD * 2);
  let scale = $state(1);
  let canvas = $state<HTMLDivElement>();
  let clicked = false;

  /** Lines from a family's parents down to each child. */
  function childLines(l: TreeLink): string {
    if (l.children.length === 0) return "";
    const xs = [l.anchor.x, ...l.children.map((c) => c.x)];
    let d = `M${l.anchor.x} ${l.anchor.y} V${l.busY} M${Math.min(...xs)} ${l.busY} H${Math.max(...xs)}`;
    for (const c of l.children) d += ` M${c.x} ${l.busY} V${c.y}`;
    return d;
  }

  function fitScale(): number {
    if (!canvas) return 1;
    const s = Math.min(canvas.clientWidth / fullWidth, canvas.clientHeight / fullHeight, 1);
    return Math.max(MIN, Math.floor(s * 100) / 100);
  }

  /** Changes the zoom and keeps the point at (cx, cy) in the canvas in the same place. */
  function zoomTo(next: number, cx?: number, cy?: number) {
    if (!canvas) return;
    next = Math.min(MAX, Math.max(MIN, next));
    const px = cx ?? canvas.clientWidth / 2;
    const py = cy ?? canvas.clientHeight / 2;
    const fx = (canvas.scrollLeft + px) / scale;
    const fy = (canvas.scrollTop + py) / scale;
    // Resize the chart now, so a burst of wheel events each starts from the right scroll offset.
    flushSync(() => (scale = next));
    canvas.scrollLeft = fx * scale - px;
    canvas.scrollTop = fy * scale - py;
  }

  function fit() {
    scale = fitScale();
    tick().then(() => canvas?.scrollTo({ left: 0, top: 0 }));
  }

  /** Scrolls the selected person into the middle of the canvas if they are out of view. */
  function reveal(always: boolean) {
    const box = layout.boxes.find((b) => b.person.id === selectedId);
    if (!canvas || !box) return;
    const x = (box.x + PAD + B.width / 2) * scale;
    const y = (box.y + PAD + B.height / 2) * scale;
    const inView =
      x > canvas.scrollLeft + 40 &&
      x < canvas.scrollLeft + canvas.clientWidth - 40 &&
      y > canvas.scrollTop + 40 &&
      y < canvas.scrollTop + canvas.clientHeight - 40;
    if (always || !inView) {
      canvas.scrollTo({
        left: Math.max(0, x - canvas.clientWidth / 2),
        top: Math.max(0, y - canvas.clientHeight / 2),
      });
    }
  }

  // Open showing the selected person, or the whole tree when it fits.
  $effect(() => {
    if (!canvas) return;
    untrack(() => {
      scale = Math.max(fitScale(), 0.6);
      tick().then(() => reveal(true));
    });
  });

  // Follow a selection made in the people list. A click in the chart doesn't move it.
  $effect(() => {
    void selectedId;
    untrack(() => {
      if (clicked) clicked = false;
      else reveal(false);
    });
  });

  function onwheel(event: WheelEvent) {
    // Sideways scrolling (Shift+wheel, tilt wheels) still scrolls the chart.
    if (!canvas || event.deltaY === 0) return;
    event.preventDefault();
    // Wheels report pixels, lines or pages depending on the platform.
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? canvas.clientHeight : 1;
    let dy = event.deltaY * unit;
    // A pinch on a trackpad arrives with ctrlKey set and small steps. A wheel notch can be
    // 100 px or more, so it is capped to keep each notch to about 20%.
    if (!event.ctrlKey) dy = Math.max(-60, Math.min(60, dy)) * (2 / 3);
    const rect = canvas.getBoundingClientRect();
    zoomTo(scale * Math.exp(-dy / 200), event.clientX - rect.left, event.clientY - rect.top);
  }

  // Drag panning. A press only becomes a drag after it moves a few pixels, so clicks and
  // double-clicks on people still work.
  const DRAG_START = 4;
  let drag: { id: number; x: number; y: number; left: number; top: number } | null = null;
  let panning = $state(false);
  let swallowClick = false;

  function onpointerdown(event: PointerEvent) {
    if (!canvas || (event.button !== 0 && event.button !== 1)) return;
    if (event.button === 1) event.preventDefault(); // no autoscroll on Windows / Linux
    drag = {
      id: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      left: canvas.scrollLeft,
      top: canvas.scrollTop,
    };
  }

  function onpointermove(event: PointerEvent) {
    if (!canvas || !drag || event.pointerId !== drag.id) return;
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    if (!panning) {
      if (Math.hypot(dx, dy) < DRAG_START) return;
      panning = true;
      canvas.setPointerCapture(event.pointerId);
    }
    canvas.scrollLeft = drag.left - dx;
    canvas.scrollTop = drag.top - dy;
  }

  function endDrag(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.id) return;
    if (panning) swallowClick = event.type === "pointerup";
    drag = null;
    panning = false;
  }

  /** Stops the click that ends a drag from selecting the person under the pointer. */
  function onclickcapture(event: MouseEvent) {
    if (!swallowClick) return;
    swallowClick = false;
    event.stopPropagation();
    event.preventDefault();
  }

  /** The chart for Export Image. The image uses the same padding as the screen. */
  export function imageSource(): ImageSource {
    return {
      title: "Family Tree",
      fileName: `${treeName(snapshot).replace(/\.ged$/i, "")} - Family Tree`,
      chart: () => treeImage(layout),
      visible: () => ({
        x: (canvas?.scrollLeft ?? 0) / scale,
        y: (canvas?.scrollTop ?? 0) / scale,
        width: (canvas?.clientWidth ?? fullWidth) / scale,
        height: (canvas?.clientHeight ?? fullHeight) / scale,
      }),
    };
  }

  function choose(id: string) {
    if (id === selectedId) return;
    clicked = true;
    onselect(id);
  }
</script>

<section class="family" aria-label="Family tree">
  <div class="toolbar">
    <div class="left">
      <h1>Family Tree</h1>
      <span class="count">
        {snapshot.people.length}
        {snapshot.people.length === 1 ? "person" : "people"} · {layout.rows}
        {layout.rows === 1 ? "generation" : "generations"}
      </span>
    </div>
    <div class="right">
      <div class="zoom" role="group" aria-label="Zoom">
        <button
          class="icon"
          title="Zoom Out"
          aria-label="Zoom out"
          onclick={() => zoomTo(scale / 1.25)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8h9" /></svg>
        </button>
        <button class="pct" title="Actual Size" onclick={() => zoomTo(1)}>
          {Math.round(scale * 100)}%
        </button>
        <button
          class="icon"
          title="Zoom In"
          aria-label="Zoom in"
          onclick={() => zoomTo(scale * 1.25)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 3.5v9M3.5 8h9" /></svg>
        </button>
      </div>
      <button class="btn" title="Show the whole tree" onclick={fit}>Fit</button>
      <button class="btn" title="Save the chart as a PNG or SVG image" onclick={onexportimage}>
        Export Image…
      </button>
      <button
        class="btn"
        disabled={!selected}
        title={selected ? undefined : "Select someone to edit them"}
        onclick={() => selected && onedit(selected.id)}
      >
        Edit Person
      </button>
    </div>
  </div>

  <div
    class="canvas"
    class:panning
    role="presentation"
    bind:this={canvas}
    {onwheel}
    {onpointerdown}
    {onpointermove}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    {onclickcapture}
  >
    <div
      class="sizer"
      style:width={`${fullWidth * scale}px`}
      style:height={`${fullHeight * scale}px`}
    >
      <div
        class="chart"
        style:width={`${fullWidth}px`}
        style:height={`${fullHeight}px`}
        style:transform={`scale(${scale})`}
      >
        <svg class="lines" width={fullWidth} height={fullHeight} aria-hidden="true">
          <g transform={`translate(${PAD} ${PAD})`}>
            {#each layout.links as l (l.familyId)}
              {#if l.couple}
                <path class="couple" d={`M${l.couple.x1} ${l.couple.y} H${l.couple.x2}`} />
              {/if}
              <path d={childLines(l)} />
            {/each}
          </g>
        </svg>

        {#each layout.boxes as b (b.person.id)}
          <button
            class="person"
            class:on={b.person.id === selectedId}
            style:left={`${b.x + PAD}px`}
            style:top={`${b.y + PAD}px`}
            style:width={`${B.width}px`}
            style:height={`${B.height}px`}
            title={`${displayName(b.person)}. Double-click to edit.`}
            aria-current={b.person.id === selectedId ? "true" : undefined}
            onclick={() => choose(b.person.id)}
            ondblclick={() => onedit(b.person.id)}
          >
            <span class="name">{displayName(b.person)}</span>
            <span class="years">{lifeSpan(b.person)}</span>
          </button>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  .family {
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

  .left,
  .right {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .left {
    gap: 12px;
  }

  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
  }

  .count {
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .zoom {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .icon {
    display: grid;
    place-items: center;
    width: 26px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .icon:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .pct {
    min-width: 48px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }

  .pct:hover {
    background: var(--surface-hover);
  }

  .icon svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .canvas {
    flex: 1;
    overflow: auto;
    min-height: 0;
    cursor: grab;
    user-select: none;
    -webkit-user-select: none;
  }

  .canvas.panning,
  .canvas.panning .person {
    cursor: grabbing;
  }

  .sizer {
    position: relative;
    margin: 0 auto;
  }

  .chart {
    position: absolute;
    top: 0;
    left: 0;
    transform-origin: 0 0;
  }

  .lines {
    position: absolute;
    inset: 0;
    fill: none;
    /* Stronger than the box borders so the family lines read at small zoom levels. */
    stroke: color-mix(in srgb, var(--text-muted) 55%, transparent);
    stroke-width: 1;
  }

  .lines .couple {
    stroke-width: 2;
  }

  .person {
    position: absolute;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 4px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    text-align: left;
    cursor: pointer;
  }

  .person:hover {
    border-color: var(--accent);
  }

  .person.on {
    border-color: var(--accent);
    background: var(--selected);
    box-shadow: 0 0 0 1px var(--accent);
  }

  .name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .years {
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
