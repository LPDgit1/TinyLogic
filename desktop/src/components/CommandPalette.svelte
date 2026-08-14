<script lang="ts">
  import { tick } from "svelte";
  import { filterPaletteCommands } from "../ui-state";
  import Modal from "./Modal.svelte";

  interface CommandPaletteItem {
    id: string;
    label: string;
    keywords: string;
    enabled: boolean;
    run: () => void | Promise<void>;
  }

  export let open = false;
  export let commands: CommandPaletteItem[];
  export let onClose: () => void;

  let query = "";
  let activeIndex = 0;
  let searchInput: HTMLInputElement;
  let wasOpen = false;

  $: visibleIds = filterPaletteCommands(commands, query);
  $: visibleCommands = visibleIds
    .map((id) => commands.find((command) => command.id === id))
    .filter((command): command is CommandPaletteItem => command !== undefined);
  $: if (open && !wasOpen) {
    wasOpen = true;
    query = "";
    activeIndex = 0;
    void tick().then(() => searchInput?.focus());
  } else if (!open) {
    wasOpen = false;
  }
  $: if (activeIndex >= visibleCommands.length) activeIndex = Math.max(0, visibleCommands.length - 1);

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      activeIndex = Math.min(visibleCommands.length - 1, activeIndex + 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      activeIndex = Math.max(0, activeIndex - 1);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const command = visibleCommands[activeIndex];
      if (command?.enabled) void execute(command);
    }
  }

  async function execute(command: CommandPaletteItem): Promise<void> {
    if (!command.enabled) return;
    onClose();
    await command.run();
  }
</script>

{#if open}
  <Modal {open} title="Command Palette" titleId="palette-heading" {onClose} closeLabel="Close command palette" variant="palette">
    <div role="presentation" onkeydown={handleKeydown}>
      <p class="eyebrow">Ctrl+K</p>
      <input data-modal-initial bind:this={searchInput} bind:value={query} aria-label="Search commands" placeholder="Search actions…" autocomplete="off" />
      <div class="command-list" role="listbox" aria-label="Available commands">
        {#each visibleCommands as command, index (command.id)}
          <button type="button" role="option" aria-selected={index === activeIndex} class:active={index === activeIndex} disabled={!command.enabled} onmouseenter={() => (activeIndex = index)} onclick={() => void execute(command)}>
            <span>{command.label}</span>{#if !command.enabled}<small>Unavailable</small>{/if}
          </button>
        {:else}
          <p>No matching command.</p>
        {/each}
      </div>
      <p class="palette-help">↑ ↓ select · Enter run · Esc close</p>
    </div>
  </Modal>
{/if}

<style>
  p { margin: 0; }
  input { width: 100%; margin: 0.8rem 0; font-size: 1rem; }
  .command-list { display: grid; gap: 0.25rem; max-height: 22rem; overflow: auto; }
  .command-list button { display: flex; justify-content: space-between; width: 100%; text-align: left; }
  .command-list button.active { border-color: var(--accent); background: var(--accent-soft); }
  .palette-help { margin-top: 0.75rem; color: var(--text-muted); font-size: 0.76rem; }
</style>
