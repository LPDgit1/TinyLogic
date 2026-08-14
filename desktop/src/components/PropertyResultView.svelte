<script lang="ts">
  import type { MatrixCoordinateDto, PropertyResultDto, TruthValueDto } from "../types";

  export let label: string;
  export let equation: string;
  export let result: PropertyResultDto<unknown>;
  export let values: TruthValueDto[];
  export let cells: MatrixCoordinateDto[] = [];
  export let onInspectCells: ((cells: MatrixCoordinateDto[]) => void) | null = null;

  $: witnessRows = witnessEntries(result.witness);

  function witnessEntries(witness: unknown): Array<{ label: string; value: string }> {
    if (typeof witness !== "object" || witness === null) {
      return [];
    }
    return Object.entries(witness).map(([key, raw]) => ({
      label: humanize(key),
      value: formatValue(raw),
    }));
  }

  function formatValue(raw: unknown): string {
    if (typeof raw === "number") {
      const value = values.find((candidate) => candidate.id === raw);
      return value === undefined ? String(raw) : `${value.name} (ID ${raw})`;
    }
    return String(raw);
  }

  function humanize(value: string): string {
    return value
      .replace(/([a-z])([A-Z])/g, "$1 $2")
      .replace(/^./, (first) => first.toUpperCase());
  }
</script>

<details class:failure={!result.holds}>
  <summary>
    <span>{label}</span>
    <strong>{result.holds ? "HOLDS" : "FAILS"}</strong>
  </summary>
  <p class="equation"><code>{equation}</code></p>
  {#if !result.holds && witnessRows.length > 0}
    <dl class="calculation-grid">
      {#each witnessRows as row}
        <div>
          <dt>{row.label}</dt>
          <dd>{row.value}</dd>
        </div>
      {/each}
    </dl>
    {#if cells.length > 0 && onInspectCells !== null}
      <button type="button" class="inspect-cells" onclick={() => onInspectCells?.(cells)}>Inspect cells ({cells.length})</button>
    {/if}
  {/if}
</details>

<style>
  details {
    border: 1px solid var(--border);
    border-radius: 0.45rem;
    background: var(--surface-raised);
  }

  details.failure {
    border-left: 0.28rem solid var(--danger);
  }

  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.65rem 0.75rem;
    cursor: pointer;
  }

  summary strong {
    color: var(--success);
    font-size: 0.75rem;
    letter-spacing: 0.06em;
  }

  .failure summary strong {
    color: var(--danger);
  }

  .equation {
    margin: 0;
    padding: 0 0.75rem 0.65rem;
    color: var(--text-muted);
  }

  .calculation-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 0.45rem;
    margin: 0;
    padding: 0 0.75rem 0.75rem;
  }

  .inspect-cells {
    margin: 0 0.75rem 0.75rem;
  }

  .calculation-grid div {
    padding: 0.45rem;
    border-radius: 0.35rem;
    background: var(--surface);
  }

  dt {
    color: var(--text-muted);
    font-size: 0.73rem;
  }

  dd {
    margin: 0.15rem 0 0;
    font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
    font-size: 0.85rem;
  }
</style>
