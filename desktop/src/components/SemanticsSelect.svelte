<script lang="ts">
  import type { FuzzyFamilyDto, LogicSummaryDto } from "../types";

  export let value: string;
  export let logics: readonly LogicSummaryDto[];
  export let fuzzyFamilies: readonly FuzzyFamilyDto[];
  export let compact = false;
  export let onChange: (value: string) => void | Promise<void>;

  function changed(event: Event): void {
    void onChange((event.currentTarget as HTMLSelectElement).value);
  }
</script>

<label class:compact>
  <span>Semantics</span>
  <select {value} onchange={changed} aria-label={compact ? "Current semantics" : undefined}>
    <optgroup label="Boolean">
      {#each logics.filter((logic) => logic.boolean) as logic}
        <option value={logic.selectionId}>{logic.name}</option>
      {/each}
    </optgroup>
    <optgroup label="Finite">
      {#each logics.filter((logic) => !logic.boolean) as logic}
        <option value={logic.selectionId}>{logic.name}</option>
      {/each}
    </optgroup>
    <optgroup label="Fuzzy">
      {#each fuzzyFamilies as family}
        <option value={`fuzzy:${family.id}`}>{family.label}</option>
      {/each}
    </optgroup>
  </select>
</label>

<style>
  label {
    display: grid;
    gap: 0.3rem;
    min-width: min(100%, 20rem);
    font-size: 0.82rem;
    font-weight: 750;
  }
  label.compact {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  label.compact span {
    color: var(--text-muted);
    font-size: 0.74rem;
  }
  select {
    min-width: 0;
  }
</style>
