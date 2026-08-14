<script lang="ts">
  import { NAVIGATION_GROUPS, SECTION_METADATA, type SectionId } from "../phase6-state";

  export let active: SectionId;
  export let onSelect: (section: SectionId) => void | Promise<void>;

  function selectCompact(event: Event): void {
    void onSelect((event.currentTarget as HTMLSelectElement).value as SectionId);
  }
</script>

<nav class="navigation" aria-label="TinyLogic areas">
  <div class="rail">
    {#each NAVIGATION_GROUPS as group}
      <section aria-labelledby={`nav-group-${group.id}`}>
        <h2 id={`nav-group-${group.id}`}>{group.label}</h2>
        {#each group.sections as section}
          <button
            type="button"
            class:active={active === section.id}
            aria-current={active === section.id ? "page" : undefined}
            aria-describedby={`nav-description-${section.id}`}
            onclick={() => void onSelect(section.id)}
          >
            <span>{section.label}</span>
            <small id={`nav-description-${section.id}`}>{section.description}</small>
          </button>
        {/each}
      </section>
    {/each}
  </div>
  <label class="compact">
    <span>Area</span>
    <select value={active} onchange={selectCompact}>
      {#each NAVIGATION_GROUPS as group}
        <optgroup label={group.label}>
          {#each group.sections as section}<option value={section.id}>{section.label}</option>{/each}
        </optgroup>
      {/each}
    </select>
    <small>{SECTION_METADATA[active].description}</small>
  </label>
</nav>

<style>
  .navigation {
    min-width: 0;
  }

  .rail {
    position: sticky;
    top: 0.75rem;
    display: grid;
    gap: 1rem;
    padding: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 0.75rem;
    background: var(--surface-raised);
  }

  section {
    display: grid;
    gap: 0.22rem;
  }

  h2 {
    margin: 0.15rem 0 0.25rem;
    color: var(--text-muted);
    font-size: 0.66rem;
    font-weight: 850;
    letter-spacing: 0.12em;
  }

  button {
    display: grid;
    gap: 0.1rem;
    justify-items: start;
    width: 100%;
    padding: 0.58rem 0.65rem;
    border-color: transparent;
    text-align: left;
  }

  button small {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  button.active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-strong);
  }

  .compact {
    display: none;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 0.35rem 0.65rem;
    align-items: center;
    padding: 0.7rem;
    border: 1px solid var(--border);
    border-radius: 0.65rem;
    background: var(--surface-raised);
  }

  .compact > span {
    font-weight: 800;
  }

  .compact small {
    grid-column: 2;
    color: var(--text-muted);
  }

  .compact select {
    min-width: 0;
  }

  @media (max-width: 1099px) {
    .rail { display: none; }
    .compact { display: grid; }
  }
</style>
