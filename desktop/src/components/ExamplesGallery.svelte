<script lang="ts">
  import type { LaboratoryExample, LaboratoryExampleId } from "../examples";
  import Modal from "./Modal.svelte";

  export let open = false;
  export let examples: LaboratoryExample[];
  export let onSelect: (id: LaboratoryExampleId) => Promise<void>;
  export let onClose: () => void;

  async function select(id: LaboratoryExampleId): Promise<void> {
    onClose();
    await onSelect(id);
  }
</script>

{#if open}
  <Modal {open} title="Examples Gallery" titleId="gallery-heading" {onClose} closeLabel="Close examples">
      <p class="eyebrow">Bundled locally</p><p>Each example populates live application state.</p>
      <div class="example-grid">
        {#each examples as example (example.id)}
          <button type="button" data-modal-initial onclick={() => void select(example.id)}>
            <span class="destination">{example.destination}</span>
            <strong>{example.title}</strong>
            <small>{example.description}</small>
          </button>
        {/each}
      </div>
  </Modal>
{/if}

<style>
  p { margin: 0; }
  .example-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(15rem, 1fr)); gap: 0.65rem; margin-top: 1rem; }
  .example-grid button { display: grid; gap: 0.35rem; min-height: 8rem; text-align: left; align-content: start; }
  .destination { color: var(--accent); font-size: 0.7rem; font-weight: 800; letter-spacing: 0.07em; text-transform: uppercase; }
  small { color: var(--text-muted); line-height: 1.4; }
</style>
