<script lang="ts">
  export let workspaceName = "Untitled.tinylogic";
  export let workspaceDirty = false;
  export let busy = false;
  export let onNew: () => void | Promise<void>;
  export let onOpen: () => void | Promise<void>;
  export let onSave: () => void | Promise<void>;
  export let onSaveAs: () => void | Promise<void>;
  export let onImportLogic: () => void | Promise<void>;
  export let onExportLogic: () => void | Promise<void>;
  export let onExportReport: () => void | Promise<void>;
  export let onExportTruthTable: () => void | Promise<void>;
  export let onExportFuzzy: () => void | Promise<void>;

  let moreMenu: HTMLDetailsElement;
  let moreSummary: HTMLElement;

  function closeMoreMenu(restoreFocus = false): void {
    if (moreMenu === undefined || !moreMenu.open) return;
    moreMenu.open = false;
    if (restoreFocus) moreSummary?.focus();
  }

  function runMenuAction(action: () => void | Promise<void>): void {
    closeMoreMenu();
    void action();
  }

  function closeOnOutsidePointer(event: PointerEvent): void {
    if (!(event.target instanceof Node) || moreMenu?.contains(event.target)) return;
    closeMoreMenu();
  }

  function closeOnEscape(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !moreMenu?.open) return;
    event.preventDefault();
    closeMoreMenu(true);
  }
</script>

<svelte:window onpointerdown={closeOnOutsidePointer} onkeydown={closeOnEscape} />

<div class="file-actions" aria-label="Workspace file actions">
  <div class="workspace-name" title={workspaceName}>
    <span>{workspaceName}</span>
    {#if workspaceDirty}<strong class="unsaved-state" aria-label="Workspace has unsaved changes">Unsaved</strong>{/if}
  </div>
  <button type="button" disabled={busy} onclick={() => void onNew()}>New</button>
  <button type="button" disabled={busy} onclick={() => void onOpen()}>Open</button>
  <button type="button" class="primary" disabled={busy} onclick={() => void onSave()}>Save</button>
  <details bind:this={moreMenu}>
    <summary bind:this={moreSummary} aria-label="More file actions">More</summary>
    <div class="file-menu">
      <button type="button" disabled={busy} onclick={() => runMenuAction(onSaveAs)}>Save As…</button>
      <hr />
      <button type="button" disabled={busy} onclick={() => runMenuAction(onImportLogic)}>Import logic…</button>
      <button type="button" disabled={busy} onclick={() => runMenuAction(onExportLogic)}>Export logic…</button>
      <hr />
      <button type="button" disabled={busy} onclick={() => runMenuAction(onExportReport)}>Export report…</button>
      <button type="button" disabled={busy} onclick={() => runMenuAction(onExportTruthTable)}>Export truth table CSV…</button>
      <button type="button" disabled={busy} onclick={() => runMenuAction(onExportFuzzy)}>Export fuzzy sample CSV…</button>
    </div>
  </details>
</div>

<style>
  .file-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .workspace-name {
    display: flex;
    gap: 0.3rem;
    align-items: center;
    max-width: 21rem;
    margin-right: 0.15rem;
    color: var(--text-muted);
    font-size: 0.78rem;
  }
  .workspace-name span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .unsaved-state {
    flex: 0 0 auto;
    padding: 0.16rem 0.42rem;
    border: 1px solid color-mix(in srgb, var(--warning) 45%, var(--border));
    border-radius: 999px;
    color: var(--warning);
    background: var(--warning-soft);
    font-size: 0.68rem;
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  details { position: relative; }
  summary {
    display: grid;
    min-height: 2.25rem;
    padding: 0.42rem 0.72rem;
    place-items: center;
    border: 1px solid var(--border-strong);
    border-radius: 0.38rem;
    background: var(--surface-raised);
    cursor: pointer;
    font-weight: 650;
    list-style: none;
  }
  summary::-webkit-details-marker { display: none; }
  .file-menu {
    position: absolute;
    z-index: 30;
    top: calc(100% + 0.35rem);
    right: 0;
    display: grid;
    width: 16rem;
    gap: 0.22rem;
    padding: 0.45rem;
    border: 1px solid var(--border);
    border-radius: 0.55rem;
    background: var(--surface-raised);
    box-shadow: 0 0.8rem 2rem rgb(0 0 0 / 20%);
  }
  .file-menu button { text-align: left; }
  hr { width: 100%; margin: 0.2rem 0; border: 0; border-top: 1px solid var(--border); }
</style>
