<script lang="ts">
  import type { EvaluationTraceDto, MatrixCoordinateDto } from "../types";

  export let trace: EvaluationTraceDto;
  export let advanced = false;
  export let onInspectMatrix: ((coordinate: MatrixCoordinateDto) => void) | null = null;
</script>

<section class="trace-view" aria-labelledby="trace-heading">
  <div class="trace-heading">
    <div>
      <p class="eyebrow">Compiled semantics</p>
      <h3 id="trace-heading">Evaluation Trace</h3>
    </div>
    <strong>{trace.result.name}</strong>
  </div>
  <p class="muted">Each step is emitted by the ordinary Rust instruction interpreter.</p>
  <ol>
    {#each trace.steps as step}
      <li>
        <div class="step-main">
          <span class="step-index">{step.instructionIndex + 1}</span>
          <div>
            <strong>{step.sourceLabel}</strong>
            {#if step.inputs.length > 0}
              <span class="equation">
                ({step.inputs.map((input) => input.value.name).join(", ")}) → {step.result.name}
              </span>
            {:else}
              <span class="equation">→ {step.result.name}</span>
            {/if}
          </div>
        </div>
        <div class="step-actions">
          {#if advanced}
            <code>r{step.destinationRegister}</code>
          {/if}
          {#if step.matrix !== undefined && onInspectMatrix !== null}
            <button type="button" class="small-button" onclick={() => onInspectMatrix?.(step.matrix!)}>
              Inspect {step.matrix.operator.toUpperCase()} cell
            </button>
          {/if}
        </div>
      </li>
    {/each}
  </ol>
</section>

<style>
  .trace-view {
    margin-top: 0.9rem;
    padding: 0.9rem;
    border: 1px solid var(--border);
    border-radius: 0.6rem;
    background: var(--surface-raised);
  }

  .trace-heading,
  li,
  .step-main,
  .step-actions {
    display: flex;
    align-items: center;
    gap: 0.65rem;
  }

  .trace-heading,
  li {
    justify-content: space-between;
  }

  h3,
  p {
    margin: 0;
  }

  ol {
    display: grid;
    gap: 0.45rem;
    margin: 0.75rem 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 0.55rem;
    border: 1px solid var(--border);
    border-radius: 0.45rem;
    background: var(--surface);
  }

  .step-index {
    display: grid;
    width: 1.8rem;
    height: 1.8rem;
    place-items: center;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-strong);
    font-weight: 750;
  }

  .equation {
    display: block;
    color: var(--text-muted);
    font-size: 0.8rem;
  }

  code {
    color: var(--text-muted);
  }
</style>
