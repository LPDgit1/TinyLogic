<script lang="ts">
  import Modal from "./Modal.svelte";

  export let open = false;
  export let section = "workbench";
  export let onClose: () => void;
  export let onQuickStart: () => void;

  type HelpEntry = { title: string; body: string };

  const helpBySection: Record<string, { title: string; intro: string; entries: HelpEntry[] }> = {
    workbench: {
      title: "Workbench help",
      intro: "Paste a formula, choose a semantic system, then evaluate or ask a global question.",
      entries: [
        { title: "Formula syntax", body: "Use !, &, |, -> and <->. Unicode ¬ ∧ ∨ → ↔ and the documented limited LaTeX aliases are accepted too." },
        { title: "Raw value", body: "The truth value produced by evaluation, before asking whether that value is designated." },
        { title: "Designated", body: "A value treated as truth-like for validity. LP, for example, has more than one designated value." },
        { title: "Validity", body: "A finite formula is valid when every valuation returns a designated value. A failure includes the first deterministic counterexample." },
        { title: "Derived operators", body: "NAND, NOR, XOR and XNOR are transparent formula macros built from the five primitive connectives." },
      ],
    },
    table: {
      title: "Truth Table help",
      intro: "A row is one valuation: one value for every formula variable.",
      entries: [
        { title: "Result and designation", body: "Result is the raw semantic value. Designated tells whether that result counts as truth-like in the selected finite logic." },
        { title: "Pagination", body: "Rows keep canonical assignment order. Large tables are requested from Rust in bounded pages instead of being placed in the interface all at once." },
      ],
    },
    compare: {
      title: "Compare help",
      intro: "Across logics, Logic Diff and Separator answer different questions.",
      entries: [
        { title: "Across logics", body: "Evaluates one formula independently in each selected semantic domain." },
        { title: "Raw-value equivalence", body: "Two formulas are equivalent only when their raw outputs match, not merely when both outputs are designated." },
        { title: "Logic Diff", body: "Compares finite domains and matrices only after an explicit or certified value mapping. Dense IDs alone have no cross-logic meaning." },
        { title: "Separator", body: "Searches a stated finite bound for a formula that distinguishes selected logics. Budget exhaustion is not a proof that none exists." },
      ],
    },
    structure: {
      title: "Structure help",
      intro: "Inspect the parsed formula and the shared compiled DAG without changing its semantics.",
      entries: [
        { title: "AST", body: "The syntax tree preserves every primitive connective in source structure." },
        { title: "Compiled DAG", body: "Repeated identical subexpressions share compiled work. Register and node IDs appear only in Advanced mode." },
      ],
    },
    logic: {
      title: "Logic Lab help",
      intro: "Property checks are exact over the selected finite logic.",
      entries: [
        { title: "Algebraic property", body: "A raw truth-function identity such as associativity or idempotence." },
        { title: "Semantic law", body: "A law whose result depends on which values are designated, such as excluded middle or modus ponens." },
        { title: "Failures first", body: "Filter or sort failures first while editing a custom logic; each failure carries a recomputable witness." },
      ],
    },
    editor: {
      title: "Matrix Editor help",
      intro: "Build a finite truth-functional logic by naming values and filling the five primitive operation matrices.",
      entries: [
        { title: "Designation and constants", body: "Designation controls validity. false and true map formula constants to chosen domain values." },
        { title: "Operation matrix", body: "Each cell is an exact truth-function output, for example AND(U,T) = U." },
        { title: "Apply vs Save", body: "Apply compiles this draft as the active runtime custom logic. Save writes the whole workspace to disk. Neither action performs the other." },
        { title: "Unapplied changes", body: "The editor may contain a newer draft while Workbench intentionally keeps using an earlier applied revision." },
      ],
    },
    synthesis: {
      title: "Synthesis help",
      intro: "TinyLogic fills selected missing finite matrix cells under explicit constraints and explicit budgets.",
      entries: [
        { title: "Search model", body: "Missing cells are choices; constraints propagate fixed outputs and prune branches before full candidates are certified." },
        { title: "Candidate", body: "A complete finite logic satisfying the selected checks. Isomorphic candidates can be grouped into one class." },
        { title: "Bounded result", body: "Search complete with no solutions is different from budget exhausted or cancelled. Only the first is complete for the stated finite problem." },
      ],
    },
    fuzzy: {
      title: "Fuzzy Lab help",
      intro: "Fuzzy values are degrees in [0,1]; each named family gives the five primitive connectives explicit equations.",
      entries: [
        { title: "Direct evaluation", body: "Assignments are numeric degrees. TinyLogic does not invent a designated threshold or label fuzzy results valid." },
        { title: "Sample grids", body: "Curves and heatmaps are numerical samples of a continuous domain. Sampling is exploration, not mathematical proof over the continuum." },
        { title: "Families", body: "Zadeh/Kleene-Dienes, Łukasiewicz weak, Łukasiewicz strong and Gödel differ especially in implication, negation, and strong versus lattice operations." },
      ],
    },
  };

  const glossary: HelpEntry[] = [
    { title: "Designated", body: "A finite truth value counted as truth-like for semantic consequence." },
    { title: "Valuation", body: "An assignment of one semantic value to every variable." },
    { title: "Truth function", body: "A connective interpreted solely from its input truth values." },
    { title: "Validity", body: "Designated under every valuation in the chosen finite semantics." },
    { title: "Equivalence", body: "Equal raw results under every shared valuation." },
    { title: "Counterexample", body: "A concrete valuation that falsifies a universal claim." },
    { title: "Finite logic", body: "A logic with a finite value domain and explicit operation tables." },
    { title: "Fuzzy degree", body: "A checked real value between 0 and 1 inclusive." },
    { title: "Associativity", body: "Changing parentheses does not change an operation's raw result." },
    { title: "Isomorphism", body: "A value renaming that preserves constants, designation and every operation." },
    { title: "Synthesis", body: "Bounded search for missing table entries satisfying explicit constraints." },
  ];

  $: current = helpBySection[section] ?? helpBySection.workbench;
</script>

<Modal {open} title={current.title} titleId="context-help-title" {onClose} closeLabel="Close help" variant="drawer">
  <p class="intro">{current.intro}</p>
  <button type="button" class="primary" data-modal-initial onclick={onQuickStart}>Open Quick Start Tutorial</button>
  <div class="help-list">
    {#each current.entries as entry}
      <article><h3>{entry.title}</h3><p>{entry.body}</p></article>
    {/each}
  </div>
  <details>
    <summary>Compact glossary</summary>
    <dl>
      {#each glossary as entry}<div><dt>{entry.title}</dt><dd>{entry.body}</dd></div>{/each}
    </dl>
  </details>
  <details>
    <summary>Normal and Advanced modes</summary>
    <p>Normal mode keeps the mathematics and hides implementation diagnostics. Advanced mode adds stable keys, registers, fingerprints and detailed resource counters when they help research or debugging.</p>
  </details>
</Modal>

<style>
  .intro { margin: 0 0 0.8rem; color: var(--text-muted); line-height: 1.45; }
  .help-list { display: grid; gap: 0.65rem; margin: 1rem 0; }
  article { padding: 0.75rem; border: 1px solid var(--border); border-radius: 0.55rem; background: var(--surface); }
  h3, article p, details p { margin: 0; }
  article p, dd, details p { color: var(--text-muted); line-height: 1.45; }
  article h3 { margin-bottom: 0.2rem; font-size: 0.95rem; }
  details { margin-top: 0.75rem; }
  summary { cursor: pointer; font-weight: 750; }
  dl { display: grid; gap: 0.55rem; }
  dl div { display: grid; grid-template-columns: 7rem 1fr; gap: 0.5rem; }
  dt { font-weight: 750; }
  dd { margin: 0; }
  @media (max-width: 480px) { dl div { grid-template-columns: 1fr; gap: 0.1rem; } }
</style>
