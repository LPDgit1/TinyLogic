# TinyLogic Laboratory

`tinylogic::laboratory` is the presentation-neutral Phase 4A analysis layer.
It prepares formulas for structural inspection, exhaustively analyzes validated
finite logics, compares one compiled formula across independent logics, and
performs deliberately bounded separator search. It builds on the existing
semantics-neutral parser/compiler, immutable `FiniteLogic`, and Query API; it
does not introduce a second evaluator or assign semantics in the AST/IR.

All truth values in this API are logic-local `TruthValueId`s. A client should
resolve them through the corresponding `FiniteLogic` when it needs names or
designation. Unless a definition below explicitly mentions designation,
equations compare raw truth values for equality.

## Public entry points

| Entry point | Structured result |
| --- | --- |
| `prepare_formula(source)` | `PreparedFormula` or `FormulaPreparationError` |
| `formula_info(prepared)` / `PreparedFormula::info()` | `FormulaInfo` |
| `ast_graph(prepared)` / `PreparedFormula::ast_graph()` | `AstGraph` |
| `dag_graph(prepared)` / `PreparedFormula::dag_graph()` | `DagGraph` |
| `render_canonical(expr, variable_names)` | fully parenthesized source or `FormulaRenderError` |
| `render_formula(expr)` | fully parenthesized source using deterministic synthetic variable names |
| `analyze_binary_operator(logic, operator)` | `BinaryOperationAnalysis` |
| `analyze_relationships(logic)` | `RelationshipAnalysis` |
| `analyze_negation(logic)` | `NegationAnalysis` |
| `analyze_semantic_laws(logic)` | `SemanticLawAnalysis` |
| `analyze_logic(logic)` | complete `AlgebraAnalysis` containing all of the preceding algebra analyses |
| `compare_formula_across_logics(program, logics, policy)` | one `LogicFormulaComparison` per selected logic, or `QueryError` |
| `find_validity_separator(logic_a, logic_b, options)` | `SeparatorSearchResult` or `SeparatorSearchError` |

The root module re-exports these functions and their public result, graph,
witness, option, and error types. Callers may also use the `formula`,
`algebra`, `compare`, and `separator` submodules directly.

## Formula preparation and structural inspection

`prepare_formula` parses against a fresh `SymbolTable`, retains variable names
in first-appearance assignment order, and compiles the same expression. The
resulting `PreparedFormula` exposes:

- `expression()` for the neutral AST;
- `program()` for the structurally shared `CompiledFormula`;
- `variable_names()` and `variable_count()` for the shared assignment layout;
- `info()`, `ast_graph()`, and `dag_graph()` for structured inspection; and
- `canonical_source()` for unambiguous, fully parenthesized ASCII syntax.

`FormulaPreparationError` preserves whether parsing or compilation failed.
`FormulaRenderError` identifies a `SymbolId` not present in a caller-supplied
rendering layout and rejects layouts containing invalid identifiers, the
reserved lower-case names `true`/`false`, or duplicate names. Consequently,
successful canonical output always remains unambiguous TinyLogic source.

### `FormulaInfo`

`FormulaInfo` reports structural facts only:

- `variables`: distinct names in dense assignment-slot order;
- `ast_node_count`: every syntax occurrence, including repeated leaves and
  repeated subexpressions;
- `ast_depth`: the maximum number of nodes on a root-to-leaf path;
- `dag_node_count`: structurally unique compiled nodes;
- `compiled_instruction_count`: emitted instruction count;
- `register_count`: evaluator registers required by the compiled program;
- `operator_counts`: exact AST occurrences of constants, variables, `NOT`,
  `AND`, `OR`, `IMPLIES`, and `IFF`; and
- `shared_subexpression_savings`: `ast_node_count - dag_node_count`.

`OperatorCounts::variables` counts occurrences, not distinct names, and
`OperatorCounts::total()` equals `ast_node_count`. In the current compiler,
each DAG node corresponds to one instruction, but the API reports both metrics
instead of treating that implementation detail as a permanent identity.

### AST and DAG graph models

`AstGraph` contains `AstNode`s in deterministic left-to-right preorder. Node
ID zero is the root; each node has a `FormulaNodeKind`, presentation label, and
child IDs in operand order. Repeated occurrences remain separate nodes.

`DagGraph` contains `DagNode`s in deterministic topological instruction order.
Each node records its structural kind, label, producer-node inputs in operand
order, and result register. Repeated input IDs expose exact compiler sharing.
The graph separately identifies the root producer and final result register.

`FormulaNodeKind` preserves constants, dense variable IDs, and every primitive
operator, including `Implies` and `Iff`. Neither graph contains logic-specific
truth values or rewrites.

## Finite-algebra analysis

`BinaryOperator::ALL` analyzes `AND`, `OR`, `IMPLIES`, and `IFF`, in that
stable order. `BinaryOperator::table(logic)` selects the corresponding exact
validated runtime table; analysis never substitutes a derived connective.

Universal checks return `PropertyResult::Holds` or
`PropertyResult::Fails(witness)`. `is_holds()` and `failure()` provide simple
inspection without presentation strings.

### Laws checked for every binary operator

For each `*` in `{AND, OR, IMPLIES, IFF}` and all values `a`, `b`, and `c`,
`BinaryOperationAnalysis` checks:

```text
commutativity:  a * b = b * a
associativity:  (a * b) * c = a * (b * c)
idempotence:    a * a = a
```

It also searches every truth value as a candidate identity or absorber,
without assuming commutativity:

```text
left identity e:       e * a = a       for every a
right identity e:      a * e = a       for every a
two-sided identity e:  both equations hold

left absorber z:       z * a = z       for every a
right absorber z:      a * z = z       for every a
two-sided absorber z:  both equations hold
```

`ElementAnalysis` separates left, right, and genuinely two-sided results.
Each `ElementPropertyAnalysis` contains all qualifying `elements` and one
`ElementRejection` for every non-qualifying candidate. A rejection records the
candidate, failed side, argument, actual result, and expected result. For a
two-sided candidate, the left equation is checked before the right equation.

### Relationships between `AND` and `OR`

`DistributivityAnalysis` checks all four oriented equations independently.
The distinction matters for user-defined, noncommutative tables:

```text
AND over OR, left:
    a AND (b OR c) = (a AND b) OR (a AND c)

AND over OR, right:
    (a OR b) AND c = (a AND c) OR (b AND c)

OR over AND, left:
    a OR (b AND c) = (a OR b) AND (a OR c)

OR over AND, right:
    (a AND b) OR c = (a OR c) AND (b OR c)
```

`AbsorptionAnalysis` checks both canonical absorption laws:

```text
a AND (a OR b) = a
a OR (a AND b) = a
```

`DistributivityWitness` and `AbsorptionWitness` retain the operators, inputs,
intermediate branch results, and unequal final values needed to recompute a
failure directly from the runtime matrices.

### Negation

`NegationAnalysis` checks raw-value involution, returns every fixed point, and
checks both De Morgan equations:

```text
involution:       NOT NOT a = a
fixed point:      NOT a = a
De Morgan AND:    NOT (a AND b) = (NOT a) OR (NOT b)
De Morgan OR:     NOT (a OR b) = (NOT a) AND (NOT b)
```

Fixed points are returned in truth-value ID order. `InvolutionWitness` and
`DeMorganWitness` include every intermediate value required to verify a failed
equation.

## Designation-based semantic laws

These checks deliberately use the logic's designated-value set and are kept
separate from raw algebraic equality. Write `D(x)` for “`x` is designated” and
let `->` mean the logic's primitive `IMPLIES` table.

`SemanticLawAnalysis` uses the following exact definitions:

```text
excluded middle:
    for every a, D(a OR NOT a)

non-contradiction:
    for every a, D(NOT (a AND NOT a))

double-negation introduction:
    for every a, D(a -> NOT NOT a)

double-negation elimination:
    for every a, D(NOT NOT a -> a)

modus ponens preservation:
    for every a,b, if D(a) and D(a -> b), then D(b)

pointwise contraposition preservation:
    for every a,b, if D(a -> b), then D(NOT b -> NOT a)

explosion preservation:
    for every c,x, if D(c) and D(NOT c), then D(x)
```

Double-negation introduction and elimination consult the primitive implication
matrix and ask whether its result is designated. They are not aliases for the
raw involution equation `NOT NOT a = a`. Similarly, contraposition is the
one-way pointwise preservation condition shown above; it does not require raw
equality between the implication and its contrapositive.

Explosion is a universal conditional. It therefore holds vacuously when no
truth value `c` has both `c` and `NOT c` designated; it also holds when every
possible conclusion is designated. A failure records a designated `c`, its
designated negation, and a non-designated conclusion. This is intentional and
must not be rendered as evidence that an actual contradiction exists when the
premise set is empty.

The semantic witness types retain raw inputs and intermediate results:
`ExcludedMiddleWitness`, `NonContradictionWitness`,
`DoubleNegationWitness`, `ModusPonensWitness`, `ContrapositionWitness`, and
`ExplosionWitness`. Presentation clients can show both value names and
designation status without re-evaluating a formula.

## Determinism and certificates

All finite-algebra loops enumerate `TruthValueId(0)` upward. Multi-value tuples
use nested loops in lexicographic ID order, so a failed universal property
returns the first counterexample deterministically. Qualifying identities,
absorbers, and negation fixed points are also returned in ID order.

Identity and absorber searches are stronger than a bare “none found” result:
for each rejected candidate they retain its first deterministic failed
equation. Together, `elements` plus one rejection per remaining domain value
form a complete finite rejection certificate. Other property witnesses retain
the first failed tuple and all calculated intermediate values.

## Comparing one formula across logics

```text
compare_formula_across_logics(program, logics, policy)
    -> Result<Vec<LogicFormulaComparison>, QueryError>
```

The function preserves the caller's logic order and analyzes each logic on its
own assignment space. It **never maps or aligns truth values across domains**:
`TruthValueId(1)` in one logic has no implied relationship to ID 1 in another,
and row positions from different cardinalities are not treated as matching
valuations. Comparison is at the system level, per logic.

Each `LogicFormulaComparison` contains the logic ID/name, value count, total
assignment count, and a `LogicFormulaAnalysis`:

- `Complete(LogicFormulaStatistics)` reports designation-based validity, the
  first counterexample row and assignment when invalid, the number of
  designated-result rows, and a raw result distribution;
- `ExhaustiveBudgetExceeded` reports the required rows and the applicable
  `QueryPolicy::max_exhaustive_rows` without discarding completed results for
  smaller selected logics.

The raw distribution contains one `ValueFrequency` for every logic-local value
in truth-value ID order, including values with a zero count. Counts, validity,
and the first counterexample are computed in one deterministic streaming pass.
No complete truth table is materialized; working memory is proportional to the
formula's variables/registers and the selected logic's value count. A
zero-variable formula still has one assignment row per logic.

The table-page and display fields of `QueryPolicy` do not truncate this
analysis. Cross-logic comparison uses the exhaustive budget because its
reported statistics describe the complete assignment space or explicitly say
that the scan was omitted.

## Primary separator search

The Phase 4A separator is defined in exactly one way:

> A formula separates two selected logics when it is valid in exactly one of
> them.

`find_validity_separator` therefore compares
`validity_a.is_valid() != validity_b.is_valid()`. It does not align truth-value
domains, compare raw result IDs between logics, search for any pointwise output
difference, or treat different result distributions as a separator. Each
`SeparatorLogicStatus` retains that logic's own structured `ValidityResult`,
including its first counterexample when invalid.

### Size and deterministic enumeration

`SeparatorFound::size` is syntactic tree size:

```text
variable or constant leaf = 1
NOT child                 = 1 + size(child)
binary(left, right)       = 1 + size(left) + size(right)
```

Search proceeds by increasing exact size. Within a size, order is:

1. at size 1, variables by `SymbolId`, then `false`, then `true`;
2. `NOT` candidates before binary candidates;
3. binary operators in `AND`, `OR`, `IMPLIES`, `IFF` order;
4. increasing left-child size; and
5. existing deterministic left-operand, then right-operand order.

Ordered operands remain distinct and there is no commutative, algebraic, or
semantic quotienting. The generator produces each exact syntax tree once. The
first `Found` result is therefore minimum-size within the requested enumeration
and deterministic inside that size. `SeparatorFound` includes the neutral AST,
fully parenthesized rendering, size, and both per-logic validity statuses.

### Bounds and outcomes

`SeparatorSearchOptions` contains `variable_count`, `max_formula_size`,
`candidate_budget`, aggregate `max_semantic_rows`, and `query_policy`. Its
defaults are:

```text
variable_count   = 2
max_formula_size = 7
candidate_budget = 20,000
max_semantic_rows = 2,000,000
query_policy     = QueryPolicy::DEFAULT
```

Phase 4A also enforces hard request limits:

```text
MAX_SEPARATOR_VARIABLES    = 4
MAX_SEPARATOR_FORMULA_SIZE = 15
MAX_SEPARATOR_CANDIDATES   = 1,000,000
MAX_SEPARATOR_SEMANTIC_ROWS = 1,000,000,000
```

Before generating formulas, the search checks both logic-specific assignment
spaces against `query_policy.max_exhaustive_rows`. The candidate budget counts
formulas evaluated; each candidate is checked for validity under both logics.
It also conservatively charges both complete valuation spaces for every
candidate against the aggregate semantic-row account, even if validity finds
an early witness.
Oversized options, assignment-space failures, exhaustive-budget failures,
compilation failures, and query failures are structured
`SeparatorSearchError` variants.

`SeparatorSearchResult` has three outcomes:

- `Found` includes the separator, candidates checked, and budget;
- `NoSeparatorWithinBounds` means the requested size range was completely
  enumerated without finding a validity-status difference; and
- `CandidateBudgetExhausted` means enumeration stopped before the next
  candidate and reports the largest completely searched size; and
- `SemanticWorkBudgetExhausted` reports the aggregate work already charged,
  the next conservative candidate charge, and the configured limit.

The two negative outcomes are deliberately bounded statements. Neither proves
that no separator exists outside the searched sizes, variables, grammar order,
candidate budget, or exhaustive query policy. Even a completed
`NoSeparatorWithinBounds` result must never be presented as global
non-existence.

## Evaluation traces

`evaluator::{scalar,finite}::evaluate_with_trace` instruments the same
instruction executor used by ordinary evaluation. A trace retains the ordered
assignment, deterministic instruction steps, input register/value pairs,
output value, and final result. Boolean and finite tests assert that the trace
result equals the ordinary evaluator result.

Finite primitive steps additionally carry the exact dense table coordinate:
the NOT input row, or binary left row/right column and flat index. The desktop
adapter maps those coordinates to captured stable editor keys only for the
active custom logic; it never guesses that dense IDs are keys. This supports
the path witness → Workbench valuation → trace → exact built-in inspection or
custom editor cell.

## Structured logic diff

`logic_diff` compares metadata, labels, designation, constants, and all five
primitive tables only after establishing a meaningful value mapping. Mapping
evidence is one of shared editor identity, an explicit caller bijection, a
verified isomorphism certificate, or an explicitly defined known
correspondence. Without one, the result is `Unaligned` and raw IDs are not
silently compared.

For an aligned pair, every operator reports its exact differing-cell count and
structured cells containing both input coordinates, the first output, its
mapped expected output, and the actual second output. The K3/LP known
correspondence therefore reports the decisive designation difference without
inventing table differences.

## Exact isomorphism and synthesis

`find_isomorphism` searches every value permutation for domains of at most
five values. A valid bijection preserves designation, both constants, and
every input/output of NOT, AND, OR, IMPLIES, and IFF. Returned certificates are
independently checked by `verify_isomorphism`. Canonical fingerprints relabel
the entire semantic structure under every permutation and retain the
lexicographically least encoding; display names, source IDs, and editor keys
are excluded.

`laboratory::synthesis` completes `PartialFiniteLogic` tables under structured
unary, binary, cross-operation, designation, and formula-behavior constraints.
It performs checked estimation, direct propagation, deterministic DFS,
partial global-equation pruning, stateful stepping, resource accounting,
ordinary `FiniteLogic::try_new` validation, independent analyzer/query
certification, and isomorphism-class deduplication. Complete definitions,
equations, limits, ordering, and exact counts are in [SYNTHESIS.md](SYNTHESIS.md).

## Phase 5 boundary

This API supplies structured data to the desktop Logic Laboratory, but remains
presentation-neutral and contains no GUI or Tauri dependencies. Phase 5 adds
bounded native algebra synthesis and certified cross-domain mappings; it does
not add dynamic primitive signatures, SAT/SMT, fuzzy semantics, persistence,
or unrestricted full-signature enumeration. Ordinary evaluation, truth
tables, validity, and equivalence remain in `tinylogic::query`.
