<script lang="ts">
  import Modal from "./Modal.svelte";

  export let open = false;
  export let actionLabel = "continue";
  export let busy = false;
  export let onSave: () => void | Promise<void>;
  export let onDiscard: () => void | Promise<void>;
  export let onCancel: () => void;
</script>

<Modal {open} title="Unsaved workspace" titleId="unsaved-workspace-heading" onClose={onCancel} closeLabel="Cancel">
  <p>Saving preserves your formulas, custom logic draft, applied custom semantics, synthesis setup and fuzzy exploration.</p>
  <p>What should TinyLogic do before it {actionLabel}?</p>
  <div class="actions">
    <button type="button" class="primary" data-modal-initial disabled={busy} onclick={() => void onSave()}>Save</button>
    <button type="button" class="danger-button" disabled={busy} onclick={() => void onDiscard()}>Discard</button>
    <button type="button" disabled={busy} onclick={onCancel}>Cancel</button>
  </div>
</Modal>

<style>
  p { margin: 0 0 0.65rem; line-height: 1.45; }
  .actions { display: flex; flex-wrap: wrap; justify-content: end; gap: 0.5rem; margin-top: 1rem; }
</style>
