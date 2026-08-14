<script lang="ts">
  import type { LogicDiffDto } from "../types";

  export let diff: LogicDiffDto;
  export let advanced = false;

  function valueName(side: "first" | "second", id: number): string {
    const logic = side === "first" ? diff.first : diff.second;
    return logic.values[id]?.name ?? `#${id}`;
  }
</script>

<section class="logic-diff" aria-labelledby="logic-diff-heading">
  <div class="diff-heading">
    <div>
      <p class="eyebrow">Explicit domain discipline</p>
      <h3 id="logic-diff-heading">{diff.first.name} ↔ {diff.second.name}</h3>
    </div>
    <span>{diff.alignmentStatus === "aligned" ? "Cell-aligned" : "Not cell-aligned"}</span>
  </div>

  {#if diff.alignmentStatus === "unaligned"}
    <div class="alert warning">{diff.unalignedReason}</div>
  {:else}
    {#if advanced}<p class="muted">Mapping evidence: <code>{diff.mappingSource}</code> · [{diff.mapping.join(", ")}]</p>{/if}
    <div class="table-scroll">
      <table>
        <thead><tr><th>{diff.first.name}</th><th>{diff.second.name}</th><th>Designation</th></tr></thead>
        <tbody>
          {#each diff.values as value}
            <tr class:difference={value.firstDesignated !== value.secondDesignated || value.labelDiffers}>
              <td>{value.firstLabel}{value.firstDesignated ? " · designated" : ""}</td>
              <td>{value.secondLabel}{value.secondDesignated ? " · designated" : ""}</td>
              <td>{value.firstDesignated === value.secondDesignated ? "same" : "DIFFERS"}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <div class="constant-grid">
      <article class:difference={diff.falseConstant?.differs}>
        <span>false</span>
        <strong>{valueName("first", diff.falseConstant?.first ?? 0)} ↔ {valueName("second", diff.falseConstant?.second ?? 0)}</strong>
      </article>
      <article class:difference={diff.trueConstant?.differs}>
        <span>true</span>
        <strong>{valueName("first", diff.trueConstant?.first ?? 0)} ↔ {valueName("second", diff.trueConstant?.second ?? 0)}</strong>
      </article>
    </div>
    <div class="operator-diffs">
      {#each diff.operators as operator}
        <details>
          <summary>{operator.differingCellCount === 0 ? operator.operator.toUpperCase() : `Show differing cells · ${operator.operator.toUpperCase()}`} · {operator.differingCellCount} cell{operator.differingCellCount === 1 ? "" : "s"}</summary>
          {#if operator.differingCells.length === 0}
            <p class="muted">All aligned cells agree.</p>
          {:else}
            <div class="table-scroll"><table><thead><tr><th>Input cell in A</th><th>A output</th><th>Mapped A output</th><th>B output</th></tr></thead><tbody>{#each operator.differingCells as cell}<tr class="difference"><th>({valueName("first", cell.firstRow)}{cell.firstColumn === null ? "" : `, ${valueName("first", cell.firstColumn)}`})</th><td>{valueName("first", cell.firstOutput)}</td><td>{valueName("second", cell.mappedFirstOutput)}</td><td><strong>{valueName("second", cell.secondOutput)}</strong></td></tr>{/each}</tbody></table></div>
          {/if}
        </details>
      {/each}
    </div>
  {/if}
</section>

<style>
  .logic-diff {
    display: grid;
    gap: 0.7rem;
    margin-top: 1rem;
    padding: 0.9rem;
    border: 1px solid var(--border);
    border-radius: 0.6rem;
    background: var(--surface-raised);
  }

  .diff-heading,
  .constant-grid {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.7rem;
  }

  h3,
  p {
    margin: 0;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 0.42rem 0.55rem;
    border-bottom: 1px solid var(--border);
    text-align: left;
  }

  .difference {
    background: var(--warning-soft);
  }

  .constant-grid article {
    flex: 1;
    padding: 0.6rem;
    border: 1px solid var(--border);
    border-radius: 0.45rem;
  }

  .constant-grid span,
  .constant-grid strong {
    display: block;
  }

  .operator-diffs {
    display: grid;
    gap: 0.4rem;
  }

  details {
    padding: 0.55rem;
    border: 1px solid var(--border);
    border-radius: 0.45rem;
    background: var(--surface);
  }
</style>
