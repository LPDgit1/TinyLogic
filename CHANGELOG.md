# Changelog

All notable project changes are recorded here. TinyLogic follows semantic
versioning once versions are released.

## [Unreleased]

### Corrected - Phase 7 release hardening (0.1.2 candidate)

- Replaced recursive window-close handling with one explicit lifecycle reducer
  and an application-level Tauri exit command. Clean close, Save, Discard,
  Cancel, repeated requests, active modal, active synthesis, and exact installed
  PID behavior now have focused regression coverage.
- Fixed the Discard/Open transaction: cancelling the picker or rejecting a
  replacement no longer clears the original workspace's dirty state. File
  operations are serialized and stale completions cannot replace newer state.
- Classified presentation-only navigation/mode/inspection changes separately
  from durable authoring changes, so browsing a clean workspace does not create
  a spurious data-loss warning.
- Added interrupted-write and failed-Save-As persistence tests, strict UTF-8
  evidence verification, generated third-party notices, and a deterministic
  portable ZIP packager with internal and external SHA-256 manifests.
- Verified upgrade from 0.1.0, uninstall, preservation of user-authored
  `.tinylogic` and `.tinylogic-logic` files, clean reinstall, and exact installed
  binary identity. The Windows artifacts remain unsigned.
- Audited all eight areas at six production viewports from 760×600 through
  1920×1080 with no document-level horizontal overflow or unnamed visible
  controls in the checked states.
- Closed the More file menu after command selection, outside click, or Escape;
  replaced the easy-to-miss dirty dot with a visible `Unsaved` badge; and
  increased label/control spacing so the focus outline does not overlap text.
- Corrected navigation from Fuzzy Lab to Truth Table: the last finite
  semantics is restored before loading rows, while invalid direct table loads
  now remain on the requested view with an explanatory message instead of
  silently redirecting to Fuzzy Lab.

### Resolved acceptance boundary

- Native Windows Save confirmation could not be automated reliably in the
  available environment, so the harness retained its honest failure record.
  Direct installed user acceptance subsequently passed Save As with
  spaces/non-ASCII, overwrite, Open/restore, and cancellation/dirty-state
  behavior. The final 0.1.2 menu boundary was retested with real picker open
  and cancellation.

### Added - Phase 6 fuzzy semantics and visualization

- Added a separate checked-`f64` evaluator over the existing semantics-neutral
  `CompiledFormula`; fuzzy degrees never use finite `TruthValueId`, invalid
  external degrees are rejected without clamping, and no automatic designation
  threshold is defined.
- Added four stable, case-sensitive families with exact primitive equations:
  `zadeh-kd` uses `1-a`, `min`, `max`, and Kleene-Dienes
  `max(1-a,b)`; `lukasiewicz-weak` uses `1-a`, lattice `min`/`max`, and
  `min(1,1-a+b)`; `lukasiewicz-strong` uses `1-a`,
  `max(0,a+b-1)`, `min(1,a+b)`, and `min(1,1-a+b)`; `godel` uses
  residual negation, `min`/`max`, and `1 if a<=b else b`. Every IFF is the
  family's own AND of both directed implications.
- Added caller-owned fuzzy register scratch, equation traces with no finite
  matrix coordinate, bounded contiguous batch evaluation, and one-/two-axis
  `FuzzySampleGrid` with 201-point and 101×101 defaults and a 201-per-axis cap.
- Added an independently implemented recursive fuzzy AST oracle plus
  deterministic compiled/oracle cross-validation, all Boolean primitive
  endpoints, full finite-L3/Łukasiewicz-weak compatibility, raw
  K3/Zadeh-Kleene-Dienes grid compatibility, invalid-input, batch, trace, and
  resource-bound coverage.
- Added Fuzzy Workbench numeric/slider assignments and equation trace, plus
  Fuzzy Lab formula/primitive exploration, multi-family comparison,
  keyboard-inspectable SVG curves and Canvas heatmaps, textual sampled extrema,
  and sampled CSV export.
- Labelled fuzzy grids, extrema, charts, reports, and exports as sampled
  numerical exploration. No finite grid is reported as proof of validity or
  equivalence over the continuous domain.

### Added - Phase 6 workspace persistence and export

- Added the intentional version-1 `.tinylogic` schema with format and app
  metadata, formulas, named assignments, durable orientation, synthesis
  authoring, at most 64 pinned candidates, fuzzy direct assignments separately
  from fixed sample assignments, exact stable-key
  Matrix Editor state, and separate active-custom and editable-draft snapshots.
- Added bounded, transactional workspace loading. Wrong format/schema,
  malformed JSON, oversized files, invalid matrix references, invalid active
  revisions, and invalid persisted authoring are rejected before the current
  session changes.
- Added safe local writes through flushed/synced temporary siblings and
  replacement recovery. New, Open, and native close now use an unsaved-work
  Save/Discard/Cancel guard.
- Added versioned `.tinylogic-logic` import/export. Import preserves reordered
  stable identities, loads an unapplied draft, and never silently replaces the
  active custom runtime logic.
- Added deterministic Markdown reports, planned and streamed bounded
  Boolean/finite truth-table CSV, and bounded fuzzy-sample CSV. Save remains a
  continuation artifact; Export remains a communication/interchange action.

### Changed - Phase 6 desktop ergonomics, help, and accessibility

- Replaced the flat tab row with responsive grouped navigation: EXPLORE
  (Workbench, Truth Table, Structure), ANALYZE (Compare, Logic Lab), BUILD
  (Matrix Editor, Synthesis), and FUZZY (Fuzzy Lab). The full formula editor is
  confined to Workbench; other areas retain a compact Formula Context strip.
- Added a persistent action-oriented header, independent workspace-unsaved and
  draft-unapplied indicators, a paste/example/Quick Start empty state, and
  readable source-marked parse errors with raw UTF-8 offsets kept in Advanced
  mode.
- Added an optional four-step Quick Start. It can be skipped before starting or
  at every step, disabled for automatic presentation, reopened from Help, and
  does not replace the current workspace.
- Added per-area contextual Help, a compact glossary, Normal/Advanced guidance,
  and one shared accessible modal layer with initial focus, Tab containment,
  Escape handling, labelled close controls, and focus restoration.
- Added global New/Open/Save/Save As, command-palette, and Help shortcuts;
  bounded Matrix Editor undo/redo with `Ctrl+Z`, `Ctrl+Y`, or
  `Ctrl+Shift+Z`; and keyboard plus textual alternatives for sampled charts.
- Added Logic Lab hold/fail summary, All/Failures/Algebra/Semantic filters, and
  failures-first exploration. Compare is divided into Across logics, Logic
  Diff, and Separator jobs.

### Changed - Phase 6 Matrix Editor and synthesis workflow

- Clarified **Apply custom logic** versus **Save workspace**. Apply changes the
  immutable runtime semantics without writing a file; Save preserves active
  and draft revisions without applying the draft.
- Added bounded 100-snapshot draft-only undo/redo across ordinary edits and
  candidate import. Snapshot restoration is transactional and cannot alter an
  already active custom revision.
- Reorganized Normal-mode synthesis into five explicit steps: target/preset,
  properties, checked search size, search, and results. Classical-like AND/OR,
  commutative, lattice-meet, and involutive-negation presets populate visible
  constraints rather than hiding semantics.
- Fixed reactive estimate fingerprinting so a preset or constraint edit
  invalidates only the old estimate; a newly returned estimate immediately
  enables the guided search and renders its checked search-size summary.
- Preserved precise complete/no-solution, budget-exhausted, cancelled, failed,
  and candidate-count wording; retained detailed counters in Advanced mode;
  and added Pin candidate alongside Add candidate to workspace.

### Changed - Phase 6 boundaries

- Kept the core dependency-free, safe, presentation-neutral, local, and free
  of telemetry/cloud services. TypeScript remains presentation state rather
  than a second logical engine.
- Kept fuzzy inference/rule bases, exact general continuous theorem proving,
  arbitrary primitive signatures, SAT/SMT, cloud synchronization, and final
  Phase 7 production hardening outside Phase 6.

### Fixed - Phase 5 preflight hardening

- Separated separator `selectionId`, runtime `logicId`, and display name so a
  custom witness cannot navigate to a same-ID built-in.
- Split immutable active-custom revisions from editable draft revisions;
  edits and synthesis imports now show unapplied changes without silently
  changing current Workbench semantics.
- Added generic resource accounts and aggregate semantic-row charging to
  separator search, with structured exhaustion distinct from non-existence.

### Added - Phase 5 formula exploration and Logic Diff

- Added Unicode logical aliases with exact UTF-8 spans, an explicit limited
  LaTeX alias set, and Rust-owned canonical interpretation preview.
- Added visible NAND, NOR, XOR, and XNOR primitive expansions without extending
  the AST/IR/runtime primitive signature.
- Added scalar/finite evaluation traces sharing the ordinary instruction
  executor, including exact finite matrix coordinates and stable-key mapping
  for active custom logic.
- Connected witnesses and truth-table rows to Workbench valuations, traces,
  exact matrix cells, and property-witness cell highlighting.
- Added structured mapped Logic Diff, exact small-domain isomorphism
  certificates, canonical semantic fingerprints, and visual differing-cell
  inspection.
- Added depth/topological AST/DAG layouts, Normal/Advanced disclosure, Ctrl+K
  command navigation, and ten bundled interactive examples.

### Added - Phase 5 finite-algebra synthesis

- Added `laboratory::synthesis` with partial definitions; unary, binary,
  cross-operation, designation, and formula constraints; checked estimates;
  direct propagation; partial pruning; deterministic resumable DFS; resource
  budgets; progress reasons; normal validation; and independent certification.
- Added default isomorphism-class deduplication while retaining separate raw,
  duplicate, and unique counters. Exact tests cover known two-valued function
  counts, unique classical AND/OR, bounded K3 reconstruction, formula behavior,
  reproducibility, resume/exhaustion, and a 10-to-7 symmetric dedup case.
- Added a separate Phase 5 benchmark harness/report for naive search,
  constrained propagation/pruning, certification, canonicalization, and
  isomorphism deduplication.
- Added one cancellable process-local desktop synthesis worker with estimate,
  start, poll, cancel, candidate inspection, stable-key candidate import,
  candidate/base diff, property profile, and known-logic isomorphism mapping.
- Added Matrix Editor operator clearing and explicit fixed/missing/synthesized
  cell presentation. Imported candidates remain unapplied until the ordinary
  Apply action succeeds.
- Fixed live command availability after asynchronous logic selection, immediate
  candidate inspection when a tiny job finishes before its first UI poll,
  candidate/trace operator focus in Matrix Editor, and synthesis-example preset
  synchronization after a prior search.

### Verified - Phase 5

- Passed root formatting, locked offline check/test, strict all-target/all-feature
  Clippy, and release-build gates with 204 tests.
- Passed desktop Rust formatting, locked check/test, and strict all-target
  Clippy with 27 tests; frontend checking reported zero errors and warnings,
  all 12 Vitest cases passed, and the production Vite build completed.
- Completed both the Tauri development launch and production NSIS build. The
  only compiler diagnostic was the expected MSVC import-library linker message.
- Passed a production-WebView end-to-end smoke covering ASCII/Unicode/LaTeX,
  derived macros, trace and counterexample navigation, Logic Diff,
  Normal/Advanced mode, Ctrl+K, examples, active/draft isolation, cancellable
  restartable synthesis, candidate diff/import, stable-key reorder, Apply, and
  ordinary algebra analysis.
- Re-ran the Phase 3 regression suite without a material evaluator/query
  regression and captured the separate Phase 5 synthesis benchmark report.

### Changed - Phase 5 boundaries

- Kept the core dependency-free, safe, presentation-neutral, and free of
  external solver/runtime services; desktop dependency versions are unchanged.
- At the Phase 5 boundary, configurable primitive operators, fuzzy semantics,
  SAT/SMT, persistence, and final GUI polish were deferred. Phase 6 subsequently
  delivered fuzzy semantics and persistence above; primitive signatures,
  SAT/SMT, and final Phase 7 hardening remain future work.

### Added - Phase 4 Logic Laboratory and Desktop GUI Prototype

- Added `tinylogic::laboratory`, a presentation-neutral API for prepared
  formula information, canonical rendering, deterministic AST/DAG graph
  models, exhaustive finite-algebra analysis with witnesses, cross-logic
  result distributions, and bounded deterministic separator search.
- Added a Tauri 2 + Svelte 5 desktop application with six tabs: Formula
  Workbench, Truth Table, Structure, Compare, Logic Lab, and Matrix Editor.
- Added a typed Tauri adapter over Query and Laboratory operations, structured
  errors, exact row indices, blocking-pool execution for compute-heavy calls,
  and bounded caller-sized range pages that allocate only returned truth-table
  rows and clamp the final page to its actual length.
- Added a stable-key `EditableLogic` model supporting creation, clone, value
  add/remove/rename/reorder, designation, constants, every primitive matrix
  cell, live validation, dense compilation, and session-local custom runtime
  activation.
- Added desktop adapter, editor, and frontend regressions, including the exact
  `[1000, 1024)` final Boolean page and a complete custom-K3 edit/compile/use
  smoke path.
- Added `LABORATORY.md`, `DESKTOP.md`, and an implementation-accurate
  `MATRIX_EDITOR.md` covering mathematical definitions, coordinate spaces,
  security, builds, dependencies, licensing, and prototype limits.

### Changed - Phase 4 Logic Laboratory and Desktop GUI Prototype

- Hardened canonical formula rendering so caller-supplied variable names must
  be unique, lexer-valid, and non-reserved before text can be emitted.
- Kept the core dependency-free and GUI-neutral; the separately locked desktop
  graph owns Tauri, Svelte, Vite, TypeScript, Serde, and packaging dependencies.
- Kept display paging distinct from universal semantics: showing 1,000 of
  1,024 rows is a page boundary; successful validity evaluates all 1,024,
  while an invalid formula stops at its first deterministic counterexample.
- Selected Tauri 2/Svelte 5 for the prototype and kept runtime operation local,
  with a restrictive CSP, no Tauri capability permissions, and no telemetry or
  network service.

### Verified - Phase 4 Logic Laboratory and Desktop GUI Prototype

- Passed the root formatting, locked offline check/test, strict Clippy, release
  build, and release benchmark gates with 181 core tests.
- Passed desktop Rust formatting, locked offline check/test, strict Clippy, and
  release build gates with 21 adapter/editor tests; frontend checking reported
  zero errors and warnings, 9 Vitest cases passed, and the production bundle
  built successfully.
- Produced and launched the Windows executable and produced an unsigned
  current-user NSIS installer containing Microsoft's offline WebView2 runtime
  installer. No installer was executed.

### Added - Phase 3 Preflight API Corrections

- Added shared-source `prepare_equivalence`, `PreparedEquivalence`, and retained
  `VariableLayout` so public equivalence cannot confuse independently compiled
  same-numbered variable slots.
- Split `QueryPolicy` into independent exhaustive, maximum table-page, and
  default display limits.
- Added regressions for independent `p`/`q` layouts and bounded/default/high-
  offset pages in assignment spaces larger than the exhaustive budget.

### Changed - Phase 3 Preflight API Corrections

- Large representable truth tables can serve bounded pages even when a complete
  validity/equivalence scan exceeds the exhaustive budget.
- The CLI no longer recommends one full render when the complete table exceeds
  the maximum single-page budget.

### Added - Phase 3 Measured Performance and Bit-Parallel Boolean Execution

- Added a dependency-free stable-Rust release benchmark harness with warm-up,
  adaptive batching, 11-sample median/minimum/maximum reporting, `black_box`,
  result checksums, and immutable BEFORE, investigation, and AFTER snapshots.
- Added a safe `u64` Boolean evaluator that executes the existing primitive IR
  over up to 64 deterministic valuation lanes with reusable variable/register
  words and correct partial-block masks.
- Added explicit `BooleanBackend::{Scalar, BitParallel, Auto}` query selection;
  direct evaluation remains scalar.
- Added deterministic scalar/bit-parallel/Auto cross-validation across variable
  counts 0, 1, 2, 3, 4, 5, 6, 7, 8, and 10, plus primitive operations, arbitrary
  masks, partial blocks, zero-variable formulas, and witnesses at rows 31/32,
  63/64, and 127/128.
- Added `BENCHMARKS.md` with local methodology, raw snapshot pointers,
  component costs, ratios, variance, and integration decisions.

### Changed - Phase 3 Measured Performance and Bit-Parallel Boolean Execution

- Boolean `valid` and `equivalent` now use the measured Auto strategy: stop on
  a scalar witness in rows 0 or 1, then process any remainder in `u64` blocks.
- Added a separate internal assignment odometer after release measurements
  showed meaningful sequential gains; random-access `fill_assignment` remains
  the direct initializer for high-offset pages.
- Truth-table cursors now decode their selected start once and increment in
  place, but remain scalar, lazy, and range-addressable.
- Kept finite evaluation scalar after measuring classical/K3 execution and the
  checked/trusted boundary; no SIMD, threading, packed IR, register reuse, or
  `unsafe` code was introduced.

### Investigated - Phase 3 Experimental and Future Work

- Measured a benchmark-only assignment odometer before promoting the small
  sequential mechanism into production query traversal.
- Documented two-/three-plane finite bit-slicing and possible arbitrary-table
  Boolean-circuit synthesis; no experimental finite backend is selected or
  included in production.

### Added - Phase 2.1 Query/API Hardening and GUI Readiness

- Added public Boolean and finite Query API entry points for validity, exact
  raw-value equivalence, default truth-table traversal, and explicit row-range
  traversal.
- Added presentation-neutral `ValidityResult`, `EquivalenceResult`, and
  borrowed `TruthTableRow` structures that retain deterministic assignments
  and raw semantic results.
- Added lazy `BooleanTruthTableCursor` and `FiniteTruthTableCursor` types with
  stable row indices, direct half-open page ranges, total/remaining row counts,
  and explicit truncation status; cursors reuse assignment and register
  buffers rather than materializing complete tables.
- Added `AssignmentSpace`, which validates compact domain cardinality, computes
  checked `k^n` once, preserves first-variable-most-significant ordering, and
  fills reusable caller-owned assignment buffers.
- Added `QueryPolicy` with independent defaults of 1,048,576 compute rows and
  1,000 display rows.
- Added fallible query-buffer reservation and structured allocation errors so
  an impossible assignment width cannot panic even when a one-valued logic has
  only one valuation row.
- Added `--limit ROWS` to `table`; truncated output now states exactly how many
  rows were shown and how to request the complete compute-approved table.
- Added structured `TruthTableOperator` and `TruthTableCellLocation` metadata
  to finite-definition errors so clients can identify an invalid matrix and
  exact unary/binary cell.
- Added library-level tests for structured queries, pagination, deterministic
  witnesses, assignment-space planning, budgets, safe/trusted finite-evaluator
  agreement, and CLI/query correspondence.

### Changed - Phase 2.1 Query/API Hardening and GUI Readiness

- Refactored `main.rs` into an argument-parsing and text-formatting adapter over
  the library Query API; validity, equivalence, enumeration, witness selection,
  and truth-table evaluation no longer have independent CLI implementations.
- Kept public finite evaluation fully checked while allowing the crate-internal
  query path to consume assignments guaranteed by `AssignmentSpace`, without
  `unsafe`.
- Documented `FiniteLogic` metadata and dense-table accessors as the structured
  inspection boundary later consumed by the Phase 4 desktop GUI.
- Clarified that the LP built-in uses `A -> B = !A OR B` and therefore does not
  validate unrestricted modus ponens; no semantic table changed.
- Documented the exact L3 operations, required local desktop/matrix-editor
  milestones, stable editor-side identities, immutable runtime compilation
  pipeline, and Phase 3 benchmark targets.

### Added - Phase 2 generic finite semantics

- Added compact `TruthValueId(u8)` values and validated `FiniteLogicDefinition`
  construction for domains of up to 256 values.
- Added separate designated-value metadata, logic-specific mappings for the
  syntax constants, exact case-sensitive value-name lookup, and dense tables
  for all five connectives.
- Added a compiled finite evaluator that reuses the existing neutral
  `CompiledFormula`, validates assignments before execution, and supports
  caller-owned allocation-free scratch during repeated evaluation.
- Added an independent recursive finite AST oracle for correctness testing.
- Added checked deterministic base-k enumeration with the first variable as
  the most significant digit and a 1,048,576-row exhaustive CLI budget.
- Added fully specified built-ins for classical logic, strong Kleene K3,
  Priest LP with material implication, and Łukasiewicz L3 with weak min/max
  conjunction/disjunction.
- Extended `eval`, `table`, `valid`, and `equivalent` with the optional
  `--logic classical|k3|lp|l3` selector and exact case-sensitive named values.
- Added `inspect-logic` to render a built-in's values, designation, constant
  mappings, and exact runtime truth tables.
- Defined finite validity by designated results and finite equivalence by exact
  raw-value equality, with deterministic named witnesses.
- Added exhaustive built-in-table checks, malformed-definition tests,
  finite-compiled-versus-AST cross-validation, classical finite-versus-Boolean
  compatibility checks, and finite CLI regressions.

### Deferred at the Phase 2.1 milestone

- Custom logic file loading was deferred at this milestone; the core remained
  dependency free and accepted validated in-memory definitions. Phase 6 later
  added the robust versioned local workspace and portable-logic formats
  recorded above rather than an ad-hoc TOML parser.
- FOUR is deferred because its standard core does not determine one unique
  implication or biconditional. A later built-in must name and document the
  exact implicative expansion it implements.
- At that milestone, Phase 4 and later analysis, synthesis, fuzzy, and
  desktop-interface work had not started; the implemented work through Phase 6
  is recorded above.

### Changed - Phase 1.5 architectural hardening

- Replaced Boolean-valued AST and IR constants with backend-neutral
  `TruthConstant::{False, True}`; Boolean evaluators now own the mapping to
  Rust `bool`.
- Clarified and regression-protected the structural IR boundary: `Implies` and
  `Iff` remain primitive connectives whose classical meanings live in Boolean
  evaluators.
- Defined compilation as structural hash-consing rather than semantic
  canonicalization, preserving operand order while sharing literally repeated
  subexpressions.
- Documented the current one-fresh-register-per-instruction invariant and
  allocation-free repeated evaluation with caller-owned scratch storage.
- Confirmed the then-current 20-variable guard as an exhaustive-query policy
  only; parsing, compilation, and direct evaluation with explicit assignments
  remain outside that threshold.
- Added a design-only Phase 2 boundary for compact finite-value IDs, separate
  designated values, and dense unary/binary truth tables.

### Added

- Initial Phase 1 classical propositional-logic kernel.
- Lexer and parser for variables, logical constants, parentheses, and `!`, `&`,
  `|`, `->`, and `<->`.
- Deterministic variable interning, AST, structurally hash-consed DAG, compact
  IR, and scalar Boolean evaluation.
- CLI commands for direct evaluation, truth tables, validity, and semantic
  equivalence.
- Deterministic counterexamples for invalid and non-equivalent formulas.
- Exhaustive-command guard at 20 variables.
- Transactional parsing and explicit expression/grouping depth safeguards.
- Recursive AST oracle cross-validated against compiled scalar execution.
- Initial test suite and project documentation.
