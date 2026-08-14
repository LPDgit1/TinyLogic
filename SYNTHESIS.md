# TinyLogic finite-algebra synthesis

Phase 5 adds a presentation-neutral, dependency-free synthesis engine in
`tinylogic::laboratory::synthesis`. It completes bounded partial definitions;
it is not a second evaluator and it never weakens `FiniteLogic` into a partial
runtime object.

```text
PartialFiniteLogic + SynthesisConstraints
    -> checked estimate and direct propagation
    -> deterministic stateful depth-first search
    -> ordinary FiniteLogic::try_new validation
    -> independent Laboratory and Query certification
    -> canonical isomorphism-class representatives
```

The module has no Tauri, Serde, frontend, network, SAT/SMT, or formatting
dependency.

## Partial definitions and operator modes

`PartialFiniteLogic` fixes the logic ID/name, ordered value labels,
designation set, `false` and `true` mappings, and holds all five primitive
tables. Every table entry is either `PartialCell::Fixed(value)` or
`PartialCell::Unknown`. `Unknown` is a synthesis state, never a truth value.
The value count, designation, and constants are not enumerated in Phase 5.

For each primitive operation, `operator_mode` reports:

- `Fixed` when every cell is fixed;
- `PartiallySpecified` when fixed and unknown cells coexist; or
- `Synthesized` when every cell is unknown.

The desktop's primary workflow clears cells in one selected editor matrix.
Every other primitive table must remain complete. Stable editor keys are
converted to dense values only for the core search and mapped back through the
captured editor template when a candidate is opened.

## Constraints

Unary constraints are involution, required and forbidden fixed points, and
specific input/output cells. Binary constraints are commutativity,
associativity, idempotence, independently specified left/right identity,
independently specified left/right absorber, and specific cells. Two-sided
identity/absorber are convenience assignments to both sides.

Cross-operation constraints reuse the exact Phase 4 equations:

- both orientations of AND distributing over OR;
- both orientations of OR distributing over AND;
- both absorption laws;
- De Morgan for AND and for OR.

Designation constraints reuse the Phase 4 quantified definitions of excluded
middle, non-contradiction, modus ponens, pointwise contraposition, and
explosion. Formula constraints can require a compiled formula to be valid or
invalid, or a safely shared-layout `PreparedEquivalence` pair to be raw-value
equivalent or different. Formula checks call the ordinary finite Query API.

The desktop panel exposes the selected operator's algebraic constraints,
two-sided identity/absorber, unary fixed-point controls, cross-operation and
designation constraints, plus bounded resource controls. Formula-behavior and
one-sided identity/absorber constraints are public core capabilities but are
not separate Phase 5 GUI controls.

## Checked estimate and refusal

For a domain of size `n` and `m` unknown cells, the naive leaf count is
checked `n^m`. Direct propagation runs before the effective estimate. The
estimate reports total unknown cells, cells immediately fixed, independent
branch variables, naive possibilities, post-propagation possibilities, and
the configured node budget. A commutative symmetric cell pair is one branch
variable.

The request is rejected structurally when it exceeds any Phase 5 hard limit:

| Resource | Hard maximum |
| --- | ---: |
| Truth values | 5 |
| Unknown cells across all tables | 20 |
| Partial search nodes | 1,000,000 |
| Stored candidates | 128 |
| Formula semantic rows | 10,000,000 |
| Effective possibilities safety limit | 100,000,000 |

Defaults are smaller: 100,000 nodes, 64 stored candidates, 2,000,000 semantic
rows, and 10,000,000 effective possibilities. Checked-arithmetic overflow and
`SearchSpaceTooLarge` are returned before search. These are safety limits, not
claims about mathematical infeasibility.

## Propagation, branching, and pruning

Before branching, the engine applies these direct equations and rejects
conflicts:

1. specific unary and binary cells;
2. required unary fixed points;
3. idempotence `op(a,a)=a`;
4. left and right identity equations;
5. left and right absorber equations;
6. fixed commutative counterparts.

For a required commutative operation, one variable owns both `(a,b)` and
`(b,a)`, so the search never branches independently on the symmetric cell.
Variables are ordered by primitive operator and flat dense cell order; outputs
are tried from value 0 upward. The explicit DFS stack makes traversal and
candidate order reproducible.

After each assignment, a branch is pruned as soon as all cells needed by a
failed instance are known. Implemented partial checks are:

- unary involution and forbidden fixed points;
- binary associativity;
- both distributivity orientations;
- both absorption laws;
- both De Morgan laws;
- excluded middle, non-contradiction, modus ponens, contraposition, and
  explosion under the fixed designation set.

Direct constraints and cheap algebraic checks precede completed semantic
formula queries. `prune_count_by_constraint` records the reason. Formula
queries are charged conservatively against a separate semantic-row account.

## Stateful execution and budgets

`SynthesisSession::new(problem)` prepares the root and estimate.
`session.step(work_budget)` performs a deterministic amount of additional
work and returns the status, complete counters, newly discovered candidate
indices, and optional structured exhaustion. The status is `Running`,
`Complete`, or `WorkBudgetExhausted`.

Progress includes partial nodes visited, current depth, completed candidates,
pruned nodes, raw solutions, isomorphic duplicates, unique classes, semantic
rows, and per-constraint prune counts. There is no fabricated percentage.
Re-entering `step` resumes the same stack. Crossing a configured global
resource boundary returns `WorkBudgetExhausted`; it never becomes “no
solution.”

The desktop owns one process-local worker job. `synthesis_start`,
`synthesis_poll`, `synthesis_cancel`, and `synthesis_candidate` do not hold the
desktop session mutex while searching. Cancellation is an atomic cooperative
request checked between bounded steps. Dropping/cancelling a job does not
alter the active custom logic.

## Candidate validation and certification

Every complete table is converted to `FiniteLogicDefinition` and passed to
`FiniteLogic::try_new`. The engine then independently re-runs the ordinary
Phase 4 analyzer for requested unary, binary, cross-operation, and designation
properties. Specific cells are read back from the validated tables. Formula
constraints use ordinary finite validity/equivalence queries. Search pruning
is therefore not its own correctness oracle.

The exact tests recover these known two-valued counts:

| Space | Raw solutions |
| --- | ---: |
| Unary functions | 4 |
| Binary functions | 16 |
| Commutative binary functions | 8 |
| Idempotent binary functions | 4 |
| Commutative and idempotent | 2 |

Classical AND and OR are each reconstructed uniquely under commutativity,
associativity, idempotence, their ordinary identity, and absorber. A bounded
K3 AND workload fixes all nine cells by those direct constraints and recovers
the built-in table. Step/resume, exact node exhaustion, reproducibility,
formula constraints, and isomorphic deduplication also have regressions.

## Isomorphism and canonical representation

Two complete finite logics are isomorphic exactly when a bijection preserves
designation, `false`, `true`, NOT, AND, OR, IMPLIES, and IFF. IDs and display
names do not participate. `find_isomorphism(a,b)` enumerates exact
permutations for domains of at most five values and returns an explicit
mapping. `verify_isomorphism` independently checks its bijection and every
cell.

For canonicalization, each allowed value permutation relabels designation,
constants, all inputs, and all outputs. The lexicographically least semantic
encoding is the `CanonicalLogicFingerprint`. Candidate storage retains one
representative per fingerprint by default while keeping `raw_solutions`,
`isomorphic_duplicates`, and `unique_classes` separate. A four-valued test
with two symmetric values yields 10 raw involutive negations, 7 unique
classes, and 3 collapsed duplicates.

## Desktop candidate workflow

The Matrix Editor distinguishes fixed, missing, and imported synthesized
cells. The Synthesis tab shows the checked estimate, exact progress counters,
structured budget/cancellation status, bounded candidate list, selected
operator matrix, verified known-logic isomorphism mapping, certified property
profile, and structured diff against the captured base logic.

Opening a candidate projects dense results back onto the captured stable editor
keys, creates a new unapplied draft revision, and leaves the active immutable
custom logic unchanged. Applying it calls the ordinary Matrix Editor
validation/activation path; there is no synthesis-only runtime.

## Reproducibility and limitations

For the same problem, budgets, and compiler build, traversal, first result,
counters, fingerprints, and stored-candidate order are deterministic. Timings
are not deterministic and are machine-local.

Phase 5 is deliberately practical only for small, constrained spaces. It does
not enumerate unknown metadata, unrestricted full 3-valued signatures,
arbitrary primitive operators, fuzzy operations, or external SAT/SMT models.
It has no project persistence. A future configurable-signature phase must
coordinate lexer/parser, AST, DAG, IR, runtime signature, evaluator dispatch,
editor, Laboratory, synthesis, and persistence; NAND/NOR/XOR/XNOR remain
visible derived formulas, not independently editable primitive matrices.
