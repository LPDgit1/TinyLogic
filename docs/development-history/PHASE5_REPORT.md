# TinyLogic Phase 5 final report

Date: 2026-08-08 (Europe/Rome)

## Outcome

Phase 5 is complete and ready for review. TinyLogic now connects formula input,
counterexamples, deterministic traces, matrix cells, logic comparison, visual
editing, and bounded finite-algebra synthesis while preserving the existing
semantic kernel. No fuzzy backend, SAT/SMT adapter, configurable primitive
signature, or project persistence was added.

## Baseline

The pre-change Phase 4 snapshot passed its recorded gates with 181 core tests,
21 desktop Rust tests, 9 frontend tests, zero Svelte errors/warnings, a release
core build, and a production Tauri/NSIS build. Its Phase 3 performance snapshot
is retained in `BENCHMARKS.md` and the immutable files under
`benchmarks/results/`.

The core remained dependency-free and safe Rust. The fixed primitive signature,
independent Boolean/finite evaluators, AST reference oracles, Query API,
deterministic assignment order, and `BooleanBackend::Auto` were retained.

## Phase 4 corrections

- Separator results now carry distinct `selection_id`, `logic_id`, and
  `logic_name`. A custom witness navigates back to the custom client selection,
  not a built-in that happens to share a runtime ID.
- The Matrix Editor now separates an editable draft revision from the last
  explicitly applied immutable custom revision. Editing or importing marks the
  draft as unapplied without changing active Workbench semantics.
- Generic work accounts cover candidates, semantic valuation rows, partial
  nodes, and complete candidates. Separator search charges total semantic work
  across candidates and reports structured exhaustion rather than impossibility.

## Formula workspace and operator palette

Parsing remains paste-first and Rust-owned. ASCII, Unicode aliases, and the
documented limited LaTeX control words normalize to one deterministic ASCII
canonical source. Unicode diagnostics retain exact UTF-8 byte spans.

The derived palette inserts primitive formulas only:

```text
NAND(a,b) = !(a & b)
NOR(a,b)  = !(a | b)
XOR(a,b)  = !(a <-> b)
XNOR(a,b) = a <-> b
```

The expansion is shown in the UI. These are not new AST, IR, instruction, or
finite-matrix operators.

## Evaluation trace and semantic navigation

Boolean and finite traces expand the same instruction-semantics macro used by
ordinary compiled execution. A trace records the assignment, ordered
instruction steps, registers, input/output raw values, and finite matrix
coordinates. Cross-validation proves the final trace value equals ordinary
evaluation.

The live path is:

```text
witness or truth-table row
  -> Workbench assignment and result
  -> deterministic Evaluation Trace
  -> exact built-in inspection or stable-key custom Matrix Editor cell
```

Validity/equivalence witnesses preload and highlight the containing table row.
Truth-table rows can be loaded with a trace. Property failures expose the small
set of table applications in their witness and highlight those cells.

## Logic Diff and isomorphism

`LogicDiff` is a Rust Laboratory result, not a frontend array comparison. It
compares metadata, mapped truth values, designation, constants, and all five
primitive tables only when alignment comes from a known correspondence, shared
editor identity, explicit bijection, or certified isomorphism. Otherwise it
returns an explicitly unaligned result.

Two finite logics are isomorphic exactly when a bijection preserves the
designation set, false/true constants, NOT, AND, OR, IMPLIES, and IFF. IDs and
display names do not participate. A certificate is the explicit value mapping,
independently checked for bijectivity and every table cell.

Canonicalization relabels the complete semantic structure under every allowed
small-domain permutation and selects the lexicographically least encoding.
Candidates share an equivalence class exactly when their canonical fingerprints
match. Raw solutions, isomorphic duplicates, and unique classes remain separate
counters.

## UX integration

- Seven top-level areas: Workbench, Truth Table, Compare, Structure, Logic Lab,
  Matrix Editor, and Synthesis.
- Normal mode hides implementation IDs; Advanced mode exposes diagnostics,
  stable keys, graph/register details, fingerprints, and detailed search data.
- Ctrl+K provides searchable keyboard navigation over the same actions used by
  buttons and tabs. Availability updates with live parse/logic/editor state.
- Ten bundled examples populate real Workbench, Compare, Matrix Editor, or
  Synthesis state; no remote content is loaded.
- AST uses syntax depth and the DAG uses topological/depth layers without
  changing semantic graph structure.

## Synthesis model

`laboratory::synthesis` accepts a `PartialFiniteLogic` whose cells are fixed or
unknown. Unknown is a search state, never a truth value. Metadata, designation,
constants, and non-target operator tables remain fixed in the Phase 5 desktop
workflow.

Supported constraints include:

- unary involution, required/forbidden fixed points, and specific cells;
- binary commutativity, associativity, idempotence, one/two-sided identity and
  absorber, and specific cells;
- both distributivity orientations, both absorption laws, and both De Morgan
  laws;
- excluded middle, non-contradiction, modus ponens, contraposition, and
  explosion under designation;
- core-level valid/invalid formula and raw equivalence/difference predicates.

The estimate uses checked arithmetic and reports original unknown cells,
immediately fixed cells, independent branch variables, naive possibilities,
post-propagation possibilities, and node budget. Search is deterministic DFS:
operators and dense cells are ordered, commutative pairs share one variable,
and outputs are tried from value 0 upward.

## Propagation and pruning

Direct propagation applies, in order:

1. specific unary/binary cells;
2. required unary fixed points;
3. idempotence equations;
4. left/right identity equations;
5. left/right absorber equations;
6. fixed commutative counterparts and symmetric variable grouping.

Partial branches are rejected as soon as enough cells expose a failure of:

- involution or a forbidden NOT fixed point;
- associativity;
- either distributivity orientation;
- either absorption law;
- either De Morgan law;
- excluded middle, non-contradiction, modus ponens, contraposition, or
  explosion.

Every complete survivor is built through `FiniteLogic::try_new`, then the
ordinary Laboratory analyzer and finite Query API independently certify the
requested constraints. Pruning is not its own correctness oracle.

## Search execution, budgets, and cancellation

`SynthesisSession::step` resumes an explicit stack and returns status, new
candidate indices, exact counters, and structured exhaustion. Progress covers
nodes, current depth, prunes with reasons, complete candidates, raw solutions,
duplicates, unique classes, and semantic rows. There is no synthetic progress
percentage.

The desktop runs one process-local native worker. Start, poll, cancel, inspect,
and import commands do not retain the desktop-session mutex while searching.
Cancellation is cooperative and atomic between bounded steps. The production
GUI smoke observed a running five-valued job, cancelled it, restarted it, and
left the restarted job terminal before continuing.

Hard Phase 5 maxima are 5 values, 20 unknown cells, 1,000,000 partial nodes,
128 stored candidates, 10,000,000 semantic rows, and 100,000,000 effective
possibilities. Defaults are lower. Exhaustion never means no mathematical
solution.

## Exact correctness results

Tests recover these exact two-valued spaces:

| Space | Solutions |
| --- | ---: |
| Unary functions | 4 |
| Binary functions | 16 |
| Commutative binary functions | 8 |
| Idempotent binary functions | 4 |
| Commutative and idempotent binary functions | 2 |

Classical AND and OR are each reconstructed uniquely from commutativity,
associativity, idempotence, ordinary identity, and ordinary absorber. A bounded
K3 AND problem propagates all nine cells and recovers the built-in. A
four-valued involution problem produces 10 raw solutions and 7 unique classes.
Repeated runs, step/resume, exact exhaustion boundaries, and fingerprints are
deterministic.

## Desktop synthesis integration

The Matrix Editor can clear one operator, visibly distinguishes missing and
synthesized cells, and preserves stable identities across candidate import and
value reorder. The Synthesis tab exposes all GUI-supported constraints, checked
estimate, work limits, exact progress, cancellation, bounded candidate list,
known-logic isomorphism mapping, property profile, and structured base diff.

Opening a candidate creates an unapplied draft and focuses its synthesized
operator. Apply uses the ordinary Matrix Editor validation/activation path;
there is no synthesis-specific evaluator or runtime.

## Benchmarks

The final local Phase 5 synthesis medians were:

| Workload | Median | Naive nodes | Visited | Pruned | Reduction | Raw | Unique |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Naive 2-valued binary | 71.0 µs | 31 | 31 | 0 | 0.00% | 16 | 16 |
| Commutative + idempotent | 10.8 µs | 31 | 3 | 0 | 90.32% | 2 | 2 |
| Associative partial pruning | 42.4 µs | 31 | 21 | 6 | 32.26% | 8 | 8 |
| Classical AND propagation/certification | 5.8 µs | 31 | 1 | 0 | 96.77% | 1 | 1 |
| Fixed candidate certification | 5.7 µs | 1 | 1 | 0 | 0.00% | 1 | 1 |
| 4-valued involution/dedup | 126.7 µs | 341 | 39 | 78 | 88.56% | 10 | 7 |

K3 canonicalization alone measured 1.3 µs. These are local medians, not
machine-independent claims. Full raw output and methodology are in
`PHASE5_BENCHMARKS.md` and `benchmarks/results/phase5-synthesis-2026-08-08.txt`.

The final Phase 3 repeat retained or improved the principal direct/query
medians: finite classical/K3 direct evaluation was 43/43 ns; 10-variable Auto
validity/equivalence were 4,113/4,588 ns; 20-variable scalar/block validity was
123,375,600/4,872,925 ns. K3 table traversal was 16,089 ns (about 5.6% above
the older snapshot) while K3 validity was faster at 16,807 ns. No material
evaluator/query regression remains; see `BENCHMARKS.md`.

## Dependencies and licensing

Phase 5 adds no dependency. The core remains dependency-free. Desktop direct
and locked transitive versions are unchanged; the existing Tauri/Svelte/Vite
license obligations therefore remain unchanged and are enumerated in
`DESKTOP.md`. The repository continues to carry MIT and Apache-2.0 project
license files.

## Final verification

- Core: formatting passed; locked offline check passed; 204 tests passed;
  strict all-target/all-feature Clippy passed; release build passed.
- Desktop Rust: formatting and locked check passed; 27 tests passed; strict
  all-target Clippy passed.
- Frontend: `svelte-check` reported 0 errors and 0 warnings; 12 Vitest tests
  passed; production Vite build passed.
- Tauri development: loopback Vite became ready and the debug executable
  launched; the temporary processes were then terminated.
- Tauri production: release executable and current-user NSIS installer built.
  The only diagnostic was the expected MSVC import-library linker message.
- Production GUI: the automated WebView smoke passed all checkpoints, including
  Unicode/LaTeX, trace, witnesses, Logic Diff, modes, Ctrl+K, examples,
  draft/active isolation, cancel/restart, candidate import/reorder/Apply, and
  ordinary algebra analysis. Evidence is in `work/phase5-gui-smoke.json` and
  `work/tinylogic-phase5-smoke.png`.

Final native artifacts:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `tinylogic-desktop.exe` | 9,670,144 | `4404BA15A039FEA9ACFAE1A105AE25DC4321FD27DCB398B5495596E9E7A9D045` |
| `TinyLogic Laboratory_0.1.0_x64-setup.exe` | 214,638,117 | `90D38793A9DBC1C6E2804E71C3765159F7754E9FD9017FDA22AE0A0E264ED0B9` |

The installer was built but not executed. It is unsigned and includes the
configured Microsoft offline WebView2 installer.

## Known limitations and next boundary

Search remains exponential and intentionally small-domain. The desktop fills
one selected primitive operator at a time; metadata, designation, constants,
and the fixed five-operator signature are not enumerated. Candidate state and
custom logic are session-local. There is no final persistence, SAT/SMT, fuzzy
logic, GPU/SIMD synthesis, arbitrary signature, or production-polish claim.

TinyLogic is ready for the next reviewed phase, but Phase 5 stops here.
Configurable primitive operators remain a separate future milestone requiring
coordinated lexer/parser, AST/DAG, IR, semantics, editor, Laboratory, synthesis,
and persistence work.
