<script lang="ts">
  import type { AssignmentValueDto, TruthValueDto } from "../types";

  export let title: string;
  export let assignment: AssignmentValueDto[];
  export let results: Array<{ label: string; value: TruthValueDto }>;
  export let rowIndex: number | null = null;
  export let onShowRow: ((rowIndex: number) => void) | null = null;
  export let onExplore: (() => void) | null = null;
</script>

<div class="witness">
  <div class="witness-heading">
    <h4>{title}</h4>
    <div class="witness-actions">
      {#if onExplore !== null}<button type="button" class="primary small-button" onclick={() => onExplore?.()}>Explore counterexample</button>{/if}
      {#if rowIndex !== null && onShowRow !== null}
        <button type="button" class="small-button" onclick={() => onShowRow?.(rowIndex)}>
          Show row {rowIndex.toLocaleString()}
        </button>
      {/if}
    </div>
  </div>
  <div class="table-scroll">
    <table>
      <thead><tr><th scope="col">Variable</th><th scope="col">Value</th></tr></thead>
      <tbody>
        {#if assignment.length === 0}
          <tr><td colspan="2">Empty valuation</td></tr>
        {:else}
          {#each assignment as entry}
            <tr>
              <th scope="row">{entry.variable}</th>
              <td>{entry.value.name}</td>
            </tr>
          {/each}
        {/if}
      </tbody>
    </table>
  </div>
  <dl>
    {#each results as result}
      <div>
        <dt>{result.label}</dt>
        <dd>
          {result.value.name}
          <span>{result.value.designated ? "designated" : "not designated"}</span>
        </dd>
      </div>
    {/each}
  </dl>
</div>

<style>
  .witness {
    padding: 0.75rem;
    border: 1px solid var(--border);
    border-radius: 0.5rem;
    background: var(--surface-raised);
  }

  .witness-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.7rem;
  }

  .witness-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.35rem;
  }

  h4 {
    margin: 0;
  }

  .table-scroll {
    overflow: auto;
    margin-top: 0.55rem;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 0.35rem 0.5rem;
    border-bottom: 1px solid var(--border);
    text-align: left;
  }

  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin: 0.6rem 0 0;
  }

  dl div {
    min-width: 9rem;
    padding: 0.45rem;
    border-radius: 0.35rem;
    background: var(--surface);
  }

  dt {
    color: var(--text-muted);
    font-size: 0.72rem;
  }

  dd {
    margin: 0.15rem 0 0;
    font-weight: 700;
  }

  dd span {
    display: block;
    color: var(--text-muted);
    font-size: 0.72rem;
    font-weight: 500;
  }
</style>
