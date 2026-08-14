<script lang="ts">
  import type { FuzzyTraceDto } from "../types";

  let { trace, advanced = false }: { trace: FuzzyTraceDto; advanced?: boolean } = $props();

  function formatDegree(value: number): string {
    return Number(value.toFixed(6)).toString();
  }
</script>

<section class="trace-view fuzzy-trace" aria-labelledby="fuzzy-trace-title">
  <div class="section-heading compact-heading">
    <div>
      <p class="eyebrow">Equation trace</p>
      <h3 id="fuzzy-trace-title">Fuzzy Evaluation Trace</h3>
    </div>
    <strong>{formatDegree(trace.result)}</strong>
  </div>

  <p class="muted">
    {trace.family.label}. Fuzzy trace steps use the selected family's equations; there is no
    finite truth-table matrix cell or automatic designated threshold.
  </p>

  <ol class="trace-steps">
    {#each trace.steps as step}
      <li>
        <div class="trace-step-main">
          <span class="trace-operation">{step.sourceLabel}</span>
          <span>{advanced ? `r${step.destinationRegister} = ` : ""}{formatDegree(step.result)}</span>
        </div>
        {#if step.inputs.length > 0}
          <p class="muted trace-inputs">
            Inputs:
            {step.inputs
              .map((input) =>
                advanced
                  ? `r${input.register} = ${formatDegree(input.value)}`
                  : formatDegree(input.value),
              )
              .join(", ")}
          </p>
        {/if}
        <details>
          <summary>Show definition</summary>
          <code>{step.definition}</code>
        </details>
      </li>
    {/each}
  </ol>
</section>
