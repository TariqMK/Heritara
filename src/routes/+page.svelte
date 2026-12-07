<!-- Heritara's main window: header with the file and version (the Check for updates button),
     the people list and person editor, file actions with an unsaved-changes guard, and the
     Settings, update and View Logs dialogs. -->
<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
  import PeopleList from "$lib/components/PeopleList.svelte";
  import PersonEditor from "$lib/components/PersonEditor.svelte";
  import PersonPicker from "$lib/components/PersonPicker.svelte";
  import PedigreeView from "$lib/components/PedigreeView.svelte";
  import FamilyTreeView from "$lib/components/FamilyTreeView.svelte";
  import ExportImage from "$lib/components/ExportImage.svelte";
  import {
    displayName,
    emptyEdit,
    partnerIn,
    relativesOf,
    sortPeople,
    splitTypedName,
    tree,
    treeName,
    type Event,
    type Person,
    type PersonEdit,
    type Relative,
    type Sex,
    type Snapshot,
  } from "$lib/tree";
  import {
    fileManagerName,
    getAppInfo,
    installErrorLogging,
    log,
    openInBrowser,
    revealLogFile,
    type AppInfo,
  } from "$lib/app";
  import { reportProblemUrl } from "$lib/feedback";
  import {
    RELEASES_PAGE,
    UpdateError,
    check,
    displayVersion,
    offersReleasePage,
    summary,
    type UpdateInfo,
  } from "$lib/update-check";

  let info = $state<AppInfo | null>(null);
  let checking = $state(false);
  let newerVersion = $state<string | null>(null);
  let updateResult = $state<UpdateInfo | null>(null);
  let updateError = $state<string | null>(null);
  let logsFallbackError = $state<string | null>(null);
  let copied = $state(false);

  let settingsDialog: HTMLDialogElement;
  let updateDialog: HTMLDialogElement;
  let logsDialog: HTMLDialogElement;

  const version = $derived(info ? displayVersion(info.version) : "");
  const versionTooltip = $derived(
    newerVersion ? `${newerVersion} is available. Click for details.` : "Check for updates",
  );

  // ---- The open tree ----

  const GEDCOM_FILTER = [{ name: "GEDCOM family tree", extensions: ["ged"] }];

  let snap = $state<Snapshot>({
    open: false,
    fileName: null,
    path: null,
    dirty: false,
    undoLabel: null,
    redoLabel: null,
    people: [],
    families: [],
    notice: null,
    upgrade: null,
  });
  let selectedId = $state<string | null>(null);
  type View = "person" | "pedigree" | "tree";
  let view = $state<View>("person");
  let generations = $state(4);
  // Back and forward through the people you have looked at, like a browser.
  let history = $state<string[]>([]);
  let historyAt = $state(-1);
  let query = $state("");
  let banner = $state<{ text: string; kind: "error" | "info"; undo?: boolean } | null>(null);
  let searchInput = $state<HTMLInputElement>();
  let givenInput = $state<HTMLInputElement>();
  let picker: PersonPicker;
  let unsavedDialog: HTMLDialogElement;
  let upgradeDialog: HTMLDialogElement;
  let unsavedResolve: ((choice: "save" | "discard" | "cancel") => void) | null = null;

  const selected = $derived(snap.people.find((p) => p.id === selectedId) ?? null);
  const isMac = $derived(info?.platform === "macos");

  // Window title: the file name, and "Edited" while there are unsaved changes.
  $effect(() => {
    const title = snap.open
      ? `${treeName(snap)}${snap.upgrade ? ` (GEDCOM ${snap.upgrade.fromVersion})` : ""}${snap.dirty ? " — Edited" : ""}`
      : "Heritara";
    getCurrentWindow()
      .setTitle(title)
      .catch(() => {});
  });

  /** Runs tree changes one at a time, so a Save never overtakes an edit. */
  let queue: Promise<unknown> = Promise.resolve();
  function enqueue<T>(job: () => Promise<T>): Promise<T | undefined> {
    const run = queue.then(job).catch((e) => {
      showError(e);
      return undefined;
    });
    queue = run;
    return run;
  }

  function showError(e: unknown) {
    const text = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
    banner = { text, kind: "error" };
    log("warning", "tree", `Shown to user: ${text}`);
  }

  function take(next: Snapshot) {
    snap = next;
    if (next.notice) banner = { text: next.notice, kind: "info" };
    if (selectedId && !next.people.some((p) => p.id === selectedId)) selectedId = null;
  }

  function apply(job: () => Promise<Snapshot>) {
    return enqueue(async () => {
      take(await job());
      return true;
    });
  }

  /** Commits the field being typed in, then waits for every queued change. */
  async function settle() {
    const active = document.activeElement;
    if (active instanceof HTMLInputElement) {
      active.blur();
      active.focus();
    }
    await tick();
    await queue;
  }

  function askUnsaved(): Promise<"save" | "discard" | "cancel"> {
    if (unsavedDialog.open) return Promise.resolve("cancel");
    unsavedDialog.showModal();
    return new Promise((res) => (unsavedResolve = res));
  }

  function answerUnsaved(choice: "save" | "discard" | "cancel") {
    unsavedResolve?.(choice);
    unsavedResolve = null;
    unsavedDialog.close();
  }

  /** True when it is fine to replace the open tree: saved, or the user chose Don't Save. */
  async function guardUnsaved(): Promise<boolean> {
    await settle();
    if (!snap.dirty) return true;
    const choice = await askUnsaved();
    if (choice === "cancel") return false;
    if (choice === "save") return await saveTree();
    return true;
  }

  async function newTree() {
    if (!(await guardUnsaved())) return;
    banner = null;
    selectedId = null;
    await apply(() => tree.create());
  }

  async function openTree() {
    if (!(await guardUnsaved())) return;
    const path = await openDialog({ multiple: false, directory: false, filters: GEDCOM_FILTER });
    if (typeof path !== "string") return;
    banner = null;
    selectedId = null;
    query = "";
    if (await apply(() => tree.open(path))) {
      history = [];
      historyAt = -1;
      select(sortPeople(snap.people)[0]?.id ?? null);
    }
  }

  async function saveTree(): Promise<boolean> {
    if (!snap.open) return false;
    await settle();
    if (!snap.path) return saveTreeAs();
    return (await apply(() => tree.save())) === true;
  }

  async function saveTreeAs(): Promise<boolean> {
    if (!snap.open) return false;
    await settle();
    const path = await saveDialog({
      defaultPath: snap.upgrade?.suggestedPath ?? snap.fileName ?? "Family tree.ged",
      filters: GEDCOM_FILTER,
    });
    if (!path) return false;
    return (await apply(() => tree.saveAs(path))) === true;
  }

  /** Writes a GEDCOM 5.5.1 copy for apps that can't open GEDCOM 7. The open tree stays as it is. */
  async function exportTree() {
    if (!snap.open) return;
    await settle();
    const stem = treeName(snap).replace(/\.ged$/i, "");
    const path = await saveDialog({
      title: "Export as GEDCOM 5.5.1",
      defaultPath: `${stem} (GEDCOM 5.5.1).ged`,
      filters: GEDCOM_FILTER,
    });
    if (!path) return;
    const notes = await enqueue(() => tree.export551(path));
    if (!notes) return;
    const name = path.split(/[\\/]/).pop();
    banner = {
      kind: "info",
      text:
        notes.length === 0
          ? `Exported “${name}” as GEDCOM 5.5.1.`
          : `Exported “${name}” as GEDCOM 5.5.1. Some GEDCOM 7 details have no place in 5.5.1 and were kept as extension tags, which other apps may ignore. View Logs lists them.`,
    };
  }

  let treeView = $state<FamilyTreeView>();
  let pedigreeView = $state<PedigreeView>();
  let exportImageDialog = $state<ExportImage>();

  /** Opens Export Image for the chart on screen. From the Person view, opens the Tree view first. */
  async function exportImage() {
    if (!snap.open || snap.people.length === 0) return;
    await settle();
    if (view === "person") {
      view = "tree";
      await tick();
    }
    const chart = view === "pedigree" ? pedigreeView : treeView;
    if (chart) exportImageDialog?.open(chart.imageSource());
  }

  function inTextField() {
    const a = document.activeElement;
    return a instanceof HTMLInputElement || a instanceof HTMLTextAreaElement;
  }

  async function undo() {
    if (inTextField()) {
      document.execCommand("undo");
      return;
    }
    if (snap.undoLabel) await apply(() => tree.undo());
    banner = null;
  }

  async function redo() {
    if (inTextField()) {
      document.execCommand("redo");
      return;
    }
    if (snap.redoLabel) await apply(() => tree.redo());
  }

  async function addPerson(edit: PersonEdit = emptyEdit()): Promise<string | null> {
    await settle();
    const added = await enqueue(() => tree.addPerson(edit));
    if (!added) return null;
    take(added.snapshot);
    return added.id;
  }

  async function addAndEdit() {
    const id = await addPerson();
    if (!id) return;
    select(id);
    showView("person");
    query = "";
    await tick();
    givenInput?.focus();
  }

  function updatePerson(edit: PersonEdit) {
    const id = selectedId;
    if (id) apply(() => tree.updatePerson(id, edit));
  }

  function setMarriage(family: string, event: Event) {
    apply(() => tree.setMarriage(family, event));
  }

  async function deletePerson() {
    if (!selected) return;
    const name = displayName(selected);
    const list = sortPeople(snap.people);
    const i = list.findIndex((p) => p.id === selected.id);
    const next = list[i + 1] ?? list[i - 1] ?? null;
    const id = selected.id;
    if (await apply(() => tree.removePerson(id))) {
      select(next?.id ?? null);
      banner = { text: `Deleted ${name}.`, kind: "info", undo: true };
    }
  }

  /** Selects a person (or nobody) and records them in the back/forward history. */
  function select(id: string | null) {
    selectedId = id;
    if (!id || history[historyAt] === id) return;
    history = [...history.slice(0, historyAt + 1), id].slice(-200);
    historyAt = history.length - 1;
  }

  function goHistory(step: -1 | 1) {
    let i = historyAt + step;
    // Skip people deleted since they were visited.
    while (i >= 0 && i < history.length && !snap.people.some((p) => p.id === history[i])) i += step;
    if (i < 0 || i >= history.length) return;
    historyAt = i;
    selectedId = history[i];
  }

  const canBack = $derived(historyAt > 0);
  const canForward = $derived(historyAt < history.length - 1);

  function showView(next: View) {
    view = next;
  }

  /** Adds a father or mother from an empty slot in the pedigree. */
  async function addParentFromChart(childId: string, role: "father" | "mother") {
    const child = snap.people.find((p) => p.id === childId);
    if (child) await addRelative("parent", child, role === "mother" ? "F" : "M");
  }

  async function addRelative(
    kind: "parent" | "partner" | "child",
    target: Person | null = selected,
    sex: Sex | null = null,
  ) {
    if (!target) return;
    await settle();
    const me = target;
    const rel = relativesOf(snap, me.id);
    const already = {
      parent: rel.parents,
      partner: rel.partners,
      child: rel.children,
    }[kind].map((l) => l.person.id);
    const families =
      kind === "child"
        ? rel.ownFamilies.map((f) => {
            const other = partnerIn(snap, f, me.id);
            return { id: f.id, label: other ? `With ${displayName(other)}` : "No other parent" };
          })
        : undefined;
    const title = {
      parent:
        sex === "M"
          ? `Add the father of ${displayName(me)}`
          : sex === "F"
            ? `Add the mother of ${displayName(me)}`
            : `Add a parent of ${displayName(me)}`,
      partner: `Add a partner of ${displayName(me)}`,
      child: `Add a child of ${displayName(me)}`,
    }[kind];
    const choice = await picker.pick({ title, exclude: [me.id, ...already], families });
    if (!choice) return;
    let relative: Relative;
    if ("id" in choice) {
      relative = { existing: choice.id };
    } else {
      const name = splitTypedName(choice.name);
      // A new child or parent with only a first name typed takes this person's surname.
      if (!name.surname && kind !== "partner") name.surname = me.surname;
      relative = { new: { ...emptyEdit(), ...name, sex } };
    }
    if (kind === "parent") await apply(() => tree.linkParent(me.id, relative));
    if (kind === "partner") await apply(() => tree.linkPartner(me.id, relative));
    if (kind === "child") await apply(() => tree.linkChild(me.id, relative, choice.family));
  }

  function unlink(family: string, personId: string) {
    apply(() => tree.unlink(family, personId));
  }

  async function confirmQuit() {
    const choice = await askUnsaved();
    if (choice === "cancel") return;
    if (choice === "save" && !(await saveTree())) return;
    await invoke("quit_confirmed");
  }

  const actions: Record<string, () => unknown> = {
    new: newTree,
    open: openTree,
    save: saveTree,
    "save-as": saveTreeAs,
    "export-551": exportTree,
    "export-image": exportImage,
    undo,
    redo,
    "view-person": () => showView("person"),
    "view-pedigree": () => showView("pedigree"),
    "view-tree": () => showView("tree"),
    back: () => goHistory(-1),
    forward: () => goHistory(1),
    "view-logs": () => viewLogs(),
    "report-problem": () => reportProblem(),
  };

  /** Shortcuts. On macOS the File and Edit menus handle these; elsewhere the window does. */
  function onkeydown(event: KeyboardEvent) {
    const mod = isMac ? event.metaKey : event.ctrlKey;
    // Alt+Left and Alt+Right go back and forward on Windows and Linux.
    if (!isMac && event.altKey && !event.ctrlKey && snap.open && !inTextField()) {
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        goHistory(event.key === "ArrowLeft" ? -1 : 1);
      }
      return;
    }
    if (!mod || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === "f" && snap.open) {
      event.preventDefault();
      searchInput?.focus();
      searchInput?.select();
      return;
    }
    if (isMac) return;
    const map: Record<string, string> = {
      n: "new",
      o: "open",
      s: event.shiftKey ? "save-as" : "save",
      z: event.shiftKey ? "redo" : "undo",
      y: "redo",
      "1": "view-person",
      "2": "view-pedigree",
      "3": "view-tree",
    };
    const action = map[key];
    if (!action) return;
    if ((action === "undo" || action === "redo") && inTextField()) return;
    event.preventDefault();
    actions[action]();
  }

  onMount(() => {
    installErrorLogging();
    getAppInfo().then((i) => (info = i));
    tree.state().then(take);
    const offMenu = listen<string>("menu", (event) => actions[event.payload]?.());
    const offQuit = listen("confirm-quit", () => confirmQuit());
    return () => {
      offMenu.then((f) => f());
      offQuit.then((f) => f());
    };
  });

  async function checkForUpdates() {
    if (checking || !info) return;
    checking = true;
    log("info", "update", "Update check started");
    try {
      const result = await check(info.version);
      log("info", "update", `Update check finished: ${result.kind}, latest ${result.latest}`);
      if (result.kind === "newer") newerVersion = displayVersion(result.latest);
      updateResult = result;
      updateError = null;
    } catch (e) {
      const message =
        e instanceof UpdateError ? e.message : `The check failed: ${(e as Error).message ?? e}`;
      log("warning", "update", `Update check failed: ${message}`);
      updateResult = null;
      updateError = message;
    } finally {
      checking = false;
    }
    updateDialog.showModal();
  }

  async function openReleasePage() {
    const url = updateResult?.url ?? RELEASES_PAGE;
    updateDialog.close();
    await openInBrowser(url).catch((e) => log("error", "update", `Could not open browser: ${e}`));
  }

  async function viewLogs() {
    if (!info) return;
    log("info", "logs", "View Logs selected");
    try {
      await revealLogFile(info);
    } catch (e) {
      log("warning", "logs", `Could not show the log file: ${e}`);
      logsFallbackError = String(e);
      copied = false;
      logsDialog.showModal();
    }
  }

  async function copyLogPath() {
    if (!info) return;
    await navigator.clipboard.writeText(info.logFile);
    copied = true;
  }

  async function reportProblem() {
    if (!info) return;
    log("info", "feedback", "Report a Problem selected");
    await openInBrowser(reportProblemUrl(info.version, info.os)).catch((e) =>
      log("error", "feedback", `Could not open browser: ${e}`),
    );
  }

  function closeOnBackdrop(event: MouseEvent) {
    const dialog = event.currentTarget as HTMLDialogElement;
    if (event.target === dialog) dialog.close();
  }
</script>

<div class="shell">
  <main class="content">
    {#if info?.dataDirError}
      <div class="notice" role="alert">
        <strong>Heritara can't save its settings next to the app.</strong>
        Move Heritara to a folder you can change, for example Applications or Documents, then open it
        again. Folder: <code>{info.dataDir}</code>
      </div>
    {/if}

    {#if banner}
      <div class="banner" class:error={banner.kind === "error"} role="status">
        <span>{banner.text}</span>
        {#if banner.undo && snap.undoLabel}
          <button class="btn quiet" onclick={undo}>Undo</button>
        {/if}
        <button class="close" aria-label="Dismiss" onclick={() => (banner = null)}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
        </button>
      </div>
    {/if}

    {#if snap.upgrade}
      <div class="banner upgrade" role="status">
        <span>
          <strong>{snap.upgrade.sourceName}</strong> is a GEDCOM {snap.upgrade.fromVersion} file. Heritara
          converted it to GEDCOM 7. The original file is not changed.
        </span>
        <button class="btn quiet" onclick={() => upgradeDialog.showModal()}>What Changed</button>
        <button class="btn primary" onclick={saveTreeAs}>Save as GEDCOM 7…</button>
      </div>
    {/if}

    {#if !snap.open}
      <section class="empty">
        <svg class="glyph" viewBox="0 0 64 64" aria-hidden="true">
          <circle cx="32" cy="12" r="6" />
          <circle cx="14" cy="50" r="6" />
          <circle cx="32" cy="50" r="6" />
          <circle cx="50" cy="50" r="6" />
          <path d="M32 18v14M14 44V32h36v12M32 32v12" />
        </svg>
        <h1>Start your family tree</h1>
        <p>
          Heritara keeps your tree in a standard GEDCOM 7 file that other genealogy apps can open.
          It also opens older GEDCOM 5.5 and 5.5.1 files and converts them.
        </p>
        <div class="start">
          <button class="btn primary" onclick={newTree}>New Tree</button>
          <button class="btn" onclick={openTree}>Open Tree…</button>
        </div>
      </section>
    {:else}
      <div class="workspace">
        <PeopleList
          people={snap.people}
          {selectedId}
          bind:query
          bind:searchInput
          onselect={select}
          onadd={addAndEdit}
        />
        <div class="detail">
          {#if view === "tree" && snap.people.length > 0}
            <FamilyTreeView
              bind:this={treeView}
              snapshot={snap}
              onexportimage={exportImage}
              {selectedId}
              onselect={select}
              onedit={(id) => {
                select(id);
                showView("person");
              }}
            />
          {:else if selected && view === "pedigree"}
            <PedigreeView
              bind:this={pedigreeView}
              snapshot={snap}
              onexportimage={exportImage}
              rootId={selected.id}
              bind:generations
              {canBack}
              {canForward}
              onfocus={select}
              onedit={(id) => {
                select(id);
                showView("person");
              }}
              onaddparent={addParentFromChart}
              onback={() => goHistory(-1)}
              onforward={() => goHistory(1)}
            />
          {:else if selected}
            {#key selected.id}
              <PersonEditor
                snapshot={snap}
                person={selected}
                bind:givenInput
                onupdate={updatePerson}
                onselect={select}
                onadd={(kind) => addRelative(kind)}
                onunlink={unlink}
                onmarriage={setMarriage}
                ondelete={deletePerson}
              />
            {/key}
          {:else if snap.people.length === 0}
            <section class="empty">
              <h1>This tree is empty</h1>
              <p>Add yourself or the person you know most about, then add their family.</p>
              <div class="start">
                <button class="btn primary" onclick={addAndEdit}>Add Person</button>
              </div>
            </section>
          {:else}
            <section class="empty">
              <p>
                {view === "pedigree"
                  ? "Select someone in the list to see their ancestors."
                  : "Select someone in the list, or add a new person."}
              </p>
            </section>
          {/if}
        </div>
      </div>
    {/if}
  </main>

  <header class="bar">
    <div class="title">
      <span class="name">Heritara</span>
      {#if info}
        <button
          class="version"
          class:newer={newerVersion !== null}
          title={versionTooltip}
          aria-label={`Version ${version}`}
          aria-describedby="version-desc"
          disabled={checking}
          onclick={checkForUpdates}
        >
          {checking ? "checking…" : version}
        </button>
        <span id="version-desc" hidden>Check GitHub for a newer release.</span>
      {/if}
      {#if snap.open}
        <span class="file" title={snap.path ?? "Not saved yet"}>
          <span class="sep" aria-hidden="true">/</span>
          {treeName(snap)}
          {#if snap.dirty}<span class="edited">Edited</span>{/if}
        </span>
      {/if}
    </div>
    <div class="tools">
      {#if snap.open}
        <div class="views" role="radiogroup" aria-label="View">
          <button
            role="radio"
            aria-checked={view === "person"}
            class:on={view === "person"}
            title={`Person (${isMac ? "⌘" : "Ctrl+"}1)`}
            onclick={() => showView("person")}
          >
            Person
          </button>
          <button
            role="radio"
            aria-checked={view === "pedigree"}
            class:on={view === "pedigree"}
            title={`Pedigree (${isMac ? "⌘" : "Ctrl+"}2)`}
            onclick={() => showView("pedigree")}
          >
            Pedigree
          </button>
          <button
            role="radio"
            aria-checked={view === "tree"}
            class:on={view === "tree"}
            title={`Family Tree (${isMac ? "⌘" : "Ctrl+"}3)`}
            onclick={() => showView("tree")}
          >
            Tree
          </button>
        </div>
        <button class="btn quiet" onclick={newTree}>New</button>
        <button class="btn quiet" onclick={openTree}>Open…</button>
        <button class="btn" disabled={!snap.dirty && !!snap.path} onclick={saveTree}>Save</button>
        <button
          class="btn quiet"
          title="Export as GEDCOM 5.5.1, for genealogy apps that can't open GEDCOM 7 yet"
          onclick={exportTree}
        >
          Export GEDCOM…
        </button>
      {/if}
      <button
        class="icon-btn"
        title="Settings"
        aria-label="Settings"
        onclick={() => settingsDialog.showModal()}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path
            d="M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm7.4-2.1.1-1.4-.1-1.4 2-1.6-2-3.4-2.4 1a7.6 7.6 0 0 0-2.4-1.4L14.2 2h-4l-.4 2.6a7.6 7.6 0 0 0-2.4 1.4L5 5 3 8.5l2 1.6L4.9 12l.1 1.4-2 1.6L5 18.5l2.4-1a7.6 7.6 0 0 0 2.4 1.4l.4 2.6h4l.4-2.6a7.6 7.6 0 0 0 2.4-1.4l2.4 1 2-3.4-2-1.6Z"
          />
        </svg>
      </button>
    </div>
  </header>
</div>

<svelte:window {onkeydown} />

<PersonPicker bind:this={picker} people={snap.people} />

<ExportImage bind:this={exportImageDialog} onresult={(text, kind) => (banner = { text, kind })} />

<dialog
  bind:this={unsavedDialog}
  aria-labelledby="unsaved-title"
  oncancel={(e) => {
    e.preventDefault();
    answerUnsaved("cancel");
  }}
>
  <h2 id="unsaved-title">Save changes to “{treeName(snap)}”?</h2>
  <p>Your changes will be lost if you don't save them.</p>
  <div class="actions split">
    <button class="btn" onclick={() => answerUnsaved("discard")}>Don't Save</button>
    <span>
      <button class="btn" onclick={() => answerUnsaved("cancel")}>Cancel</button>
      <!-- svelte-ignore a11y_autofocus -->
      <button class="btn primary" autofocus onclick={() => answerUnsaved("save")}>Save</button>
    </span>
  </div>
</dialog>

<dialog bind:this={upgradeDialog} onclick={closeOnBackdrop} aria-labelledby="upgrade-title">
  <h2 id="upgrade-title">Converted to GEDCOM 7</h2>
  {#if snap.upgrade}
    <p>
      “{snap.upgrade.sourceName}” uses GEDCOM {snap.upgrade.fromVersion}. Heritara made these
      changes to the open copy. Nothing is deleted: data GEDCOM 7 has no place for is kept as an
      extension tag or a phrase.
    </p>
    {#if snap.upgrade.changes.length > 0}
      <ul class="changes">
        {#each snap.upgrade.changes as change, i (i)}
          <li>{change}</li>
        {/each}
      </ul>
    {:else}
      <p class="hint">Only the version number in the header changed.</p>
    {/if}
    <p class="hint">
      Save as GEDCOM 7 writes a new file. Keep the original if another app still needs GEDCOM
      {snap.upgrade.fromVersion}.
    </p>
  {/if}
  <div class="actions">
    <button class="btn" onclick={() => upgradeDialog.close()}>Close</button>
    <!-- svelte-ignore a11y_autofocus -->
    <button
      class="btn primary"
      autofocus
      onclick={() => {
        upgradeDialog.close();
        saveTreeAs();
      }}
    >
      Save as GEDCOM 7…
    </button>
  </div>
</dialog>

<dialog bind:this={settingsDialog} onclick={closeOnBackdrop} aria-labelledby="settings-title">
  <h2 id="settings-title">Settings</h2>
  <section class="row">
    <div>
      <div class="label">Log file</div>
      <div class="hint">
        Records what Heritara does, to help fix problems. It stays on this computer.
      </div>
    </div>
    <button
      class="btn"
      title={info ? `Show the log file in ${fileManagerName(info.platform)}` : ""}
      onclick={viewLogs}
    >
      View Logs
    </button>
  </section>
  <section class="row">
    <div>
      <div class="label">Something wrong?</div>
      <div class="hint">
        Opens a bug report on GitHub with your version filled in. Needs a free GitHub account.
      </div>
    </div>
    <button class="btn" onclick={reportProblem}>Report a Problem…</button>
  </section>
  <div class="actions">
    <button class="btn primary" onclick={() => settingsDialog.close()}>Done</button>
  </div>
</dialog>

<dialog bind:this={updateDialog} onclick={closeOnBackdrop} aria-labelledby="update-title">
  <h2 id="update-title">Check for updates</h2>
  {#if updateResult}
    {@const text = summary(updateResult)}
    <p class="headline">{text.headline}</p>
    <p>{text.detail}</p>
    {#if offersReleasePage(updateResult) && updateResult.notes}
      <details>
        <summary>Release notes</summary>
        <pre>{updateResult.notes}</pre>
      </details>
    {/if}
    <div class="actions">
      <button class="btn" onclick={() => updateDialog.close()}>Close</button>
      {#if offersReleasePage(updateResult)}
        <!-- svelte-ignore a11y_autofocus -->
        <button class="btn primary" autofocus onclick={openReleasePage}>Open release page</button>
      {/if}
    </div>
  {:else if updateError}
    <p class="headline warning">{updateError}</p>
    <div class="actions">
      <button class="btn primary" onclick={() => updateDialog.close()}>Close</button>
    </div>
  {/if}
</dialog>

<dialog bind:this={logsDialog} onclick={closeOnBackdrop} aria-labelledby="logs-title">
  <h2 id="logs-title">View Logs</h2>
  <p>Heritara could not open the folder. The log file is here:</p>
  <code class="path">{info?.logFile}</code>
  {#if logsFallbackError}<p class="hint">{logsFallbackError}</p>{/if}
  <div class="actions">
    <button class="btn" onclick={copyLogPath}>{copied ? "Copied" : "Copy Path"}</button>
    <button class="btn primary" onclick={() => logsDialog.close()}>Close</button>
  </div>
</dialog>

<style>
  /* The header comes after the content in the page so the version button is last in tab order. */
  .shell {
    display: grid;
    grid-template-rows: auto 1fr;
    grid-template-areas: "bar" "content";
    height: 100vh;
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .tools .btn {
    padding: 4px 12px;
  }

  .tools .icon-btn {
    margin-left: 8px;
  }

  .views {
    display: inline-flex;
    margin-right: 12px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
  }

  .views button {
    min-height: 26px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .views button.on {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--border);
  }

  .file {
    display: inline-flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .sep {
    color: var(--border);
  }

  .edited {
    font-size: 12px;
    color: var(--text-muted);
  }

  .workspace {
    flex: 1;
    display: grid;
    grid-template-columns: 264px 1fr;
    min-height: 0;
  }

  .detail {
    overflow: auto;
    min-height: 0;
  }

  .start {
    display: flex;
    justify-content: center;
    gap: 8px;
    margin-top: 20px;
  }

  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px 8px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--selected);
  }

  .banner.error {
    background: var(--warning-bg);
    border-color: var(--warning-border);
  }

  .banner span {
    flex: 1;
  }

  .changes {
    margin: 0 0 12px;
    padding-left: 20px;
    max-height: 50vh;
    overflow: auto;
  }

  .changes li {
    margin-bottom: 4px;
  }

  .close {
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

  .close:hover {
    background: var(--surface-hover);
  }

  .close svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .actions.split {
    justify-content: space-between;
  }

  .actions.split span {
    display: flex;
    gap: 8px;
  }

  .bar {
    grid-area: bar;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 16px;
    background: var(--surface);
    border-bottom: 1px solid var(--border);
  }

  .title {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .name {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }

  .version {
    border: 0;
    background: none;
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 12px;
    color: var(--text-muted);
    cursor: pointer;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .version:hover:not(:disabled) {
    background: var(--surface-hover);
  }

  .version:disabled {
    cursor: default;
  }

  .version.newer {
    color: var(--accent);
    font-weight: 600;
  }

  .icon-btn {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }

  .icon-btn:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .icon-btn svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linejoin: round;
  }

  .content {
    grid-area: content;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }

  .content > .empty {
    overflow: auto;
  }

  .notice {
    max-width: 640px;
    margin: 16px auto;
    padding: 12px 16px;
    border: 1px solid var(--warning-border);
    background: var(--warning-bg);
    border-radius: var(--radius);
  }

  .notice code {
    word-break: break-all;
  }

  .empty {
    max-width: 420px;
    margin: 12vh auto 0;
    text-align: center;
  }

  .glyph {
    width: 56px;
    height: 56px;
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
    opacity: 0.7;
  }

  .empty h1 {
    margin: 16px 0 4px;
    font-size: 18px;
    font-weight: 600;
  }

  .empty p {
    margin: 0;
    color: var(--text-muted);
  }

  dialog {
    width: min(480px, calc(100vw - 32px));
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

  dialog h2 {
    margin: 0 0 12px;
    font-size: 16px;
    font-weight: 600;
  }

  dialog p {
    margin: 0 0 8px;
  }

  .headline {
    font-weight: 600;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 0;
    border-top: 1px solid var(--border);
  }

  .label {
    font-weight: 500;
  }

  .hint {
    font-size: 12px;
    color: var(--text-muted);
  }

  .row .btn {
    flex-shrink: 0;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }

  details {
    margin-top: 8px;
  }

  pre {
    max-height: 200px;
    overflow: auto;
    white-space: pre-wrap;
    font: inherit;
    font-size: 13px;
    color: var(--text-muted);
  }

  .path {
    display: block;
    padding: 8px;
    border-radius: 6px;
    background: var(--surface-hover);
    font-size: 12px;
    word-break: break-all;
  }
</style>
