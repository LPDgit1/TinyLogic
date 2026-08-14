<script lang="ts">
  import LogicDiffView from "./LogicDiffView.svelte";
  import type {
    AlgebraAnalysisDto,
    EditorSnapshotDto,
    SynthesisCandidateDto,
    SynthesisEstimateDto,
    SynthesisJobDto,
    SynthesisRequestDto,
  } from "../types";
  import type { EditorOperator, EditorValueKey } from "../ui-state";
  import { synthesisOutcomeWording } from "../phase6-state";

  export let snapshot: EditorSnapshotDto | null;
  export let estimate: SynthesisEstimateDto | null;
  export let job: SynthesisJobDto | null;
  export let candidate: SynthesisCandidateDto | null;
  export let initialRequest: SynthesisRequestDto | null = null;
  export let searchedOperator: EditorOperator = "and";
  export let busy = false;
  export let errorMessage: string | null = null;
  export let advanced = false;
  export let onEstimate: (request: SynthesisRequestDto) => Promise<void>;
  export let onStart: (request: SynthesisRequestDto) => Promise<void>;
  export let onCancel: () => Promise<void>;
  export let onInspectCandidate: (index: number) => Promise<void>;
  export let onOpenCandidate: (index: number) => Promise<void>;
  export let onPinCandidate: (index: number) => Promise<void>;

  let operator: EditorOperator = "and";
  let commutative = true;
  let associative = true;
  let idempotent = false;
  let involutive = false;
  let identity: EditorValueKey | null = null;
  let absorber: EditorValueKey | null = null;
  let requiredFixedPoints: EditorValueKey[] = [];
  let forbiddenFixedPoints: EditorValueKey[] = [];
  let andDistributesOverOr = false;
  let orDistributesOverAnd = false;
  let absorption = false;
  let deMorganAnd = false;
  let deMorganOr = false;
  let excludedMiddle = false;
  let nonContradiction = false;
  let modusPonens = false;
  let contraposition = false;
  let explosion = false;
  let maxSearchNodes = 100_000;
  let maxSemanticRows = 2_000_000;
  let maxStoredCandidates = 64;
  let maxNaivePossibilities = 10_000_000;
  let initializedDraftRevision: number | null = null;
  let appliedExternalOperator = searchedOperator;
  let preset = "classical-and";
  let estimatedRequestFingerprint: string | null = null;
  let hydratedRequestFingerprint: string | null = null;
  let requestFingerprint = "";

  $: isBinary = operator !== "not";
  $: running = job?.status === "running";
  $: outcome = job === null ? null : synthesisOutcomeWording(job.status, job.candidateCount);
  // Legacy Svelte tracks dependencies at compile time. Keep the request inputs
  // explicit here: variables read only inside request() would otherwise leave
  // this fingerprint stuck at its initial value after a preset or control edit.
  $: {
    operator;
    commutative;
    associative;
    idempotent;
    involutive;
    identity;
    absorber;
    requiredFixedPoints;
    forbiddenFixedPoints;
    andDistributesOverOr;
    orDistributesOverAnd;
    absorption;
    deMorganAnd;
    deMorganOr;
    excludedMiddle;
    nonContradiction;
    modusPonens;
    contraposition;
    explosion;
    maxSearchNodes;
    maxSemanticRows;
    maxStoredCandidates;
    maxNaivePossibilities;
    requestFingerprint = JSON.stringify(request());
  }
  $: estimateCurrent = estimate !== null && estimatedRequestFingerprint === requestFingerprint;
  $: if (
    initialRequest !== null &&
    JSON.stringify(initialRequest) !== hydratedRequestFingerprint
  ) {
    hydrateRequest(initialRequest);
  }
  $: if (searchedOperator !== appliedExternalOperator) {
    operator = searchedOperator;
    appliedExternalOperator = searchedOperator;
    if (operator === "and" && snapshot !== null) {
      identity = snapshot.trueValue;
      absorber = snapshot.falseValue;
    }
  }
  $: if (snapshot !== null && initializedDraftRevision !== snapshot.draftRevision) {
    initializedDraftRevision = snapshot.draftRevision;
    if (operator === "and") {
      identity = snapshot.trueValue;
      absorber = snapshot.falseValue;
    }
  }

  function nullableKey(event: Event): EditorValueKey | null {
    const value = (event.currentTarget as HTMLSelectElement).value;
    return value === "" ? null : Number(value);
  }

  function hydrateRequest(saved: SynthesisRequestDto): void {
    const savedFingerprint = JSON.stringify(saved);
    const replacesLocalRequest = JSON.stringify(request()) !== savedFingerprint;
    hydratedRequestFingerprint = savedFingerprint;
    operator = saved.operator;
    commutative = saved.commutative;
    associative = saved.associative;
    idempotent = saved.idempotent;
    involutive = saved.involutive;
    identity = saved.twoSidedIdentity;
    absorber = saved.twoSidedAbsorber;
    requiredFixedPoints = [...saved.requiredFixedPoints];
    forbiddenFixedPoints = [...saved.forbiddenFixedPoints];
    andDistributesOverOr = saved.andDistributesOverOr;
    orDistributesOverAnd = saved.orDistributesOverAnd;
    absorption = saved.absorption;
    deMorganAnd = saved.deMorganAnd;
    deMorganOr = saved.deMorganOr;
    excludedMiddle = saved.excludedMiddle;
    nonContradiction = saved.nonContradiction;
    modusPonens = saved.modusPonens;
    contraposition = saved.contraposition;
    explosion = saved.explosion;
    maxSearchNodes = saved.maxSearchNodes;
    maxSemanticRows = saved.maxSemanticRows;
    maxStoredCandidates = saved.maxStoredCandidates;
    maxNaivePossibilities = saved.maxNaivePossibilities;
    if (replacesLocalRequest) estimatedRequestFingerprint = null;
  }

  function toggleKey(
    keys: EditorValueKey[],
    key: EditorValueKey,
    checked: boolean,
  ): EditorValueKey[] {
    return checked ? [...new Set([...keys, key])] : keys.filter((candidate) => candidate !== key);
  }

  function candidateUnary(): number[] {
    return candidate?.inspection[searchedOperator] as number[];
  }

  function candidateBinary(): number[][] {
    return candidate?.inspection[searchedOperator] as number[][];
  }

  function propertyProfile() {
    if (candidate === null) return [];
    const operation = (analysis: AlgebraAnalysisDto, name: EditorOperator) =>
      analysis.binaryOperations.find((entry) => entry.operator === name);
    const rows = [
      { label: "AND associative", candidate: operation(candidate.analysis, "and")?.associativity.holds ?? false, base: candidate.baseAnalysis === undefined ? null : operation(candidate.baseAnalysis, "and")?.associativity.holds ?? false },
      { label: "AND idempotent", candidate: operation(candidate.analysis, "and")?.idempotence.holds ?? false, base: candidate.baseAnalysis === undefined ? null : operation(candidate.baseAnalysis, "and")?.idempotence.holds ?? false },
      { label: "OR associative", candidate: operation(candidate.analysis, "or")?.associativity.holds ?? false, base: candidate.baseAnalysis === undefined ? null : operation(candidate.baseAnalysis, "or")?.associativity.holds ?? false },
      { label: "Excluded middle", candidate: candidate.analysis.semanticLaws.excludedMiddle.holds, base: candidate.baseAnalysis?.semanticLaws.excludedMiddle.holds ?? null },
      { label: "Modus ponens", candidate: candidate.analysis.semanticLaws.modusPonens.holds, base: candidate.baseAnalysis?.semanticLaws.modusPonens.holds ?? null },
      { label: "Explosion", candidate: candidate.analysis.semanticLaws.explosion.holds, base: candidate.baseAnalysis?.semanticLaws.explosion.holds ?? null },
    ];
    return rows;
  }

  function request(): SynthesisRequestDto {
    return {
      operator,
      commutative: isBinary && commutative,
      associative: isBinary && associative,
      idempotent: isBinary && idempotent,
      involutive: !isBinary && involutive,
      twoSidedIdentity: isBinary ? identity : null,
      twoSidedAbsorber: isBinary ? absorber : null,
      requiredFixedPoints: isBinary ? [] : requiredFixedPoints,
      forbiddenFixedPoints: isBinary ? [] : forbiddenFixedPoints,
      andDistributesOverOr,
      orDistributesOverAnd,
      absorption,
      deMorganAnd,
      deMorganOr,
      excludedMiddle,
      nonContradiction,
      modusPonens,
      contraposition,
      explosion,
      maxSearchNodes,
      maxSemanticRows,
      maxStoredCandidates,
      maxNaivePossibilities,
    };
  }

  function applyPreset(): void {
    commutative = false;
    associative = false;
    idempotent = false;
    involutive = false;
    identity = null;
    absorber = null;
    requiredFixedPoints = [];
    forbiddenFixedPoints = [];
    andDistributesOverOr = false;
    orDistributesOverAnd = false;
    absorption = false;
    deMorganAnd = false;
    deMorganOr = false;

    if (preset === "classical-and") {
      operator = "and";
      commutative = true;
      associative = true;
      idempotent = true;
      identity = snapshot?.trueValue ?? null;
      absorber = snapshot?.falseValue ?? null;
    } else if (preset === "classical-or") {
      operator = "or";
      commutative = true;
      associative = true;
      idempotent = true;
      identity = snapshot?.falseValue ?? null;
      absorber = snapshot?.trueValue ?? null;
    } else if (preset === "commutative") {
      commutative = true;
    } else if (preset === "lattice-meet") {
      operator = "and";
      commutative = true;
      associative = true;
      idempotent = true;
      absorption = true;
    } else if (preset === "involutive-not") {
      operator = "not";
      involutive = true;
    }
  }

  async function estimateCurrentRequest(): Promise<void> {
    const current = request();
    const fingerprint = JSON.stringify(current);
    await onEstimate(current);
    estimatedRequestFingerprint = fingerprint;
  }

  async function startCurrentRequest(): Promise<void> {
    if (!estimateCurrent) return;
    await onStart(request());
  }
</script>

<div class="synthesis-shell">
  <section class="panel" aria-labelledby="synthesis-heading">
    <div class="panel-heading">
      <div>
        <p class="eyebrow">Constraint-first finite algebra</p>
        <h2 id="synthesis-heading">Synthesis Laboratory</h2>
      </div>
      <span>Local · deterministic · bounded</span>
    </div>
    {#if snapshot === null}
      <div class="empty-state"><h3>No Matrix Editor draft</h3><p>Clone or create a logic, then mark target cells Incomplete.</p></div>
    {:else}
      <p class="muted">Source draft: <strong>{snapshot.name}</strong>. Only missing cells of the selected operator are synthesized; all other operators must be complete.</p>
      <div class="guided-step"><span>1</span><strong>What should TinyLogic complete?</strong></div>
      <div class="preset-row">
        <label>Constraint preset
          <select bind:value={preset} disabled={running}>
            <option value="classical-and">Classical-like AND</option>
            <option value="classical-or">Classical-like OR</option>
            <option value="commutative">Commutative operation</option>
            <option value="lattice-meet">Lattice-like meet</option>
            <option value="involutive-not">Involutive negation</option>
          </select>
        </label>
        <button type="button" disabled={running} onclick={applyPreset}>Use preset</button>
        <small>Presets populate the explicit controls below; nothing is hidden.</small>
      </div>
      <div class="configuration-grid">
        <label>Operator
          <select bind:value={operator} disabled={running}>
            <option value="not">NOT</option><option value="and">AND</option><option value="or">OR</option><option value="implies">IMPLIES</option><option value="iff">IFF</option>
          </select>
        </label>
        {#if isBinary}
          <label>Two-sided identity
            <select value={identity ?? ""} onchange={(event) => (identity = nullableKey(event))} disabled={running}>
              <option value="">None</option>{#each snapshot.values as value}<option value={value.key}>{value.name}</option>{/each}
            </select>
          </label>
          <label>Two-sided absorber
            <select value={absorber ?? ""} onchange={(event) => (absorber = nullableKey(event))} disabled={running}>
              <option value="">None</option>{#each snapshot.values as value}<option value={value.key}>{value.name}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      <div class="guided-step"><span>2</span><strong>What properties should it satisfy?</strong></div>
      <fieldset class="constraint-grid" disabled={running}>
        <legend>Constraints</legend>
        {#if isBinary}
          <label><input type="checkbox" bind:checked={commutative} /> Commutative</label>
          <label><input type="checkbox" bind:checked={associative} /> Associative</label>
          <label><input type="checkbox" bind:checked={idempotent} /> Idempotent</label>
        {:else}
          <label><input type="checkbox" bind:checked={involutive} /> Involutive</label>
        {/if}
      </fieldset>
      {#if !isBinary}
        <fieldset class="fixed-point-grid" disabled={running}>
          <legend>NOT fixed points</legend>
          {#each snapshot.values as value}
            <div class="fixed-point-row">
              <span>{value.name}</span>
              <label><input type="checkbox" checked={requiredFixedPoints.includes(value.key)} onchange={(event) => (requiredFixedPoints = toggleKey(requiredFixedPoints, value.key, (event.currentTarget as HTMLInputElement).checked))} /> Required</label>
              <label><input type="checkbox" checked={forbiddenFixedPoints.includes(value.key)} onchange={(event) => (forbiddenFixedPoints = toggleKey(forbiddenFixedPoints, value.key, (event.currentTarget as HTMLInputElement).checked))} /> Forbidden</label>
            </div>
          {/each}
        </fieldset>
      {/if}
      <details class="constraint-details">
        <summary>Cross-operation and designation constraints</summary>
        <fieldset class="constraint-grid" disabled={running}>
          <legend>Reuse the Laboratory's quantified definitions</legend>
          <label><input type="checkbox" bind:checked={andDistributesOverOr} /> AND distributes over OR</label>
          <label><input type="checkbox" bind:checked={orDistributesOverAnd} /> OR distributes over AND</label>
          <label><input type="checkbox" bind:checked={absorption} /> Both absorption laws</label>
          <label><input type="checkbox" bind:checked={deMorganAnd} /> De Morgan AND</label>
          <label><input type="checkbox" bind:checked={deMorganOr} /> De Morgan OR</label>
          <label><input type="checkbox" bind:checked={excludedMiddle} /> Excluded middle</label>
          <label><input type="checkbox" bind:checked={nonContradiction} /> Non-contradiction</label>
          <label><input type="checkbox" bind:checked={modusPonens} /> Modus ponens</label>
          <label><input type="checkbox" bind:checked={contraposition} /> Contraposition</label>
          <label><input type="checkbox" bind:checked={explosion} /> Explosion</label>
        </fieldset>
      </details>
      <div class="budget-grid">
        <label>Search-node budget<input type="number" min="1" max="1000000" bind:value={maxSearchNodes} disabled={running} /></label>
        {#if advanced}
          <label>Semantic-row budget<input type="number" min="1" max="10000000" bind:value={maxSemanticRows} disabled={running} /></label>
          <label>Stored-candidate limit<input type="number" min="1" max="128" bind:value={maxStoredCandidates} disabled={running} /></label>
          <label>Effective-space safety limit<input type="number" min="1" max="100000000" bind:value={maxNaivePossibilities} disabled={running} /></label>
        {/if}
      </div>
      <div class="guided-step"><span>3</span><strong>Review the checked search size</strong></div>
      <div class="synthesis-actions">
        <button type="button" disabled={busy || running} onclick={() => void estimateCurrentRequest()}>Estimate search size</button>
        {#if estimate !== null && !estimateCurrent}
          <span class="muted">The constraints changed; estimate again before searching.</span>
        {/if}
      </div>
      {#if estimateCurrent && estimate !== null}
        <dl class="metric-grid" aria-label="Current checked search estimate">
          <div><dt>Missing cells</dt><dd>{estimate.unknownCellCount}</dd></div>
          <div><dt>Fixed immediately</dt><dd>{estimate.immediatelyFixedCells}</dd></div>
          <div><dt>Independent choices</dt><dd>{estimate.independentUnknownCount}</dd></div>
          <div><dt>Naive possibilities</dt><dd>{estimate.naivePossibilities.toLocaleString()}</dd></div>
          <div><dt>After propagation</dt><dd>{estimate.effectivePossibilities.toLocaleString()}</dd></div>
          <div><dt>Node budget</dt><dd>{estimate.configuredNodeBudget.toLocaleString()}</dd></div>
        </dl>
      {/if}
      <div class="synthesis-actions">
        <span class="guided-step compact-step"><span>4</span><strong>Search</strong></span>
        <button class="primary" type="button" disabled={busy || running || !estimateCurrent} onclick={() => void startCurrentRequest()}>{job === null ? "Synthesize missing cells" : "Restart synthesis"}</button>
        {#if running}<button class="danger-button" type="button" onclick={() => void onCancel()}>Cancel</button>{/if}
      </div>
    {/if}
    {#if errorMessage !== null}<div class="alert error" role="alert">{errorMessage}</div>{/if}
  </section>

  {#if job !== null}
    <section class="panel" aria-labelledby="progress-heading" aria-live="polite" aria-busy={running}>
      <div class="panel-heading"><div><p class="eyebrow">5 · Results</p><h3 id="progress-heading">{outcome?.headline}</h3></div><span>{outcome?.candidateSummary ?? "No candidate stored"}</span></div>
      {#if !advanced}<p class="muted">{job.progress.partialNodesVisited.toLocaleString()} search nodes explored. Detailed research counters are available in Advanced mode.</p>{/if}
      {#if advanced}
      <dl class="metric-grid">
        <div><dt>Nodes explored</dt><dd>{job.progress.partialNodesVisited.toLocaleString()}</dd></div>
        <div><dt>Current depth</dt><dd>{job.progress.currentDepth.toLocaleString()}</dd></div>
        <div><dt>Pruned branches</dt><dd>{job.progress.prunedNodes.toLocaleString()}</dd></div>
        <div><dt>Complete candidates</dt><dd>{job.progress.completedCandidates.toLocaleString()}</dd></div>
        <div><dt>Raw solutions</dt><dd>{job.progress.rawSolutions.toLocaleString()}</dd></div>
        <div><dt>Isomorphic duplicates</dt><dd>{job.progress.isomorphicDuplicates.toLocaleString()}</dd></div>
        <div><dt>Unique classes</dt><dd>{job.progress.uniqueClasses.toLocaleString()}</dd></div>
        <div><dt>Semantic rows</dt><dd>{job.progress.semanticRowsCharged.toLocaleString()}</dd></div>
      </dl>
      {/if}
      {#if advanced && Object.keys(job.progress.pruneCountByConstraint).length > 0}
        <details><summary>Pruning by constraint</summary><dl class="metric-grid">{#each Object.entries(job.progress.pruneCountByConstraint) as [constraint, count]}<div><dt>{constraint}</dt><dd>{count.toLocaleString()}</dd></div>{/each}</dl></details>
      {/if}
      {#if job.exhaustion !== undefined}<div class="alert warning">Budget exhausted for {job.exhaustion.resource}: {job.exhaustion.consumed.toLocaleString()} / {job.exhaustion.limit.toLocaleString()}. This is not a proof of no solution.</div>{/if}
      {#if job.status === "cancelled"}<div class="alert warning">Search cancelled locally. Deterministic restart remains available.</div>{/if}
      {#if job.error !== undefined}<div class="alert error" role="alert">{job.error.message}</div>{/if}
      {#if job.candidateCount > 0}
        <div class="candidate-list">
          {#each Array(job.candidateCount) as _, index}
            <button type="button" class:active={candidate?.index === index} aria-pressed={candidate?.index === index} disabled={busy} onclick={() => void onInspectCandidate(index)}>Candidate {index + 1}</button>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  {#if candidate !== null}
    <section class="panel candidate-detail" aria-labelledby="candidate-heading">
      <div class="panel-heading"><div><p class="eyebrow">Unique class {candidate.index + 1}</p><h3 id="candidate-heading">{candidate.logic.name}</h3></div><div class="candidate-actions"><button type="button" onclick={() => void onPinCandidate(candidate.index)}>Pin candidate</button><button class="primary" type="button" onclick={() => void onOpenCandidate(candidate.index)}>Add candidate to workspace</button></div></div>
      {#if candidate.knownLogic !== undefined}
        <div class="known-match">Isomorphic to <strong>{candidate.knownLogic.logicName}</strong> via a verified value bijection.
          <details><summary>Inspect mapping</summary><ul>{#each candidate.knownLogic.mapping as mapped, source}<li>{candidate.logic.values[source]?.name} → value {mapped}</li>{/each}</ul></details>
        </div>
      {/if}
      {#if advanced}<p class="muted"><code>{candidate.canonicalFingerprint}</code></p>{/if}
      <div class="table-scroll">
        {#if searchedOperator === "not"}
          <table><thead><tr><th>NOT input</th><th>Output</th></tr></thead><tbody>{#each candidate.logic.values as value}<tr><th>{value.name}</th><td>{candidate.logic.values[candidateUnary()[value.id]]?.name}</td></tr>{/each}</tbody></table>
        {:else}
          <table><thead><tr><th>{searchedOperator.toUpperCase()} row \ column</th>{#each candidate.logic.values as value}<th>{value.name}</th>{/each}</tr></thead><tbody>{#each candidate.logic.values as row}<tr><th>{row.name}</th>{#each candidateBinary()[row.id] as output}<td>{candidate.logic.values[output]?.name}</td>{/each}</tr>{/each}</tbody></table>
        {/if}
      </div>
      <div class="table-scroll property-profile">
        <table><caption>Certified property profile</caption><thead><tr><th>Property</th>{#if candidate.baseAnalysis !== undefined}<th>Base</th>{/if}<th>Candidate</th></tr></thead><tbody>{#each propertyProfile() as property}<tr><th>{property.label}</th>{#if candidate.baseAnalysis !== undefined}<td>{property.base ? "✓" : "✗"}</td>{/if}<td>{property.candidate ? "✓" : "✗"}</td></tr>{/each}</tbody></table>
      </div>
      {#if candidate.baseDiff !== undefined}<LogicDiffView diff={candidate.baseDiff} {advanced} />{/if}
    </section>
  {/if}
</div>

<style>
  .synthesis-shell,
  .candidate-detail {
    display: grid;
    gap: 0.8rem;
  }

  .configuration-grid,
  .budget-grid,
  .constraint-grid,
  .fixed-point-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 0.65rem;
    margin-top: 0.75rem;
  }

  .guided-step {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.85rem;
  }

  .guided-step > span:first-child {
    display: grid;
    width: 1.65rem;
    height: 1.65rem;
    place-items: center;
    border-radius: 50%;
    color: var(--accent-contrast);
    background: var(--accent);
    font-size: 0.78rem;
    font-weight: 800;
  }

  .compact-step {
    margin: 0 0.25rem 0 0;
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.55rem;
    margin-top: 0.6rem;
    padding: 0.65rem;
    border-radius: 0.5rem;
    background: var(--surface-raised);
  }

  .preset-row label {
    display: grid;
    gap: 0.25rem;
  }

  .preset-row small {
    color: var(--text-muted);
  }

  .constraint-details,
  .fixed-point-grid {
    margin-top: 0.75rem;
  }

  .constraint-details summary {
    cursor: pointer;
    font-weight: 700;
  }

  .fixed-point-row {
    display: grid;
    grid-template-columns: minmax(5rem, 1fr) auto auto;
    gap: 0.5rem;
    align-items: center;
  }

  .constraint-grid label {
    display: flex;
    align-items: center;
  }

  .synthesis-actions,
  .candidate-list,
  .candidate-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.8rem;
  }

  .candidate-list button.active {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  h3,
  p {
    margin: 0;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 0.4rem;
    border: 1px solid var(--border);
    text-align: center;
  }

  .known-match {
    padding: 0.6rem;
    border-radius: 0.45rem;
    background: var(--success-soft);
  }
</style>
