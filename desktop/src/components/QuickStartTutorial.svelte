<script lang="ts" context="module">
  export interface TutorialEvidence {
    pending: boolean;
    error: string | null;
    canonical: string | null;
    counterexample: string | null;
    traceLines: string[];
    matrixCell: string | null;
  }
</script>

<script lang="ts">
  import type { TutorialEvent, TutorialState } from "../phase6-state";
  import Modal from "./Modal.svelte";

  export let state: TutorialState<string>;
  export let evidence: TutorialEvidence;
  export let onEvent: (event: TutorialEvent) => void | Promise<void>;
  export let onFinish: (destination: "workbench" | "editor" | "synthesis") => void;

  $: open = state.phase !== "idle";
  $: title = state.phase === "first-run-offer" ? "Welcome to TinyLogic" : "Quick Start Tutorial";

  function automaticPreference(event: Event): void {
    void onEvent({
      type: "setAutomaticPresentation",
      enabled: !(event.currentTarget as HTMLInputElement).checked,
    });
  }
</script>

<Modal {open} {title} titleId="quick-start-heading" onClose={() => void onEvent({ type: "skip" })} closeLabel="Skip tutorial">
  {#if state.phase === "first-run-offer"}
    <div class="welcome">
      <p>Learn one complete exploration path in about a minute, or enter the laboratory immediately.</p>
      <div class="welcome-actions">
        <button type="button" class="primary" data-modal-initial onclick={() => void onEvent({ type: "start" })}>Start Quick Start</button>
        <button type="button" onclick={() => void onEvent({ type: "skip" })}>Skip for now</button>
      </div>
      <label class="preference"><input type="checkbox" checked={!state.preference.automaticallyPresent} onchange={automaticPreference} /> Don't show automatically again</label>
    </div>
  {:else if state.phase === "running" && state.step !== null}
    <div class="tutorial-progress" aria-label={`Tutorial step ${state.step} of 4`}>
      {#each [1, 2, 3, 4] as step}<span class:active={state.step === step}>{step}</span>{/each}
    </div>

    {#if state.step === 1}
      <article>
        <p class="eyebrow">Step 1 · A familiar formula</p>
        <h3>Excluded middle</h3>
        <code class="formula">p ∨ ¬p</code>
        <p>This is the law of excluded middle. TinyLogic accepts the Unicode form directly.</p>
        {#if evidence.canonical !== null}<p class="evidence">Rust interpreted it as <code>{evidence.canonical}</code>.</p>{/if}
      </article>
    {:else if state.step === 2}
      <article>
        <p class="eyebrow">Step 2 · Change semantics</p>
        <h3>Kleene K3</h3>
        <p>In K3, <strong>U</strong> is undetermined and is not designated.</p>
        <div class="verdict"><strong>NOT VALID</strong><span>{evidence.counterexample ?? "p = U"}</span></div>
      </article>
    {:else if state.step === 3}
      <article>
        <p class="eyebrow">Step 3 · Explain the counterexample</p>
        <h3>Evaluation Trace</h3>
        <p>The same real Rust trace used by Workbench explains the result instruction by instruction.</p>
        <ol class="trace-preview">
          {#each evidence.traceLines as line}<li><code>{line}</code></li>{/each}
        </ol>
      </article>
    {:else}
      <article>
        <p class="eyebrow">Step 4 · From trace to semantics</p>
        <h3>Inspect the operation cell</h3>
        <p>A finite trace step links to the exact primitive matrix cell that produced it.</p>
        <div class="matrix-preview"><span>Trace step</span><strong>{evidence.matrixCell ?? "OR(U,U) = U"}</strong><small>Exact K3 matrix coordinate</small></div>
      </article>
    {/if}

    {#if evidence.pending}<p role="status">Preparing this example locally…</p>{/if}
    {#if evidence.error !== null}<div class="alert error" role="alert">{evidence.error}</div>{/if}

    <div class="tutorial-actions">
      <button type="button" onclick={() => void onEvent({ type: "skip" })}>Skip tutorial</button>
      <span class="spacer"></span>
      {#if state.step > 1}<button type="button" onclick={() => void onEvent({ type: "back" })}>Back</button>{/if}
      {#if state.step < 4}
        <button type="button" class="primary" data-modal-initial onclick={() => void onEvent({ type: "next" })}>Next</button>
      {:else}
        <button type="button" class="primary" data-modal-initial onclick={() => onFinish("workbench")}>Start exploring</button>
        <button type="button" onclick={() => onFinish("editor")}>Try Matrix Editor</button>
        <button type="button" onclick={() => onFinish("synthesis")}>Try Synthesis</button>
      {/if}
    </div>
    <label class="preference"><input type="checkbox" checked={!state.preference.automaticallyPresent} onchange={automaticPreference} /> Don't show automatically again</label>
  {/if}
</Modal>

<style>
  .welcome, article { display: grid; gap: 0.75rem; }
  .welcome p, article p, h3 { margin: 0; }
  .welcome-actions, .tutorial-actions { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; }
  .tutorial-actions { margin-top: 1rem; }
  .spacer { flex: 1; }
  .preference { display: flex; gap: 0.45rem; align-items: center; margin-top: 0.9rem; color: var(--text-muted); }
  .tutorial-progress { display: grid; grid-template-columns: repeat(4, 1fr); gap: 0.35rem; margin-bottom: 1rem; }
  .tutorial-progress span { display: grid; place-items: center; min-height: 0.28rem; overflow: hidden; border-radius: 999px; background: var(--border); color: transparent; font-size: 0; }
  .tutorial-progress span.active { background: var(--accent); }
  .formula { width: fit-content; padding: 0.55rem 0.75rem; border-radius: 0.45rem; background: var(--accent-soft); font-size: 1.25rem; }
  .evidence { padding: 0.55rem; border-left: 3px solid var(--accent); background: var(--surface); }
  .verdict { display: flex; justify-content: space-between; gap: 1rem; padding: 0.75rem; border-radius: 0.55rem; background: var(--danger-soft); color: var(--danger); }
  .trace-preview { display: grid; gap: 0.35rem; margin: 0; padding-left: 1.5rem; }
  .matrix-preview { display: grid; gap: 0.2rem; width: min(22rem, 100%); padding: 0.8rem; border: 2px solid var(--accent); border-radius: 0.55rem; background: var(--accent-soft); }
  .matrix-preview span, .matrix-preview small { color: var(--text-muted); }
</style>
