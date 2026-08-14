<script module lang="ts">
  export interface FuzzyFamilyOption {
    id: string;
    label: string;
    description?: string;
  }

  export type FuzzyPrimitive = "not" | "and" | "or" | "implies" | "iff";

  export interface FuzzySampleExtremum {
    value: number;
    location: Readonly<Record<string, number>>;
  }

  /** One backend batch result for one requested family. */
  export interface FuzzySampleResponse {
    familyId: string;
    familyLabel: string;
    xVariable: string;
    yVariable: string | null;
    fixedAssignments: Readonly<Record<string, number>>;
    resolution: number;
    /** Row-major values for 2D; increasing x for 1D. */
    values: readonly number[];
    sampledMinimum: FuzzySampleExtremum;
    sampledMaximum: FuzzySampleExtremum;
  }

  export interface FuzzySampleRequest {
    target:
      | { kind: "formula"; formula: string }
      | { kind: "primitive"; primitive: FuzzyPrimitive };
    familyIds: readonly string[];
    xVariable: string;
    yVariable: string | null;
    fixedAssignments: Readonly<Record<string, number>>;
    resolution: number;
  }
</script>

<script lang="ts">
  import FuzzyChart from "./FuzzyChart.svelte";

  export let familyOptions: readonly FuzzyFamilyOption[] = [];
  export let formula = "p | !p";
  export let availableVariables: readonly string[] = ["p", "q"];
  export let samples: readonly FuzzySampleResponse[] = [];
  export let initialRequest: FuzzySampleRequest | null = null;
  export let busy = false;
  export let error: string | null = null;
  export let onFormulaChange: (formula: string) => void = () => undefined;
  export let onRequestSamples: (
    request: FuzzySampleRequest,
  ) => void | Promise<void> = () => undefined;
  export let onExportCsv: (
    responses: readonly FuzzySampleResponse[],
  ) => void | Promise<void> = () => undefined;

  let explorerMode: "formula" | "primitive" = "formula";
  let primitive: FuzzyPrimitive = "not";
  let primaryFamilyId = "";
  let comparisonFamilyIds: string[] = [];
  let xVariable = "p";
  let yVariable = "";
  let fixedAssignments: Record<string, number> = {};
  let oneDimensionalResolution = 201;
  let twoDimensionalResolution = 101;
  let hydratedRequestFingerprint: string | null = null;

  $: familyIds = requestedFamilyIds(primaryFamilyId, comparisonFamilyIds);
  $: if (!familyOptions.some((family) => family.id === primaryFamilyId)) {
    primaryFamilyId = familyOptions[0]?.id ?? "";
  }
  $: {
    const validComparisonIds = comparisonFamilyIds.filter(
      (id) => id !== primaryFamilyId && familyOptions.some((family) => family.id === id),
    );
    if (
      validComparisonIds.length !== comparisonFamilyIds.length ||
      validComparisonIds.some((id, index) => id !== comparisonFamilyIds[index])
    ) {
      comparisonFamilyIds = validComparisonIds;
    }
  }
  $: if (!availableVariables.includes(xVariable)) xVariable = availableVariables[0] ?? "";
  $: if (yVariable !== "" && (!availableVariables.includes(yVariable) || yVariable === xVariable)) {
    yVariable = "";
  }
  $: formulaDimensions = yVariable === "" ? 1 : 2;
  $: primitiveDimensions = primitive === "not" ? 1 : 2;
  $: dimensions = explorerMode === "primitive" ? primitiveDimensions : formulaDimensions;
  $: resolution = dimensions === 1 ? oneDimensionalResolution : twoDimensionalResolution;
  $: activeXVariable = explorerMode === "primitive" ? "x" : xVariable;
  $: activeYVariable =
    explorerMode === "primitive"
      ? primitiveDimensions === 2
        ? "y"
        : null
      : yVariable || null;
  $: otherVariables =
    explorerMode === "formula"
      ? availableVariables.filter((variable) => variable !== xVariable && variable !== yVariable)
      : [];
  $: currentFixedAssignments = Object.fromEntries(
    otherVariables.map((variable) => [variable, clampUnit(fixedAssignments[variable] ?? 0.5)]),
  );
  $: canAnalyze =
    !busy &&
    familyIds.length > 0 &&
    activeXVariable.trim() !== "" &&
    (explorerMode === "primitive" || (formula.trim() !== "" && availableVariables.length > 0));
  $: if (
    initialRequest !== null &&
    JSON.stringify(initialRequest) !== hydratedRequestFingerprint &&
    (initialRequest.target.kind === "primitive" ||
      availableVariables.includes(initialRequest.xVariable))
  ) {
    hydrateRequest(initialRequest);
  }

  function hydrateRequest(request: FuzzySampleRequest): void {
    hydratedRequestFingerprint = JSON.stringify(request);
    explorerMode = request.target.kind;
    if (request.target.kind === "primitive") primitive = request.target.primitive;
    primaryFamilyId = request.familyIds[0] ?? familyOptions[0]?.id ?? "";
    comparisonFamilyIds = request.familyIds.slice(1);
    xVariable = request.xVariable;
    yVariable = request.yVariable ?? "";
    fixedAssignments = { ...request.fixedAssignments };
    if (request.yVariable === null) oneDimensionalResolution = request.resolution;
    else twoDimensionalResolution = request.resolution;
  }

  function updateFormula(source: string): void {
    formula = source;
    onFormulaChange(source);
  }

  function requestedFamilyIds(primary: string, comparisons: readonly string[]): string[] {
    return [...new Set([primary, ...comparisons].filter(Boolean))];
  }

  function toggleComparison(familyId: string, checked: boolean): void {
    comparisonFamilyIds = checked
      ? [...new Set([...comparisonFamilyIds, familyId])]
      : comparisonFamilyIds.filter((id) => id !== familyId);
  }

  function clampUnit(value: number): number {
    return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
  }

  function updateFixedAssignment(variable: string, requested: number): void {
    fixedAssignments = { ...fixedAssignments, [variable]: clampUnit(requested) };
  }

  function updateResolution(requested: number): void {
    const fallback = dimensions === 1 ? 201 : 101;
    const next = Number.isFinite(requested)
      ? Math.min(201, Math.max(2, Math.trunc(requested)))
      : fallback;
    if (dimensions === 1) oneDimensionalResolution = next;
    else twoDimensionalResolution = next;
  }

  function makeRequest(): FuzzySampleRequest {
    return {
      target:
        explorerMode === "formula"
          ? { kind: "formula", formula }
          : { kind: "primitive", primitive },
      familyIds,
      xVariable: activeXVariable,
      yVariable: activeYVariable,
      fixedAssignments: currentFixedAssignments,
      resolution,
    };
  }

  function requestSamples(): void {
    if (canAnalyze) void onRequestSamples(makeRequest());
  }
</script>

<section class="fuzzy-lab" aria-labelledby="fuzzy-lab-heading">
  <header class="lab-heading">
    <div>
      <p class="eyebrow">Continuous semantics explorer</p>
      <h2 id="fuzzy-lab-heading">Fuzzy Lab</h2>
      <p>
        Values are degrees in [0,1]. The selected fuzzy family determines connective meanings.
      </p>
    </div>
    <button
      type="button"
      class="export-button"
      disabled={busy || samples.length === 0}
      onclick={() => void onExportCsv(samples)}
    >Export sampled CSV</button>
  </header>

  <aside class="sampling-notice" aria-label="Sampling limitation">
    <strong>Sampled analysis.</strong>
    Plots are numerical samples. Sampling is not mathematical proof over the continuum.
  </aside>

  <div class="lab-layout">
    <form class="controls" onsubmit={(event) => { event.preventDefault(); requestSamples(); }}>
      <fieldset>
        <legend>What should be explored?</legend>
        <label class="choice">
          <input type="radio" name="fuzzy-target" value="formula" bind:group={explorerMode} />
          Formula
        </label>
        <label class="choice">
          <input type="radio" name="fuzzy-target" value="primitive" bind:group={explorerMode} />
          Primitive connective
        </label>
      </fieldset>

      {#if explorerMode === "formula"}
        <label>
          <span>Formula</span>
          <input
            type="text"
            value={formula}
            spellcheck="false"
            autocomplete="off"
            oninput={(event) => updateFormula((event.currentTarget as HTMLInputElement).value)}
          />
        </label>

        <div class="variable-grid">
          <label>
            <span>X variable</span>
            <select bind:value={xVariable}>
              {#each availableVariables as variable}<option value={variable}>{variable}</option>{/each}
            </select>
          </label>
          <label>
            <span>Y variable (optional)</span>
            <select bind:value={yVariable}>
              <option value="">One-dimensional curve</option>
              {#each availableVariables.filter((variable) => variable !== xVariable) as variable}
                <option value={variable}>{variable}</option>
              {/each}
            </select>
          </label>
        </div>

        {#if otherVariables.length > 0}
          <fieldset class="fixed-values">
            <legend>Fixed remaining variables</legend>
            {#each otherVariables as variable}
              <div class="fixed-value">
                <label for={`fixed-range-${variable}`}>{variable}</label>
                <input
                  id={`fixed-range-${variable}`}
                  type="range"
                  min="0"
                  max="1"
                  step="0.01"
                  value={currentFixedAssignments[variable]}
                  oninput={(event) => updateFixedAssignment(variable, Number((event.currentTarget as HTMLInputElement).value))}
                />
                <input
                  aria-label={`${variable} fixed numeric value`}
                  type="number"
                  min="0"
                  max="1"
                  step="0.01"
                  value={currentFixedAssignments[variable]}
                  onchange={(event) => updateFixedAssignment(variable, Number((event.currentTarget as HTMLInputElement).value))}
                />
              </div>
            {/each}
          </fieldset>
        {/if}
      {:else}
        <label>
          <span>Primitive connective</span>
          <select bind:value={primitive}>
            <option value="not">NOT — one-dimensional</option>
            <option value="and">AND — two-dimensional</option>
            <option value="or">OR — two-dimensional</option>
            <option value="implies">IMPLIES — two-dimensional</option>
            <option value="iff">IFF — two-dimensional</option>
          </select>
        </label>
      {/if}

      <label>
        <span>Primary fuzzy family</span>
        <select bind:value={primaryFamilyId} disabled={familyOptions.length === 0}>
          {#each familyOptions as family}
            <option value={family.id}>{family.label}</option>
          {/each}
        </select>
      </label>

      <fieldset class="comparison-families">
        <legend>Compare additional families</legend>
        {#each familyOptions.filter((family) => family.id !== primaryFamilyId) as family}
          <label class="choice" title={family.description ?? family.label}>
            <input
              type="checkbox"
              checked={comparisonFamilyIds.includes(family.id)}
              onchange={(event) => toggleComparison(family.id, (event.currentTarget as HTMLInputElement).checked)}
            />
            {family.label}
          </label>
        {/each}
      </fieldset>

      <label>
        <span>Resolution {dimensions === 2 ? "per axis" : ""}</span>
        <input
          type="number"
          min="2"
          max="201"
          step="1"
          value={resolution}
          onchange={(event) => updateResolution(Number((event.currentTarget as HTMLInputElement).value))}
        />
        <small>
          Default: {dimensions === 1 ? "201 samples" : "101 × 101"}; maximum 201 per axis.
        </small>
      </label>

      <div class="request-summary">
        <strong>{dimensions === 1 ? "1D sampled curve" : "2D sampled heatmap"}</strong>
        <span>{familyIds.length} {familyIds.length === 1 ? "family" : "families"}</span>
        <span>{dimensions === 1 ? resolution : `${resolution} × ${resolution}`} samples</span>
      </div>

      <button type="submit" class="primary" disabled={!canAnalyze}>
        {busy ? "Sampling…" : "Analyze sampled range"}
      </button>
    </form>

    <section class="results" aria-live="polite" aria-busy={busy}>
      {#if error !== null}
        <p class="error" role="alert">{error}</p>
      {/if}
      {#if samples.length === 0 && !busy && error === null}
        <div class="empty-state">
          <strong>No sampled result yet</strong>
          <p>Choose a family and sampling grid, then analyze the sampled range.</p>
        </div>
      {:else}
        {#each samples as sample (`${sample.familyId}:${sample.xVariable}:${sample.yVariable ?? "1d"}`)}
          <FuzzyChart {sample} />
        {/each}
      {/if}
    </section>
  </div>
</section>

<style>
  .fuzzy-lab {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }

  .lab-heading {
    display: flex;
    align-items: start;
    justify-content: space-between;
    gap: 1rem;
  }

  h2,
  p {
    margin: 0;
  }

  .eyebrow {
    color: var(--accent, #145e75);
    font-size: 0.76rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  button,
  input,
  select {
    font: inherit;
  }

  button,
  select,
  input[type="text"],
  input[type="number"] {
    min-height: 2.35rem;
    border: 1px solid var(--border, #b8c5d1);
    border-radius: 0.45rem;
    background: var(--surface-raised, #fff);
    color: var(--text-primary, #17232e);
  }

  button {
    padding: 0.48rem 0.8rem;
    cursor: pointer;
  }

  button:disabled {
    cursor: not-allowed;
    opacity: 0.55;
  }

  button.primary {
    border-color: var(--accent, #146b87);
    background: var(--accent, #146b87);
    color: var(--accent-contrast, #fff);
    font-weight: 750;
  }

  .sampling-notice {
    padding: 0.75rem 0.85rem;
    border-left: 0.3rem solid #d69520;
    border-radius: 0.35rem;
    color: #513b0f;
    background: #fff4d6;
  }

  .lab-layout {
    display: grid;
    grid-template-columns: minmax(15rem, 20rem) minmax(0, 1fr);
    gap: 1rem;
    align-items: start;
  }

  .controls {
    display: grid;
    gap: 0.9rem;
    padding: 1rem;
    border: 1px solid var(--border, #cad4df);
    border-radius: 0.8rem;
    background: var(--surface-raised, #fff);
  }

  .controls > label,
  .variable-grid label {
    display: grid;
    gap: 0.3rem;
    color: var(--text-primary, #17232e);
    font-size: 0.84rem;
    font-weight: 700;
  }

  .controls select,
  .controls input[type="text"],
  .controls input[type="number"] {
    width: 100%;
    min-width: 0;
    padding: 0.35rem 0.5rem;
  }

  fieldset {
    display: grid;
    gap: 0.45rem;
    min-width: 0;
    margin: 0;
    padding: 0.7rem;
    border: 1px solid var(--border, #cad4df);
    border-radius: 0.55rem;
  }

  legend {
    padding: 0 0.3rem;
    font-size: 0.79rem;
    font-weight: 750;
  }

  .choice {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    font-size: 0.84rem;
  }

  .variable-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.65rem;
  }

  .fixed-value {
    display: grid;
    grid-template-columns: minmax(2rem, auto) minmax(5rem, 1fr) 4.5rem;
    gap: 0.5rem;
    align-items: center;
  }

  .fixed-value input[type="number"] {
    min-height: 2rem;
  }

  small {
    color: var(--text-muted, #53616f);
    font-weight: 400;
  }

  .request-summary {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }

  .request-summary > * {
    padding: 0.25rem 0.45rem;
    border-radius: 999px;
    background: var(--surface, #eef3f6);
    font-size: 0.75rem;
  }

  .results {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }

  .empty-state,
  .error {
    padding: 1rem;
    border: 1px dashed var(--border, #b8c5d1);
    border-radius: 0.7rem;
    background: var(--surface, #f2f6f8);
  }

  .error {
    border-style: solid;
    border-color: #ce7c7c;
    color: #7a2424;
    background: #ffeded;
  }

  @media (max-width: 64rem) {
    .lab-layout {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 38rem) {
    .lab-heading {
      display: grid;
    }

    .variable-grid {
      grid-template-columns: 1fr;
    }

    .fixed-value {
      grid-template-columns: 2rem minmax(5rem, 1fr);
    }

    .fixed-value input[type="number"] {
      grid-column: 2;
    }
  }
</style>
