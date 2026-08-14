<script lang="ts">
  import type { ElementAnalysisDto, ElementPropertyDto, TruthValueDto } from "../types";

  export let label: string;
  export let analysis: ElementAnalysisDto;
  export let values: TruthValueDto[];

  const sideRows: Array<{ label: string; key: keyof ElementAnalysisDto }> = [
    { label: "Left", key: "left" },
    { label: "Right", key: "right" },
    { label: "Two-sided", key: "twoSided" },
  ];

  function valueName(id: number): string {
    return values.find((value) => value.id === id)?.name ?? `ID ${id}`;
  }

  function elementNames(property: ElementPropertyDto): string {
    return property.elements.length === 0
      ? "None"
      : property.elements.map(valueName).join(", ");
  }
</script>

<details>
  <summary>{label}</summary>
  <div class="element-grid">
    {#each sideRows as side}
      <section aria-label={`${side.label} ${label.toLowerCase()}`}>
        <h5>{side.label}</h5>
        <p><strong>Elements:</strong> {elementNames(analysis[side.key])}</p>
        {#if analysis[side.key].rejections.length > 0}
          <details class="rejections">
            <summary>{analysis[side.key].rejections.length} rejection certificates</summary>
            <ul>
              {#each analysis[side.key].rejections as rejection}
                <li>
                  Candidate <code>{valueName(rejection.candidate)}</code>, {rejection.side} side,
                  argument <code>{valueName(rejection.argument)}</code>: result
                  <code>{valueName(rejection.result)}</code>, expected
                  <code>{valueName(rejection.expected)}</code>.
                </li>
              {/each}
            </ul>
          </details>
        {/if}
      </section>
    {/each}
  </div>
</details>

<style>
  details {
    border: 1px solid var(--border);
    border-radius: 0.45rem;
    background: var(--surface-raised);
  }

  summary {
    padding: 0.65rem 0.75rem;
    cursor: pointer;
    font-weight: 650;
  }

  .element-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr));
    gap: 0.65rem;
    padding: 0 0.75rem 0.75rem;
  }

  section {
    padding: 0.6rem;
    border-radius: 0.4rem;
    background: var(--surface);
  }

  h5,
  p {
    margin: 0;
  }

  p {
    margin-top: 0.35rem;
  }

  .rejections {
    margin-top: 0.5rem;
    background: transparent;
  }

  .rejections summary {
    padding: 0.35rem;
    color: var(--text-muted);
    font-size: 0.78rem;
  }

  ul {
    margin: 0;
    padding: 0 0.5rem 0.5rem 1.5rem;
  }

  li {
    margin-top: 0.35rem;
    font-size: 0.82rem;
  }
</style>
