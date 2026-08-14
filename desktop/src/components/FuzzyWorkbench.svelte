<script lang="ts">
  import FuzzyTraceView from "./FuzzyTraceView.svelte";
  import type { FuzzyEvaluationDto, FuzzyFamilyDto, FuzzyTraceDto } from "../types";

  export let variables: readonly string[];
  export let family: FuzzyFamilyDto | null;
  export let assignments: Readonly<Record<string, number>>;
  export let evaluation: FuzzyEvaluationDto | null;
  export let trace: FuzzyTraceDto | null;
  export let evaluationPending = false;
  export let tracePending = false;
  export let evaluationError: string | null = null;
  export let traceError: string | null = null;
  export let advanced = false;
  export let onAssignment: (variable: string, value: number) => void | Promise<void>;
  export let onTrace: () => void | Promise<void>;
  export let onOpenLab: () => void | Promise<void>;

  function requestedValue(event: Event): number {
    return Number((event.currentTarget as HTMLInputElement).value);
  }

  function formatDegree(value: number): string {
    return Number(value.toFixed(6)).toString();
  }
</script>

<div class="fuzzy-workbench">
  <section class="panel" aria-labelledby="fuzzy-evaluate-heading">
    <div class="panel-heading">
      <div>
        <p class="eyebrow">One fuzzy assignment</p>
        <h2 id="fuzzy-evaluate-heading">Evaluate degrees</h2>
      </div>
      {#if evaluationPending}<span class="working" role="status">Evaluating…</span>{/if}
    </div>

    <p class="muted">
      Values are checked degrees in [0,1]. They are not finite truth-value IDs, and TinyLogic
      does not invent a designated threshold.
    </p>

    {#if variables.length === 0}
      <p>This formula has no variables; its constants are evaluated at the fuzzy endpoints.</p>
    {:else}
      <div class="fuzzy-assignment-grid">
        {#each variables as variable}
          <fieldset>
            <legend>{variable}</legend>
            <input
              type="range"
              min="0"
              max="1"
              step="0.01"
              value={assignments[variable] ?? 0.5}
              aria-label={`${variable} fuzzy degree slider`}
              oninput={(event) => void onAssignment(variable, requestedValue(event))}
            />
            <input
              type="number"
              min="0"
              max="1"
              step="0.01"
              value={assignments[variable] ?? 0.5}
              aria-label={`${variable} fuzzy degree number`}
              onchange={(event) => void onAssignment(variable, requestedValue(event))}
            />
          </fieldset>
        {/each}
      </div>
    {/if}

    {#if evaluationError !== null}<div class="alert error" role="alert">{evaluationError}</div>{/if}
    {#if evaluation !== null}
      <div class="result-card fuzzy-result">
        <span>Fuzzy result</span>
        <strong>{formatDegree(evaluation.result)}</strong>
        <small>{evaluation.family.label}</small>
      </div>
      <button class="primary explain-button" type="button" disabled={tracePending} onclick={() => void onTrace()}>
        {tracePending ? "Tracing…" : "Explain Result"}
      </button>
    {/if}
    {#if traceError !== null}<div class="alert error" role="alert">{traceError}</div>{/if}
    {#if trace !== null}<FuzzyTraceView {trace} {advanced} />{/if}
  </section>

  <section class="panel" aria-labelledby="fuzzy-range-heading">
    <div class="panel-heading">
      <div>
        <p class="eyebrow">Continuous domain</p>
        <h2 id="fuzzy-range-heading">Analyze a sampled range</h2>
      </div>
      <button class="primary" type="button" onclick={() => void onOpenLab()}>Open Fuzzy Lab</button>
    </div>
    <p>
      Finite grids support visual exploration and sampled extrema. They do not prove continuous
      validity or equivalence over [0,1].
    </p>
    {#if family !== null}
      <details>
        <summary>Selected family definitions</summary>
        <dl class="equation-list">
          <div><dt>NOT</dt><dd><code>{family.not}</code></dd></div>
          <div><dt>AND</dt><dd><code>{family.and}</code></dd></div>
          <div><dt>OR</dt><dd><code>{family.or}</code></dd></div>
          <div><dt>IMPLIES</dt><dd><code>{family.implies}</code></dd></div>
          <div><dt>IFF</dt><dd><code>{family.iff}</code></dd></div>
        </dl>
      </details>
    {/if}
  </section>
</div>

<style>
  .fuzzy-workbench {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(18rem, 0.85fr);
    gap: 1rem;
    align-items: start;
  }
  .fuzzy-assignment-grid {
    display: grid;
    gap: 0.7rem;
  }
  fieldset {
    display: grid;
    grid-template-columns: minmax(8rem, 1fr) 6rem;
    gap: 0.65rem;
    align-items: center;
    min-width: 0;
    margin: 0;
    padding: 0.65rem;
    border: 1px solid var(--border);
    border-radius: 0.55rem;
  }
  legend { padding: 0 0.3rem; font-weight: 800; }
  input { width: 100%; min-width: 0; }
  .fuzzy-result { border-color: var(--accent); }
  .equation-list { display: grid; gap: 0.4rem; }
  .equation-list div { display: grid; grid-template-columns: 5rem 1fr; gap: 0.5rem; }
  dt { font-weight: 800; }
  dd { margin: 0; }
  @media (max-width: 900px) {
    .fuzzy-workbench { grid-template-columns: 1fr; }
  }
</style>
