<script lang="ts">
  import { tick } from "svelte";

  export let open = false;
  export let title: string;
  export let titleId: string;
  export let onClose: () => void;
  export let closeLabel = "Close dialog";
  export let variant: "dialog" | "palette" | "drawer" = "dialog";

  let dialog: HTMLDivElement;
  let wasOpen = false;
  let invoker: HTMLElement | null = null;
  let lastOutsideFocus: HTMLElement | null = null;

  const focusableSelector = [
    "button:not([disabled])",
    "[href]",
    "input:not([disabled])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    "[tabindex]:not([tabindex='-1'])",
  ].join(",");

  $: if (open && !wasOpen) {
    wasOpen = true;
    invoker =
      document.activeElement instanceof HTMLElement && document.activeElement !== document.body
        ? document.activeElement
        : lastOutsideFocus;
    void tick().then(() => {
      const preferred = dialog?.querySelector<HTMLElement>("[data-modal-initial]");
      const first = dialog?.querySelector<HTMLElement>(focusableSelector);
      (preferred ?? first ?? dialog)?.focus();
    });
  } else if (!open && wasOpen) {
    wasOpen = false;
    const target = invoker;
    invoker = null;
    void tick().then(() => target?.focus());
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      closeAndRestore();
      return;
    }
    if (event.key !== "Tab") return;

    const focusable = [...dialog.querySelectorAll<HTMLElement>(focusableSelector)].filter(
      (element) => element.getClientRects().length > 0,
    );
    if (focusable.length === 0) {
      event.preventDefault();
      dialog.focus();
      return;
    }
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  function closeAndRestore(): void {
    const target = invoker ?? lastOutsideFocus;
    onClose();
    void tick().then(() => target?.focus());
  }

  function rememberOutsideFocus(event: FocusEvent): void {
    if (!open && event.target instanceof HTMLElement && event.target !== document.body) {
      lastOutsideFocus = event.target;
    }
  }
</script>

<svelte:window onfocusin={rememberOutsideFocus} />

{#if open}
  <div
    class:drawer-backdrop={variant === "drawer"}
    class="modal-backdrop"
    role="presentation"
    onclick={(event) => {
      if (event.target === event.currentTarget) closeAndRestore();
    }}
  >
    <div
      bind:this={dialog}
      class:palette={variant === "palette"}
      class:drawer={variant === "drawer"}
      class="modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      tabindex="-1"
      onkeydown={handleKeydown}
    >
      <header>
        <h2 id={titleId}>{title}</h2>
        <button type="button" class="icon-button" aria-label={closeLabel} onclick={closeAndRestore}>×</button>
      </header>
      <div class="modal-body"><slot /></div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    z-index: 100;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 1rem;
    background: rgb(8 14 24 / 68%);
  }

  .modal {
    width: min(48rem, 100%);
    max-height: min(90vh, 52rem);
    overflow: auto;
    padding: 1rem;
    border: 1px solid var(--border);
    border-radius: 0.8rem;
    background: var(--surface-raised);
    box-shadow: 0 1.2rem 4rem rgb(0 0 0 / 35%);
  }

  .modal.palette {
    width: min(42rem, 100%);
    align-self: start;
    margin-top: min(12vh, 7rem);
  }

  .drawer-backdrop {
    place-items: stretch end;
    padding: 0;
  }

  .modal.drawer {
    width: min(31rem, 100%);
    height: 100%;
    max-height: none;
    border-width: 0 0 0 1px;
    border-radius: 0;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 1rem;
    margin-bottom: 0.85rem;
  }

  h2 {
    margin: 0;
  }

  .icon-button {
    min-width: 2.4rem;
    font-size: 1.35rem;
    line-height: 1;
  }

  .modal-body {
    min-width: 0;
  }
</style>
