<script lang="ts">
  import Modal from "./Modal.svelte";

  export let open = false;
  export let title: string;
  export let message: string;
  export let confirmLabel = "Continue";
  export let busy = false;
  export let onConfirm: () => void | Promise<void>;
  export let onCancel: () => void;
</script>

<Modal
  {open}
  {title}
  titleId="confirmation-dialog-heading"
  onClose={onCancel}
  closeLabel="Cancel"
>
  <p>{message}</p>
  <div class="actions">
    <button
      type="button"
      class="primary"
      data-modal-initial
      disabled={busy}
      onclick={() => void onConfirm()}
    >{confirmLabel}</button>
    <button type="button" disabled={busy} onclick={onCancel}>Cancel</button>
  </div>
</Modal>

<style>
  p { margin: 0; line-height: 1.5; }
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: end;
    gap: 0.5rem;
    margin-top: 1rem;
  }
</style>
