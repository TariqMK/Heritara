<!-- Export Image dialog: saves the Family Tree or Pedigree chart as a PNG or SVG file.
     The user picks the format, a light or dark theme, and the whole chart or the visible part. -->
<script lang="ts" module>
  import type { Area, ChartImage } from "$lib/chartimage";

  /** What a chart view hands the dialog. */
  export interface ImageSource {
    /** Shown in the dialog title, for example "Family Tree". */
    title: string;
    /** Suggested file name without an extension. */
    fileName: string;
    chart: () => ChartImage;
    /** The part of the chart in the window now, in image units. */
    visible: () => Area;
  }
</script>

<script lang="ts">
  import { save as saveDialog } from "@tauri-apps/plugin-dialog";
  import {
    canvasMeasure,
    clampArea,
    pngScale,
    svgToPng,
    toSvg,
    type ImageFormat,
    type ImageTheme,
  } from "$lib/chartimage";
  import { tree } from "$lib/tree";

  let {
    onresult,
  }: {
    onresult: (text: string, kind: "info" | "error") => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();
  let source = $state<ImageSource | null>(null);
  let format = $state<ImageFormat>("png");
  let theme = $state<ImageTheme>("light");
  let area = $state<"whole" | "visible">("whole");
  let busy = $state(false);
  let run = 0;

  const chart = $derived(source ? source.chart() : null);
  const crop = $derived(
    chart && source ? clampArea(chart, area === "visible" ? source.visible() : undefined) : null,
  );
  const size = $derived.by(() => {
    if (!crop) return "";
    const s = format === "png" ? pngScale(crop) : 1;
    const w = Math.round(crop.width * s);
    const h = Math.round(crop.height * s);
    return `${w.toLocaleString()} × ${h.toLocaleString()} px`;
  });

  /** Opens the dialog for a chart. The theme starts as the app's own. */
  export function open(next: ImageSource) {
    source = next;
    if (!dialog?.open) {
      theme = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
    }
    busy = false;
    dialog?.showModal();
  }

  function close() {
    run++; // a PNG still being drawn is dropped
    busy = false;
    dialog?.close();
  }

  async function exportImage() {
    if (!source || !chart || !crop) return;
    const ext = format === "png" ? "png" : "svg";
    const path = await saveDialog({
      title: `Export ${source.title} as ${ext.toUpperCase()}`,
      defaultPath: `${source.fileName}.${ext}`,
      filters: [{ name: ext === "png" ? "PNG image" : "SVG image", extensions: [ext] }],
    });
    if (!path) return;
    const mine = ++run;
    busy = true;
    try {
      const svg = toSvg(chart, theme, canvasMeasure(), area === "visible" ? crop : undefined);
      const bytes = format === "png" ? await svgToPng(svg, crop) : new TextEncoder().encode(svg);
      if (mine !== run) return;
      const name = await tree.exportImage(path, bytes);
      if (mine !== run) return;
      dialog?.close();
      onresult(`Exported “${name}”.`, "info");
    } catch (e) {
      if (mine !== run) return;
      dialog?.close();
      onresult(e instanceof Error ? e.message : String(e), "error");
    } finally {
      if (mine === run) busy = false;
    }
  }
</script>

{#snippet choice<T extends string>(
  label: string,
  value: T,
  options: [T, string][],
  set: (v: T) => void,
)}
  <div class="field">
    <span class="label" id={`export-${label}`}>{label}</span>
    <div class="seg" role="radiogroup" aria-labelledby={`export-${label}`}>
      {#each options as [v, text] (v)}
        <button
          role="radio"
          aria-checked={value === v}
          class:on={value === v}
          disabled={busy}
          onclick={() => set(v)}
        >
          {text}
        </button>
      {/each}
    </div>
  </div>
{/snippet}

<dialog
  bind:this={dialog}
  aria-labelledby="export-title"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
>
  <h2 id="export-title">Export {source?.title ?? "Chart"} as Image</h2>
  {@render choice(
    "Format",
    format,
    [
      ["png", "PNG"],
      ["svg", "SVG"],
    ],
    (v) => (format = v),
  )}
  {@render choice(
    "Theme",
    theme,
    [
      ["light", "Light"],
      ["dark", "Dark"],
    ],
    (v) => (theme = v),
  )}
  {@render choice(
    "Area",
    area,
    [
      ["whole", "Whole Chart"],
      ["visible", "Visible Part"],
    ],
    (v) => (area = v),
  )}
  <p class="hint" aria-live="polite">
    {#if busy}
      <span class="spinner" aria-hidden="true"></span>
      {format === "png" ? "Drawing the image…" : "Saving the image…"}
    {:else}
      {size}{format === "png"
        ? ". Opens in any image viewer."
        : ". Stays sharp at any size; opens in browsers and drawing apps."}
    {/if}
  </p>
  <div class="actions">
    <button class="btn" onclick={close}>Cancel</button>
    <button class="btn primary" disabled={busy} onclick={exportImage}>
      {busy ? "Exporting…" : "Export…"}
    </button>
  </div>
</dialog>

<style>
  dialog {
    width: min(420px, calc(100vw - 32px));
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
    margin: 0 0 16px;
    font-size: 16px;
    font-weight: 600;
  }

  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
  }

  .label {
    font-weight: 500;
  }

  .seg {
    display: inline-flex;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .seg button {
    min-width: 64px;
    min-height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .seg button.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--border);
  }

  .seg button:disabled {
    cursor: default;
  }

  .hint {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 20px;
    margin: 12px 0 0;
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation-duration: 2.4s;
    }
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
