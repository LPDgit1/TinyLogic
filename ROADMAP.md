# TinyLogic roadmap

The roadmap separates shipped behavior from planned work. A checked item
denotes behavior shipped through Phase 6; unchecked items are not current
features. TinyLogic remains local-first: none of these milestones may require
a cloud service or network dependency in the core engine or desktop product.

## Phase 1 - classical kernel

- [x] Stable-Rust Cargo package with no external dependencies
- [x] Lexer and precedence-aware parser for classical propositional formulas
- [x] Deterministic symbol interning and compact variable IDs
- [x] AST, structurally hash-consed DAG, and compact instruction program
- [x] Readable scalar Boolean reference evaluator
- [x] `eval`, `table`, `valid`, and `equivalent` CLI commands
- [x] Deterministic counterexamples for failed validity and equivalence
- [x] Exhaustive small-domain tests and malformed-input coverage
- [x] Seeded scalar/reference cross-validation and formula-depth safeguards
- [x] User and architecture documentation

## Phase 1.5 - architectural hardening

- [x] Replace Boolean-valued syntax/IR constants with backend-neutral
  `TruthConstant` variants
- [x] Keep all five connectives structural, including primitive `Implies` and
  `Iff` instructions with Boolean meanings confined to Boolean evaluators
- [x] Specify structural hash-consing without semantic or commutative
  canonicalization
- [x] Protect direct evaluation above exhaustive-query limits
- [x] Document reusable allocation-free scratch evaluation and the current
  one-fresh-register-per-instruction invariant
- [x] Define the finite-semantics extension boundary subsequently implemented
  by Phase 2

## Phase 2 - generic finite semantics

- [x] Represent finite truth values with compact `u8` IDs and keep designated
  values as a separate set
- [x] Validate in-memory dense unary and binary truth tables; use direct unary
  indexing and `left * n + right` binary indexing
- [x] Add a compiled finite evaluator with reusable scratch while preserving
  the same structural parser and `CompiledFormula`
- [x] Add an independent recursive finite AST oracle and exhaustive
  cross-validation
- [x] Add deterministic checked base-k enumeration and a 1,048,576-row query
  budget
- [x] Add precisely documented classical, K3, LP, and L3 built-ins
- [x] Evaluate, tabulate, and check validity under a selected finite logic
- [x] Check finite equivalence by exact raw-value equality rather than equal
  designation
- [x] Return named finite witnesses and expose exact runtime tables through
  `inspect-logic`

## Phase 2.1 - Query/API Hardening and GUI Readiness

- [x] Move validity, raw-value equivalence, truth-table evaluation, planning,
  and deterministic witness selection into the public library Query API
- [x] Return structured validity/equivalence outcomes and structured table rows
  without presentation strings
- [x] Provide lazy, range-addressable truth-table cursors suitable for bounded
  collection, pagination, and future virtualized views
- [x] Add `AssignmentSpace`, which validates a base once, computes checked
  `k^n` once, preserves first-variable-most-significant ordering, and fills
  reusable assignment buffers
- [x] Keep checked public finite evaluation while bounding an internal trusted
  assignment path to the query engine
- [x] Separate the 1,048,576-row computation policy from the 1,000-row default
  display policy, with explicit CLI truncation and `--limit`
- [x] Make the CLI a formatting/argument adapter over the Query API
- [x] Expose logic metadata, IDs, designation, constants, and exact operator
  tables through structured inspection accessors
- [x] Add operator and cell coordinates to finite-table validation errors for
  future direct visual feedback
- [x] Preserve all Phase 1/1.5/2 semantics, deterministic witnesses, and
  direct-evaluation behavior

## Finite-logic persistence and named variants

- [x] Define versioned local `.tinylogic` workspace and `.tinylogic-logic`
  formats that preserve stable keys, validate transactionally, and keep active
  custom semantics separate from a newer unapplied draft
- [ ] Add a FOUR-family built-in only after selecting, naming, and documenting
  a complete implication and biconditional convention; a bare `four` ID would
  hide a semantic choice
- [x] Compile editable definitions through
  `FiniteLogicDefinition -> FiniteLogic` so every client uses the same
  validation and runtime tables

## Phase 3 - measured execution performance

- [x] Make public equivalence variable-identity-safe through shared preparation
  and a retained `VariableLayout`
- [x] Separate exhaustive, bounded table-page, and presentation display budgets
- [x] Establish reproducible immutable BEFORE measurements before adding the
  optimized backend
- [x] Benchmark Boolean scalar direct evaluation
- [x] Benchmark classical finite scalar and K3 finite scalar evaluation
- [x] Benchmark truth-table enumeration, full validity/equivalence, and early
  witness behavior
- [x] Benchmark assignment generation and assignment-validation overhead
- [x] Benchmark repeated evaluator execution with assignment/register scratch
  reuse
- [x] Implement and exhaustively cross-validate a safe `u64` bit-parallel classical
  backend
- [x] Add a measured Auto strategy with a two-row scalar prefix and
  bit-parallel remainder for Boolean validity/equivalence
- [x] Add a measured sequential odometer while preserving direct random-access
  page initialization
- [x] Retain scalar direct evaluation and scalar range-addressable truth-table
  cursors where block integration was not justified end to end
- [x] Record immutable AFTER results, component costs, variance, and limitations
- [x] Investigate correct bit-sliced evaluation for small finite logics without
  adding a premature production circuit synthesizer

## Phase 4 - Logic Laboratory and GUI prototype

- [x] Build the first local GUI as a sibling Query API client alongside the CLI
- [x] Add a formula editor and logic selector
- [x] Add interactive assignment controls and an incremental, range-paged
  truth-table explorer that does not materialize the complete table
- [x] Visualize validity witnesses and equivalence-separating valuations
- [x] Compare formulas and finite semantic systems visually
- [x] Visualize ASTs and structurally shared expression DAGs
- [x] Expose structured formula information such as variable count, AST/DAG
  size, instruction count, depth, and operator frequencies
- [x] Analyze finite-algebra properties and display concrete failing tuples
- [x] Search deterministically for small separating formulas
- [x] Prototype the first visual finite-logic matrix editor

## Phase 5 - finite-algebra synthesis and visual search

- [x] Harden separator client identity, active-vs-draft revisions, and aggregate
  combinatorial work accounting
- [x] Add Unicode/limited-LaTeX aliases, visible derived macros, evaluation
  traces, unified witness/table/trace/matrix navigation, Logic Diff,
  Normal/Advanced modes, Ctrl+K commands, and local examples
- [x] Enumerate very small partial truth-function spaces with explicit unary,
  binary, cross-operation, designation, and formula constraints
- [x] Add direct propagation, partial pruning, deterministic stateful stepping,
  checked estimates, hard budgets, and structured exhaustion
- [x] Add exact small-domain isomorphism certificates, canonical fingerprints,
  and default candidate-class deduplication
- [x] Benchmark native search before considering optional SAT/SMT adapters
- [x] Add a cancellable visual search/results explorer for candidates, constraints,
  equivalence classes, and counterexamples
- [x] Import candidates through stable Matrix Editor identities and require the
  ordinary explicit validation/activation path

## Phase 6 - UX, persistence, export, guided help, and fuzzy semantics

- [x] Replace the flat tab row with responsive grouped navigation: EXPLORE,
  ANALYZE, BUILD, and FUZZY
- [x] Keep the full editor in Workbench and retain formula/semantics context in
  other areas; add friendly marked parse errors and a useful empty state
- [x] Make Normal mode the default, add Logic Lab summary/filter/failures-first
  controls, and preserve Advanced research diagnostics
- [x] Add shared focus-managed dialogs, practical keyboard shortcuts, and
  keyboard/text alternatives for matrix and fuzzy-chart interactions
- [x] Add a four-step optional Quick Start that can be skipped before or during
  any step, disabled for automatic presentation, and reopened from Help
- [x] Add contextual per-area Help, a compact glossary, and explicit
  Normal/Advanced explanations
- [x] Add 100-step Matrix Editor undo/redo and independent indicators for
  unapplied draft changes and unsaved workspace changes
- [x] Add guarded New/Open/close actions and make Apply custom logic distinct
  from saving the workspace
- [x] Add versioned `.tinylogic` workspaces with transactional bounded load,
  safe replacement writes, stable-key round trips, separate active/draft
  semantics, synthesis authoring, pinned candidates, and fuzzy authoring state
- [x] Add versioned `.tinylogic-logic` interchange plus deterministic Markdown,
  streamed bounded truth-table CSV, and explicitly sampled fuzzy CSV export
- [x] Present synthesis as target/preset, explicit properties, checked size,
  search, and results; retain cancellation and Advanced counters; allow a
  complete candidate to be pinned or imported as an unapplied draft
- [x] Add a separate checked-`f64` backend for `zadeh-kd`,
  `lukasiewicz-weak`, `lukasiewicz-strong`, and `godel`, without changing
  finite `TruthValueId` or making `CompiledFormula` generic
- [x] Add compiled fuzzy evaluation, an independently implemented recursive
  AST oracle, Boolean-endpoint/L3/K3-grid cross-checks, equation traces,
  caller scratch, bounded contiguous batches, and bounded `FuzzySampleGrid`
- [x] Add direct fuzzy Workbench evaluation and a Fuzzy Lab with family
  comparison, 1D curves, 2D heatmaps, textual sampled extrema, keyboard point
  inspection, and sampled CSV export
- [x] Label every finite fuzzy grid as sampled exploration rather than proof of
  continuous validity or equivalence; define no automatic designation threshold

Phase 6 deliberately stops at propositional fuzzy equations and numerical
sampling. It does not add fuzzy rule bases/inference, arbitrary primitive
signatures, SAT/SMT, cloud synchronization, or exact general theorem proving
over continuous domains.

## Phase 7 - corrective release hardening (implemented and accepted)

- [x] Add explicit close/dirty/file-operation lifecycle handling and exact-PID
  installed regression evidence
- [x] Verify upgrade, uninstall, preservation of user files, clean reinstall,
  generated third-party notices, strict evidence encoding, and repeatable
  portable packaging
- [x] Complete a bounded production viewport/accessibility audit over all eight
  areas at 760×600 through 1920×1080
- [x] Complete the native Windows Save/Open picker success path through direct
  installed manual acceptance, with final-candidate open/cancel regression
- [ ] Add authentic Windows code signing when a legitimate certificate is
  available
- [ ] Define safe schema migrations and recovery/backup policy before changing
  the version-1 workspace or portable-logic formats
- [ ] Evaluate autosave/recovery and multi-document workflows without weakening
  explicit Save, active/draft isolation, or local-only operation
- [ ] Improve large interactive table/matrix/graph rendering where measurement
  justifies virtualization or layout work
- [ ] Consolidate final diagnostics, support information, and release smoke
  automation without moving semantics into the frontend
- [ ] Consider Python/Jupyter and WebAssembly clients only after the public API
  and persistence formats stabilize

The corrective implementation and documented acceptance are complete. Phase 8
has not started.

## Future milestone - Extensible Logical Signatures / Primitive Custom Operators

- [ ] Define operator name, symbol, arity, precedence, associativity, and an
  independently editable finite truth table
- [ ] Coordinate lexer/parser, AST, DAG, IR, logic signatures, evaluator
  dispatch, Matrix Editor, Laboratory, synthesis, and persistence
- [ ] Keep NAND/NOR/XOR/XNOR derived macros distinct from genuinely primitive
  custom operators

The shipped editor keeps stable value/cell identities through reorder,
undo/redo, portable export, and workspace save/load. Compilation alone
resolves those identities into dense positional `TruthValueId(u8)` values for
the immutable runtime. The Tauri 2/Svelte 5 client remains a thin local client
of the Rust semantic engine; Phase 7 polish must preserve that boundary.
