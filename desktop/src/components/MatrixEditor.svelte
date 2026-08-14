<script lang="ts">
  import { tick } from "svelte";
  import {
    editorCellKey,
    highlightedEditorCoordinate,
    type EditorOperator,
    type EditorValueKey,
  } from "../ui-state";
  import type { EditorSnapshotDto, LogicSummaryDto, MatrixCoordinateDto } from "../types";

  export let snapshot: EditorSnapshotDto | null;
  export let logics: LogicSummaryDto[];
  export let busy: boolean;
  export let errorMessage: string | null;
  export let advanced = false;
  export let focusCoordinate: MatrixCoordinateDto | null = null;
  export let synthesizedCoordinates: MatrixCoordinateDto[] = [];
  export let workspaceDirty = false;
  export let canUndo = false;
  export let canRedo = false;
  export let onNew: (id: string, name: string) => Promise<void>;
  export let onClone: (logicId: string) => Promise<void>;
  export let onMetadata: (id: string | null, name: string | null) => Promise<void>;
  export let onAddValue: (name: string) => Promise<void>;
  export let onRemoveValue: (key: EditorValueKey) => Promise<void>;
  export let onRenameValue: (key: EditorValueKey, name: string) => Promise<void>;
  export let onReorderValue: (key: EditorValueKey, position: number) => Promise<void>;
  export let onDesignated: (key: EditorValueKey, designated: boolean) => Promise<void>;
  export let onConstant: (
    constant: "false" | "true",
    valueKey: EditorValueKey | null,
  ) => Promise<void>;
  export let onCell: (
    operator: EditorOperator,
    row: EditorValueKey,
    column: EditorValueKey | null,
    output: EditorValueKey | null,
  ) => Promise<void>;
  export let onClearOperator: (operator: EditorOperator) => Promise<void>;
  export let onOpenSynthesis: () => void;
  export let onUseCustom: () => Promise<void>;
  export let onUndo: () => Promise<void>;
  export let onRedo: () => Promise<void>;

  let newId = "custom-logic";
  let newName = "Custom finite logic";
  let newValueName = "";
  let cloneLogicId = "k3";
  let activeOperator: EditorOperator = "not";
  let selectedFocusCellKey: string | null = null;

  const operators: Array<{ id: EditorOperator; label: string }> = [
    { id: "not", label: "NOT" },
    { id: "and", label: "AND" },
    { id: "or", label: "OR" },
    { id: "implies", label: "→" },
    { id: "iff", label: "↔" },
  ];

  $: cloneableLogics = logics.filter((logic) => !logic.boolean && !logic.custom);
  $: invalidCell = snapshot?.validation.error?.matrix;
  $: invalidCellKey = highlightedEditorCoordinate(invalidCell);
  $: focusCellKey = highlightedEditorCoordinate(focusCoordinate);
  $: if (
    focusCoordinate !== null &&
    focusCellKey !== null &&
    focusCellKey !== selectedFocusCellKey
  ) {
    activeOperator = focusCoordinate.operator;
    selectedFocusCellKey = focusCellKey;
    void focusRequestedCell(focusCoordinate);
  }
  $: synthesizedCellKeys = new Set(
    synthesizedCoordinates
      .map((coordinate) => highlightedEditorCoordinate(coordinate))
      .filter((key): key is string => key !== null),
  );

  function selectedKey(event: Event): EditorValueKey | null {
    const value = (event.currentTarget as HTMLSelectElement).value;
    return value === "" ? null : Number(value);
  }

  function selectedText(event: Event): string {
    return (event.currentTarget as HTMLInputElement).value;
  }

  function checked(event: Event): boolean {
    return (event.currentTarget as HTMLInputElement).checked;
  }

  async function focusRequestedCell(coordinate: MatrixCoordinateDto): Promise<void> {
    await tick();
    const id = coordinate.operator === "not"
      ? `not-${coordinate.row}`
      : `${coordinate.operator}-${coordinate.row}-${coordinate.column}`;
    document.getElementById(id)?.focus();
  }

  function unaryOutput(row: EditorValueKey): EditorValueKey | null {
    return snapshot?.matrices.not.find((cell) => cell.row === row)?.output ?? null;
  }

  function binaryOutput(
    operator: Exclude<EditorOperator, "not">,
    row: EditorValueKey,
    column: EditorValueKey,
  ): EditorValueKey | null {
    return (
      snapshot?.matrices[operator].find(
        (cell) => cell.row === row && cell.column === column,
      )?.output ?? null
    );
  }

  async function createDraft(): Promise<void> {
    await onNew(newId, newName);
  }

  async function addValue(): Promise<void> {
    const name = newValueName.trim();
    if (name === "") return;
    await onAddValue(name);
    newValueName = "";
  }
</script>

<div class="editor-shell" aria-busy={busy}>
  <details class="editor-toolbar" open={snapshot === null}>
    <summary id="editor-start-heading">{snapshot === null ? "Create or clone a finite logic" : "New / Clone…"}</summary>
    <div class="creation-grid">
      <form onsubmit={(event) => { event.preventDefault(); void createDraft(); }}>
        <label>
          Draft ID
          <input bind:value={newId} required />
        </label>
        <label>
          Draft name
          <input bind:value={newName} required />
        </label>
        <button type="submit" disabled={busy}>New empty logic</button>
      </form>
      <form onsubmit={(event) => { event.preventDefault(); void onClone(cloneLogicId); }}>
        <label>
          Built-in logic
          <select bind:value={cloneLogicId}>
            {#each cloneableLogics as logic}
              <option value={logic.logicId}>{logic.name}</option>
            {/each}
          </select>
        </label>
        <button type="submit" disabled={busy || cloneableLogics.length === 0}>Edit a copy</button>
      </form>
    </div>
  </details>

  {#if errorMessage !== null}
    <div class="alert error" role="alert">{errorMessage}</div>
  {/if}

  {#if snapshot === null}
    <div class="empty-state">
      <h3>No editable logic yet</h3>
      <p>Create an empty draft or clone a built-in. Runtime logics remain immutable.</p>
    </div>
  {:else}
    <div class="editor-statebar" aria-label="Draft and workspace state">
      <div class="state-labels">
        {#if snapshot.applyState === "unappliedChanges"}<span class="draft-state">Draft has unapplied changes</span>{/if}
        {#if workspaceDirty}<span class="workspace-state">Workspace has unsaved changes</span>{/if}
      </div>
      <div class="history-actions">
        <button type="button" disabled={busy || !canUndo} title="Undo draft edit (Ctrl+Z)" onclick={() => void onUndo()}>Undo</button>
        <button type="button" disabled={busy || !canRedo} title="Redo draft edit (Ctrl+Y or Ctrl+Shift+Z)" onclick={() => void onRedo()}>Redo</button>
      </div>
    </div>
    <section class="editor-meta" aria-labelledby="editor-meta-heading">
      <div class="section-heading">
        <div>
          <p class="eyebrow">Draft metadata</p>
          <h3 id="editor-meta-heading">{snapshot.name}</h3>
        </div>
        <div
          class:valid={snapshot.validation.valid}
          class:invalid={!snapshot.validation.valid}
          class="validation-status"
          role="status"
        >
          {snapshot.validation.valid ? "Definition valid" : "Definition incomplete or invalid"}
        </div>
      </div>
      {#if snapshot.validation.error !== undefined}
        <p class="validation-detail">{snapshot.validation.error.message}</p>
      {/if}
      <p class="apply-state" data-state={snapshot.applyState}>
        {snapshot.applyState === "applied"
          ? `Applied revision ${snapshot.draftRevision}`
          : snapshot.applyState === "unappliedChanges"
            ? `Unapplied changes · draft revision ${snapshot.draftRevision}, active revision ${snapshot.activeRevision}`
            : "Not yet applied"}
      </p>
      <div class="metadata-grid">
        <label>
          Logic ID
          <input
            value={snapshot.id}
            onchange={(event) => void onMetadata(selectedText(event), null)}
            disabled={busy}
          />
        </label>
        <label>
          Display name
          <input
            value={snapshot.name}
            onchange={(event) => void onMetadata(null, selectedText(event))}
            disabled={busy}
          />
        </label>
        <label>
          false constant
          <select
            value={snapshot.falseValue ?? ""}
            onchange={(event) => void onConstant("false", selectedKey(event))}
            disabled={busy}
          >
            <option value="">Incomplete</option>
            {#each snapshot.values as value}
              <option value={value.key}>{value.name}</option>
            {/each}
          </select>
        </label>
        <label>
          true constant
          <select
            value={snapshot.trueValue ?? ""}
            onchange={(event) => void onConstant("true", selectedKey(event))}
            disabled={busy}
          >
            <option value="">Incomplete</option>
            {#each snapshot.values as value}
              <option value={value.key}>{value.name}</option>
            {/each}
          </select>
        </label>
      </div>
    </section>

    <section aria-labelledby="truth-values-heading">
      <div class="section-heading">
        <div>
          <p class="eyebrow">Domain</p>
          <h3 id="truth-values-heading">Truth values</h3>
        </div>
        <span>{snapshot.values.length} values · optimized for 2–6</span>
      </div>
      <form class="add-value" onsubmit={(event) => { event.preventDefault(); void addValue(); }}>
        <label>
          New truth-value name
          <input bind:value={newValueName} placeholder="e.g. U" />
        </label>
        <button type="submit" disabled={busy || newValueName.trim() === ""}>Add value</button>
      </form>
      <div class="value-list">
        {#each snapshot.values as value, index (value.key)}
          <article>
            {#if advanced}<span class="key-label">key {value.key}</span>{/if}
            <label>
              Name
              <input
                value={value.name}
                onchange={(event) => void onRenameValue(value.key, selectedText(event))}
                disabled={busy}
              />
            </label>
            <label class="designation-control">
              <input
                type="checkbox"
                checked={value.designated}
                onchange={(event) => void onDesignated(value.key, checked(event))}
                disabled={busy}
              />
              Designated
            </label>
            <div class="reorder-controls" aria-label={`Reorder ${value.name}`}>
              <button
                type="button"
                title="Move up"
                aria-label={`Move ${value.name} up`}
                disabled={busy || index === 0}
                onclick={() => void onReorderValue(value.key, index - 1)}
              >↑</button>
              <button
                type="button"
                title="Move down"
                aria-label={`Move ${value.name} down`}
                disabled={busy || index + 1 === snapshot.values.length}
                onclick={() => void onReorderValue(value.key, index + 1)}
              >↓</button>
            </div>
            <button
              type="button"
              class="danger-button"
              disabled={busy}
              onclick={() => void onRemoveValue(value.key)}
            >Remove</button>
          </article>
        {/each}
      </div>
    </section>

    <section aria-labelledby="matrix-heading">
      <div class="section-heading">
        <div>
          <p class="eyebrow">Truth functions</p>
          <h3 id="matrix-heading">Operation matrices</h3>
        </div>
        <span>{advanced ? "Outputs refer to stable keys" : "Incomplete cells can be synthesized"}</span>
      </div>
      <div class="subtabs" aria-label="Matrix operator">
        {#each operators as operator}
          <button
            type="button"
            aria-pressed={activeOperator === operator.id}
            class:active={activeOperator === operator.id}
            onclick={() => (activeOperator = operator.id)}
          >{operator.label}</button>
        {/each}
      </div>
      <div class="matrix-actions">
        <button type="button" disabled={busy} onclick={() => void onClearOperator(activeOperator)}>Clear selected operator</button>
        <button type="button" class="primary" disabled={busy} onclick={onOpenSynthesis}>Synthesize missing cells</button>
        <span><i class="cell-swatch missing"></i> missing <i class="cell-swatch synthesized"></i> synthesized candidate</span>
      </div>

      <div class="matrix-scroll" aria-label={`${activeOperator} matrix`}>
        {#if activeOperator === "not"}
          <table>
            <caption>NOT: one output for each input</caption>
            <thead><tr><th scope="col">Input</th><th scope="col">Result</th></tr></thead>
            <tbody>
              {#each snapshot.values as row (row.key)}
                {@const cellKey = editorCellKey("not", row.key, null)}
                <tr class:invalid-cell={invalidCellKey === cellKey} class:trace-cell={focusCellKey === cellKey} class:synthesized-cell={synthesizedCellKeys.has(cellKey)}>
                  <th scope="row">{row.name} {#if advanced}<small>#{row.key}</small>{/if}</th>
                  <td>
                    <label class="visually-hidden" for={`not-${row.key}`}>NOT {row.name} result</label>
                    <select
                      id={`not-${row.key}`}
                      value={unaryOutput(row.key) ?? ""}
                      aria-invalid={invalidCellKey === cellKey}
                      onchange={(event) =>
                        void onCell("not", row.key, null, selectedKey(event))}
                      disabled={busy}
                    >
                      <option value="">Incomplete</option>
                      {#each snapshot.values as output}
                        <option value={output.key}>{output.name}</option>
                      {/each}
                    </select>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <table>
            <caption>{activeOperator.toUpperCase()}: row input × column input</caption>
            <thead>
              <tr><th scope="col">Left \ Right</th>
                {#each snapshot.values as column}<th scope="col">{column.name}</th>{/each}
              </tr>
            </thead>
            <tbody>
              {#each snapshot.values as row (row.key)}
                <tr>
                  <th scope="row">{row.name}</th>
                  {#each snapshot.values as column (column.key)}
                    {@const cellKey = editorCellKey(activeOperator, row.key, column.key)}
                    <td class:invalid-cell={invalidCellKey === cellKey} class:trace-cell={focusCellKey === cellKey} class:synthesized-cell={synthesizedCellKeys.has(cellKey)}>
                      <label class="visually-hidden" for={`${activeOperator}-${row.key}-${column.key}`}>
                        {row.name} {activeOperator} {column.name} result
                      </label>
                      <select
                        id={`${activeOperator}-${row.key}-${column.key}`}
                        value={binaryOutput(activeOperator, row.key, column.key) ?? ""}
                        aria-invalid={invalidCellKey === cellKey}
                        onchange={(event) =>
                          void onCell(activeOperator, row.key, column.key, selectedKey(event))}
                        disabled={busy}
                      >
                        <option value="">Incomplete</option>
                        {#each snapshot.values as output}
                          <option value={output.key}>{output.name}</option>
                        {/each}
                      </select>
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </div>
    </section>

    <section class="use-custom" aria-labelledby="use-custom-heading">
      <div>
        <h3 id="use-custom-heading">Apply this draft</h3>
        <p>The currently active custom logic remains immutable until this explicit apply succeeds.</p>
        <p class="save-distinction"><strong>Apply</strong> changes runtime semantics. <strong>Save</strong> writes the workspace; neither action performs the other.</p>
      </div>
      <button
        type="button"
        class="primary"
        disabled={busy || !snapshot.validation.valid}
        onclick={() => void onUseCustom()}
      >{snapshot.applyState === "applied" ? "Reapply custom logic" : "Apply custom logic"}</button>
    </section>
  {/if}
</div>

<style>
  .editor-shell,
  .value-list {
    display: grid;
    gap: 0.8rem;
  }

  section,
  .empty-state,
  .editor-toolbar {
    padding: 1rem;
    border: 1px solid var(--border);
    border-radius: 0.65rem;
    background: var(--surface);
  }

  .editor-toolbar > summary {
    cursor: pointer;
    font-weight: 800;
  }

  .editor-statebar,
  .state-labels,
  .history-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
  }

  .editor-statebar {
    justify-content: space-between;
    padding: 0.55rem 0.7rem;
    border: 1px solid var(--border);
    border-radius: 0.55rem;
    background: var(--surface-raised);
  }

  .draft-state,
  .workspace-state {
    padding: 0.28rem 0.5rem;
    border-radius: 999px;
    font-size: 0.76rem;
    font-weight: 750;
  }

  .draft-state {
    color: var(--warning);
    background: var(--warning-soft);
  }

  .workspace-state {
    color: var(--accent);
    background: var(--accent-soft);
  }

  h3,
  p {
    margin: 0;
  }

  .creation-grid,
  .metadata-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr));
    gap: 0.7rem;
    margin-top: 0.8rem;
  }

  .creation-grid form,
  .add-value,
  .section-heading,
  .use-custom {
    display: flex;
    align-items: end;
    justify-content: space-between;
    gap: 0.7rem;
  }

  .creation-grid form {
    flex-wrap: wrap;
    justify-content: start;
    padding: 0.7rem;
    border-radius: 0.5rem;
    background: var(--surface-raised);
  }

  label {
    display: grid;
    gap: 0.28rem;
    color: var(--text-muted);
    font-size: 0.78rem;
    font-weight: 650;
  }

  .add-value {
    justify-content: start;
    margin-top: 0.8rem;
  }

  .add-value label {
    min-width: min(20rem, 100%);
  }

  .value-list {
    grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
    margin-top: 0.8rem;
  }

  .value-list article {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.55rem;
    align-items: end;
    padding: 0.75rem;
    border: 1px solid var(--border);
    border-radius: 0.5rem;
    background: var(--surface-raised);
  }

  .key-label {
    grid-column: 1 / -1;
    color: var(--text-muted);
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
    font-size: 0.72rem;
  }

  .designation-control {
    display: flex;
    align-items: center;
    align-self: center;
  }

  .reorder-controls {
    display: flex;
    gap: 0.3rem;
  }

  .subtabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin: 0.8rem 0;
  }

  .subtabs button.active {
    color: var(--accent-contrast);
    border-color: var(--accent);
    background: var(--accent);
  }

  .matrix-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    margin: 0 0 0.75rem;
  }

  .matrix-actions span {
    color: var(--text-muted);
    font-size: 0.76rem;
  }

  .cell-swatch {
    display: inline-block;
    width: 0.65rem;
    height: 0.65rem;
    margin-left: 0.35rem;
    border-radius: 0.12rem;
    vertical-align: -0.05rem;
  }

  .cell-swatch.missing {
    border: 1px dashed var(--text-muted);
  }

  .cell-swatch.synthesized {
    background: var(--success-soft);
  }

  .matrix-scroll {
    max-height: 34rem;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 0.5rem;
  }

  table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
  }

  caption {
    padding: 0.55rem;
    color: var(--text-muted);
    text-align: left;
  }

  th,
  td {
    min-width: 7rem;
    padding: 0.45rem;
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
    text-align: center;
  }

  th {
    position: sticky;
    z-index: 1;
    top: 0;
    background: var(--surface-raised);
  }

  tbody th {
    left: 0;
  }

  td.invalid-cell,
  tr.invalid-cell td {
    outline: 0.2rem solid var(--danger);
    outline-offset: -0.2rem;
    background: var(--danger-soft);
  }

  td.trace-cell,
  tr.trace-cell td {
    outline: 3px solid var(--accent);
    outline-offset: -3px;
    background: var(--accent-soft);
  }

  td.synthesized-cell,
  tr.synthesized-cell td {
    box-shadow: inset 0 0 0 2px var(--success);
    background: var(--success-soft);
  }

  select {
    width: 100%;
  }

  .validation-status {
    padding: 0.35rem 0.55rem;
    border-radius: 999px;
    font-size: 0.78rem;
    font-weight: 750;
  }

  .validation-status.valid {
    color: var(--success);
    background: var(--success-soft);
  }

  .validation-status.invalid {
    color: var(--danger);
    background: var(--danger-soft);
  }

  .validation-detail {
    margin-top: 0.45rem;
    color: var(--danger);
  }

  .use-custom {
    align-items: center;
  }

  .save-distinction {
    margin-top: 0.3rem;
    color: var(--text-muted);
    font-size: 0.8rem;
  }

  @media (max-width: 720px) {
    .section-heading,
    .use-custom {
      align-items: start;
      flex-direction: column;
    }

    .value-list article {
      grid-template-columns: 1fr;
    }

    .key-label {
      grid-column: auto;
    }
  }
</style>
