<script lang="ts">
  import type {
    AbsorptionWitnessDto,
    AlgebraAnalysisDto,
    AssociativityWitnessDto,
    CommutativityWitnessDto,
    ContrapositionWitnessDto,
    DeMorganWitnessDto,
    DistributivityWitnessDto,
    DoubleNegationWitnessDto,
    ExcludedMiddleWitnessDto,
    ExplosionWitnessDto,
    IdempotenceWitnessDto,
    InvolutionWitnessDto,
    MatrixCoordinateDto,
    ModusPonensWitnessDto,
    NonContradictionWitnessDto,
  } from "../types";
  import type { EditorOperator } from "../ui-state";
  import ElementAnalysisView from "./ElementAnalysisView.svelte";
  import PropertyResultView from "./PropertyResultView.svelte";

  export let analysis: AlgebraAnalysisDto;
  export let onInspectCells: (cells: MatrixCoordinateDto[]) => void;

  type PropertyFilter = "all" | "failures" | "algebra" | "semantic";
  type SummaryResult = { holds: boolean; witness?: unknown };
  type SummaryRow = {
    label: string;
    category: "algebra" | "semantic";
    result: SummaryResult;
  };

  let filter: PropertyFilter = "all";
  let showFailuresFirst = true;

  $: summaryRows = propertySummary();
  $: failureRows = summaryRows.filter((row) => !row.result.holds);
  $: holdCount = summaryRows.length - failureRows.length;

  const operatorSymbols: Record<string, string> = {
    and: "∧",
    or: "∨",
    implies: "→",
    iff: "↔",
  };

  function symbol(operator: string): string {
    return operatorSymbols[operator] ?? operator;
  }

  function valueNames(ids: number[]): string {
    return ids.length === 0
      ? "None"
      : ids
          .map(
            (id) => analysis.logic.values.find((value) => value.id === id)?.name ?? `ID ${id}`,
          )
          .join(", ");
  }

  function cell(operator: EditorOperator, row: number, column?: number): MatrixCoordinateDto {
    return { coordinateSpace: "denseIndex", operator, row, ...(column === undefined ? {} : { column }) };
  }

  function commutativityCells(operator: EditorOperator, witness?: CommutativityWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell(operator, witness.a, witness.b), cell(operator, witness.b, witness.a)];
  }

  function associativityCells(operator: EditorOperator, witness?: AssociativityWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell(operator, witness.a, witness.b), cell(operator, witness.aOpB, witness.c), cell(operator, witness.b, witness.c), cell(operator, witness.a, witness.bOpC)];
  }

  function idempotenceCells(operator: EditorOperator, witness?: IdempotenceWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell(operator, witness.value, witness.value)];
  }

  function distributivityCells(witness?: DistributivityWitnessDto): MatrixCoordinateDto[] {
    if (witness === undefined) return [];
    return witness.orientation === "left"
      ? [cell(witness.inner, witness.b, witness.c), cell(witness.outer, witness.a, witness.innerResult), cell(witness.inner, witness.a, witness.b), cell(witness.inner, witness.a, witness.c), cell(witness.outer, witness.firstBranch, witness.secondBranch)]
      : [cell(witness.inner, witness.a, witness.b), cell(witness.outer, witness.innerResult, witness.c), cell(witness.inner, witness.a, witness.c), cell(witness.inner, witness.b, witness.c), cell(witness.outer, witness.firstBranch, witness.secondBranch)];
  }

  function absorptionCells(witness?: AbsorptionWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell(witness.inner, witness.a, witness.b), cell(witness.outer, witness.a, witness.innerResult)];
  }

  function involutionCells(witness?: InvolutionWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("not", witness.value), cell("not", witness.negated)];
  }

  function deMorganCells(witness?: DeMorganWitnessDto): MatrixCoordinateDto[] {
    if (witness === undefined) return [];
    const inner = witness.law;
    const dual = witness.law === "and" ? "or" : "and";
    return [cell(inner, witness.a, witness.b), cell("not", witness.combined), cell("not", witness.a), cell("not", witness.b), cell(dual, witness.notA, witness.notB)];
  }

  function excludedMiddleCells(witness?: ExcludedMiddleWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("not", witness.value), cell("or", witness.value, witness.negated)];
  }

  function nonContradictionCells(witness?: NonContradictionWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("not", witness.value), cell("and", witness.value, witness.negated), cell("not", witness.contradiction)];
  }

  function doubleNegationCells(witness?: DoubleNegationWitnessDto): MatrixCoordinateDto[] {
    if (witness === undefined) return [];
    const implication = witness.direction === "introduction"
      ? cell("implies", witness.value, witness.doubleNegated)
      : cell("implies", witness.doubleNegated, witness.value);
    return [cell("not", witness.value), cell("not", witness.negated), implication];
  }

  function modusPonensCells(witness?: ModusPonensWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("implies", witness.antecedent, witness.consequent)];
  }

  function contrapositionCells(witness?: ContrapositionWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("implies", witness.antecedent, witness.consequent), cell("not", witness.consequent), cell("not", witness.antecedent), cell("implies", witness.notConsequent, witness.notAntecedent)];
  }

  function explosionCells(witness?: ExplosionWitnessDto): MatrixCoordinateDto[] {
    return witness === undefined ? [] : [cell("not", witness.contradictionValue)];
  }

  function propertySummary(): SummaryRow[] {
    const binary = analysis.binaryOperations.flatMap((operation) => [
      { label: `${operation.operator.toUpperCase()} commutativity`, category: "algebra" as const, result: operation.commutativity },
      { label: `${operation.operator.toUpperCase()} associativity`, category: "algebra" as const, result: operation.associativity },
      { label: `${operation.operator.toUpperCase()} idempotence`, category: "algebra" as const, result: operation.idempotence },
    ]);
    return [
      ...binary,
      { label: "AND distributes over OR · left", category: "algebra", result: analysis.relationships.distributivity.andOverOrLeft },
      { label: "AND distributes over OR · right", category: "algebra", result: analysis.relationships.distributivity.andOverOrRight },
      { label: "OR distributes over AND · left", category: "algebra", result: analysis.relationships.distributivity.orOverAndLeft },
      { label: "OR distributes over AND · right", category: "algebra", result: analysis.relationships.distributivity.orOverAndRight },
      { label: "AND absorbs OR", category: "algebra", result: analysis.relationships.absorption.andAbsorbsOr },
      { label: "OR absorbs AND", category: "algebra", result: analysis.relationships.absorption.orAbsorbsAnd },
      { label: "Negation involution", category: "algebra", result: analysis.negation.involution },
      { label: "De Morgan AND", category: "algebra", result: analysis.negation.deMorganAnd },
      { label: "De Morgan OR", category: "algebra", result: analysis.negation.deMorganOr },
      { label: "Excluded middle", category: "semantic", result: analysis.semanticLaws.excludedMiddle },
      { label: "Non-contradiction", category: "semantic", result: analysis.semanticLaws.nonContradiction },
      { label: "Double-negation introduction", category: "semantic", result: analysis.semanticLaws.doubleNegation.introduction },
      { label: "Double-negation elimination", category: "semantic", result: analysis.semanticLaws.doubleNegation.elimination },
      { label: "Modus ponens", category: "semantic", result: analysis.semanticLaws.modusPonens },
      { label: "Pointwise contraposition", category: "semantic", result: analysis.semanticLaws.contraposition },
      { label: "Explosion", category: "semantic", result: analysis.semanticLaws.explosion },
    ];
  }

  function witnessText(witness: unknown): string {
    if (witness === undefined || witness === null || typeof witness !== "object") {
      return "A counterexample is available in the detailed property view.";
    }
    return Object.entries(witness as Record<string, unknown>)
      .map(([key, value]) => {
        const readable = key.replace(/([A-Z])/g, " $1").toLocaleLowerCase();
        if (typeof value === "number") {
          return `${readable}: ${analysis.logic.values.find((entry) => entry.id === value)?.name ?? value}`;
        }
        return `${readable}: ${String(value)}`;
      })
      .join(" · ");
  }
</script>

<div class="analysis-stack">
  <section class="analysis-summary" aria-labelledby="property-summary-heading">
    <div>
      <p class="eyebrow">Summary</p>
      <h3 id="property-summary-heading">{holdCount} properties hold <span>·</span> {failureRows.length} fail</h3>
    </div>
    <div class="filters" aria-label="Property filters">
      {#each [
        ["all", "All"],
        ["failures", "Failures"],
        ["algebra", "Algebra"],
        ["semantic", "Semantic laws"],
      ] as option}
        <button type="button" class:active={filter === option[0]} aria-pressed={filter === option[0]} onclick={() => (filter = option[0] as PropertyFilter)}>{option[1]}</button>
      {/each}
      <label><input type="checkbox" bind:checked={showFailuresFirst} /> Show failures first</label>
    </div>
  </section>

  {#if filter === "failures" || showFailuresFirst}
    <section class="failure-summary" aria-labelledby="failure-summary-heading">
      <h3 id="failure-summary-heading">Failing properties</h3>
      {#each failureRows.filter((row) => filter === "failures" || filter === "all" || row.category === filter) as row}
        <details>
          <summary>{row.label}</summary>
          <p>{witnessText(row.result.witness)}</p>
        </details>
      {:else}
        <p class="muted">No failures in this filter.</p>
      {/each}
    </section>
  {/if}

  {#if filter !== "failures" && (filter === "all" || filter === "algebra")}
  <section class="analysis-section">
    <div class="section-heading">
      <div>
        <p class="eyebrow">Algebra</p>
        <h3>Binary operations</h3>
      </div>
      <span>{analysis.logic.valueCount} values</span>
    </div>
    {#each analysis.binaryOperations as operation}
      <article class="operator-card">
        <h4>{operation.operator.toUpperCase()} <span>{symbol(operation.operator)}</span></h4>
        <div class="property-list">
          <PropertyResultView
            label="Commutativity"
            equation={`a ${symbol(operation.operator)} b = b ${symbol(operation.operator)} a`}
            result={operation.commutativity}
            values={analysis.logic.values}
            cells={commutativityCells(operation.operator, operation.commutativity.witness)}
            {onInspectCells}
          />
          <PropertyResultView
            label="Associativity"
            equation={`(a ${symbol(operation.operator)} b) ${symbol(operation.operator)} c = a ${symbol(operation.operator)} (b ${symbol(operation.operator)} c)`}
            result={operation.associativity}
            values={analysis.logic.values}
            cells={associativityCells(operation.operator, operation.associativity.witness)}
            {onInspectCells}
          />
          <PropertyResultView
            label="Idempotence"
            equation={`a ${symbol(operation.operator)} a = a`}
            result={operation.idempotence}
            values={analysis.logic.values}
            cells={idempotenceCells(operation.operator, operation.idempotence.witness)}
            {onInspectCells}
          />
          <ElementAnalysisView
            label="Identity elements"
            analysis={operation.identities}
            values={analysis.logic.values}
          />
          <ElementAnalysisView
            label="Absorbing elements"
            analysis={operation.absorbingElements}
            values={analysis.logic.values}
          />
        </div>
      </article>
    {/each}
  </section>

  <section class="analysis-section">
    <p class="eyebrow">Algebra</p>
    <h3>Connective relationships</h3>
    <div class="property-list relationship-grid">
      <PropertyResultView
        label="AND over OR · left"
        equation="a ∧ (b ∨ c) = (a ∧ b) ∨ (a ∧ c)"
        result={analysis.relationships.distributivity.andOverOrLeft}
        values={analysis.logic.values}
        cells={distributivityCells(analysis.relationships.distributivity.andOverOrLeft.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="AND over OR · right"
        equation="(a ∨ b) ∧ c = (a ∧ c) ∨ (b ∧ c)"
        result={analysis.relationships.distributivity.andOverOrRight}
        values={analysis.logic.values}
        cells={distributivityCells(analysis.relationships.distributivity.andOverOrRight.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="OR over AND · left"
        equation="a ∨ (b ∧ c) = (a ∨ b) ∧ (a ∨ c)"
        result={analysis.relationships.distributivity.orOverAndLeft}
        values={analysis.logic.values}
        cells={distributivityCells(analysis.relationships.distributivity.orOverAndLeft.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="OR over AND · right"
        equation="(a ∧ b) ∨ c = (a ∨ c) ∧ (b ∨ c)"
        result={analysis.relationships.distributivity.orOverAndRight}
        values={analysis.logic.values}
        cells={distributivityCells(analysis.relationships.distributivity.orOverAndRight.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="AND absorbs OR"
        equation="a ∧ (a ∨ b) = a"
        result={analysis.relationships.absorption.andAbsorbsOr}
        values={analysis.logic.values}
        cells={absorptionCells(analysis.relationships.absorption.andAbsorbsOr.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="OR absorbs AND"
        equation="a ∨ (a ∧ b) = a"
        result={analysis.relationships.absorption.orAbsorbsAnd}
        values={analysis.logic.values}
        cells={absorptionCells(analysis.relationships.absorption.orAbsorbsAnd.witness)}
        {onInspectCells}
      />
    </div>
  </section>

  <section class="analysis-section">
    <p class="eyebrow">Negation</p>
    <h3>Negation and De Morgan laws</h3>
    <p class="fixed-points"><strong>Fixed points:</strong> {valueNames(analysis.negation.fixedPoints)}</p>
    <div class="property-list relationship-grid">
      <PropertyResultView
        label="Involution"
        equation="¬¬a = a"
        result={analysis.negation.involution}
        values={analysis.logic.values}
        cells={involutionCells(analysis.negation.involution.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="De Morgan AND"
        equation="¬(a ∧ b) = ¬a ∨ ¬b"
        result={analysis.negation.deMorganAnd}
        values={analysis.logic.values}
        cells={deMorganCells(analysis.negation.deMorganAnd.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="De Morgan OR"
        equation="¬(a ∨ b) = ¬a ∧ ¬b"
        result={analysis.negation.deMorganOr}
        values={analysis.logic.values}
        cells={deMorganCells(analysis.negation.deMorganOr.witness)}
        {onInspectCells}
      />
    </div>
  </section>

  {/if}

  {#if filter !== "failures" && (filter === "all" || filter === "semantic")}
  <section class="analysis-section semantic">
    <p class="eyebrow">Semantic laws</p>
    <h3>Designation-based rules and schemata</h3>
    <p class="muted">These results concern designated values, not raw algebraic equality.</p>
    <div class="property-list relationship-grid">
      <PropertyResultView
        label="Excluded middle"
        equation="D(a ∨ ¬a)"
        result={analysis.semanticLaws.excludedMiddle}
        values={analysis.logic.values}
        cells={excludedMiddleCells(analysis.semanticLaws.excludedMiddle.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Non-contradiction schema"
        equation="D(¬(a ∧ ¬a))"
        result={analysis.semanticLaws.nonContradiction}
        values={analysis.logic.values}
        cells={nonContradictionCells(analysis.semanticLaws.nonContradiction.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Double-negation introduction"
        equation="D(a → ¬¬a)"
        result={analysis.semanticLaws.doubleNegation.introduction}
        values={analysis.logic.values}
        cells={doubleNegationCells(analysis.semanticLaws.doubleNegation.introduction.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Double-negation elimination"
        equation="D(¬¬a → a)"
        result={analysis.semanticLaws.doubleNegation.elimination}
        values={analysis.logic.values}
        cells={doubleNegationCells(analysis.semanticLaws.doubleNegation.elimination.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Modus ponens"
        equation="D(a) and D(a → b) imply D(b)"
        result={analysis.semanticLaws.modusPonens}
        values={analysis.logic.values}
        cells={modusPonensCells(analysis.semanticLaws.modusPonens.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Pointwise contraposition"
        equation="D(a → b) implies D(¬b → ¬a)"
        result={analysis.semanticLaws.contraposition}
        values={analysis.logic.values}
        cells={contrapositionCells(analysis.semanticLaws.contraposition.witness)}
        {onInspectCells}
      />
      <PropertyResultView
        label="Explosion"
        equation="D(a) and D(¬a) imply D(b)"
        result={analysis.semanticLaws.explosion}
        values={analysis.logic.values}
        cells={explosionCells(analysis.semanticLaws.explosion.witness)}
        {onInspectCells}
      />
    </div>
  </section>
  {/if}
</div>

<style>
  .analysis-stack,
  .property-list {
    display: grid;
    gap: 0.65rem;
  }

  .analysis-section {
    padding: 1rem;
    border: 1px solid var(--border);
    border-radius: 0.65rem;
    background: var(--surface);
  }

  .analysis-summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.85rem 1rem;
    border: 1px solid var(--border);
    border-left: 0.25rem solid var(--accent);
    border-radius: 0.65rem;
    background: var(--surface-raised);
  }

  .analysis-summary h3 span {
    color: var(--text-muted);
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
  }

  .filters button.active {
    color: var(--accent-contrast);
    border-color: var(--accent);
    background: var(--accent);
  }

  .filters label {
    display: flex;
    gap: 0.35rem;
    align-items: center;
    margin-left: 0.35rem;
    color: var(--text-muted);
    font-size: 0.82rem;
  }

  .failure-summary {
    padding: 0.85rem 1rem;
    border: 1px solid var(--danger);
    border-radius: 0.65rem;
    background: var(--danger-soft);
  }

  .failure-summary details {
    margin-top: 0.45rem;
  }

  .failure-summary summary {
    cursor: pointer;
    font-weight: 750;
  }

  .failure-summary p {
    margin: 0.3rem 0 0;
    color: var(--text-muted);
  }

  .section-heading {
    display: flex;
    align-items: end;
    justify-content: space-between;
    gap: 1rem;
  }

  .section-heading > span {
    color: var(--text-muted);
    font-size: 0.8rem;
  }

  h3,
  h4,
  p {
    margin: 0;
  }

  h4 {
    margin-bottom: 0.65rem;
  }

  h4 span {
    color: var(--accent);
  }

  .operator-card {
    margin-top: 0.8rem;
    padding: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 0.55rem;
    background: var(--surface-raised);
  }

  .relationship-grid {
    grid-template-columns: repeat(auto-fit, minmax(17rem, 1fr));
    margin-top: 0.8rem;
  }

  .fixed-points,
  .muted {
    margin-top: 0.45rem;
  }

  .semantic {
    border-top: 0.2rem solid var(--accent);
  }
</style>
