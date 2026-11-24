<!-- Global look for Heritara: colour tokens for light and dark mode, type and base controls. -->
<script lang="ts">
  let { children } = $props();
</script>

{@render children()}

<style>
  :global(:root) {
    --bg: #f7f7f8;
    --surface: #ffffff;
    --surface-hover: #f0f0f2;
    --border: #e4e4e7;
    --text: #18181b;
    --text-muted: #63636b;
    --accent: #2f5d8a;
    --accent-text: #ffffff;
    --focus: #2f5d8a;
    --warning-bg: #fef6e7;
    --warning-border: #f2d49b;
    --radius: 8px;
    --selected: #e9eef4;
    --danger: #a3362b;
    --shadow: 0 1px 2px rgb(0 0 0 / 0.05), 0 8px 24px rgb(0 0 0 / 0.08);
    --font:
      -apple-system, BlinkMacSystemFont, "Segoe UI Variable", "Segoe UI", system-ui, Ubuntu,
      Cantarell, "Noto Sans", sans-serif;
    color-scheme: light dark;
    font-family: var(--font);
    font-size: 14px;
    line-height: 1.5;
    color: var(--text);
    background: var(--bg);
    -webkit-font-smoothing: antialiased;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root) {
      --bg: #111113;
      --surface: #1a1a1d;
      --surface-hover: #26262a;
      --border: #2e2e33;
      --text: #ededf0;
      --text-muted: #a0a0a8;
      --accent: #8fb3d9;
      --accent-text: #0b0b0d;
      --focus: #8fb3d9;
      --warning-bg: #2a2214;
      --warning-border: #5c4a22;
      --selected: #23303d;
      --danger: #e38b80;
      --shadow: 0 1px 2px rgb(0 0 0 / 0.4), 0 8px 24px rgb(0 0 0 / 0.5);
    }
  }

  :global(*),
  :global(*::before),
  :global(*::after) {
    box-sizing: border-box;
  }

  :global(body) {
    margin: 0;
    background: var(--bg);
  }

  :global(button) {
    font: inherit;
    color: inherit;
  }

  :global(:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  :global(.btn) {
    border: 1px solid var(--border);
    background: var(--surface);
    border-radius: 6px;
    padding: 6px 14px;
    cursor: pointer;
  }

  :global(.btn:hover) {
    background: var(--surface-hover);
  }

  :global(.btn.primary) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-text);
  }

  :global(.btn.primary:hover) {
    filter: brightness(1.08);
  }

  :global(.btn:disabled) {
    opacity: 0.5;
    cursor: default;
  }

  :global(.btn.quiet) {
    border-color: transparent;
    background: none;
  }

  :global(.btn.quiet:hover:not(:disabled)) {
    background: var(--surface-hover);
  }

  :global(.btn.danger) {
    color: var(--danger);
  }

  :global(input[type="text"], input[type="search"]) {
    font: inherit;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 10px;
    min-height: 32px;
    width: 100%;
  }

  :global(input::placeholder) {
    color: var(--text-muted);
    opacity: 0.8;
  }

  :global(.years) {
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
    white-space: nowrap;
  }

  @media (prefers-reduced-motion: reduce) {
    :global(*) {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
