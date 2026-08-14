# TinyLogic Phase 6 review report

Date: 2026-08-09 (Europe/Rome)

## Outcome

Phase 6 implements the requested product boundary: a less crowded, grouped and
keyboard-oriented desktop laboratory; versioned local workspaces and portable
finite-logics; bounded local exports; optional Quick Start and contextual Help;
and a separate equation-defined fuzzy backend with direct evaluation, traces,
bounded visualization and CSV export.

The existing semantics-neutral parser/AST/compiled DAG, five primitive
instructions, Boolean and finite backends, Query API, stable Matrix Editor
identities, deterministic witnesses, and bounded Phase 5 synthesis remain the
authoritative foundations. Fuzzy degrees are checked `f64` values, never
`TruthValueId`s. TypeScript does not implement logical equations. Runtime use
remains local-only with no account, telemetry, cloud service, or network API.

The implementation does not start Phase 7 and does not add arbitrary primitive
signatures, fuzzy rule systems, SAT/SMT, GPU/distributed execution, Python/WASM,
cloud synchronization, or automatic updates.

## Dependencies, licensing, and privacy

The semantic core remains dependency-free stable Rust with no `unsafe`. The
desktop now uses locked `serde_json` for the explicit local file schemas and
locked `tauri-plugin-dialog` 2.7.1 for native local open/save pickers; it does
not download components during normal operation. Their declared MIT/Apache-2.0
licensing is compatible with the existing dual-licensed project and Tauri
stack. The complete locked desktop graph remains the source of truth for final
third-party notices.

Workspace persistence, reports, CSV generation, tutorial evidence, and fuzzy
sampling all run locally. No Phase 6 feature adds telemetry, an account,
database, cloud endpoint, or runtime network request.

## Pre-change baseline

All meaningful Phase 5 baseline gates passed before substantive Phase 6 work:

| Layer | Recorded baseline evidence |
| --- | --- |
| Core Rust | Formatting, locked/offline check, 204 tests, strict all-target Clippy, and release build passed. |
| Desktop Rust | Formatting, locked check, 27 tests, and strict all-target Clippy passed. |
| Frontend | `svelte-check` reported 0 errors and 0 warnings; 12 Vitest tests passed; the production frontend build passed. |

No pre-change semantic or release-gate failure had to be carried into Phase 6.
The production Phase 5 interface was also captured at 1366×768, 1728×1000,
and 900×768 before redesign. Source references are:

- `work/visual-review/before-phase5-workbench-1366x768.png`;
- `work/visual-review/before-phase5-workbench-1728x1000.png`;
- `work/visual-review/before-phase5-workbench-900x768.png`; and
- the corresponding `before-phase5-*` Matrix Editor captures.

## Concrete Phase 5 UX findings

The review found structural issues rather than a colour/theme problem:

| Finding | Concrete evidence | Phase 6 response |
| --- | --- | --- |
| Flat navigation had reached capacity. | Seven equal-width tabs occupied a complete row at 1366 px and became densely packed at 900 px; adding Fuzzy as an eighth peer would have worsened orientation. | Areas are grouped into Explore, Analyze, Build, and Fuzzy. Wide windows use a navigation rail; widths below 1,100 CSS px use one grouped selector without horizontal navigation scrolling. |
| Formula controls consumed permanent vertical space. | The large textarea, semantics selector, operator buttons, alias copy, derived expansion, and parse diagnostic occupied roughly the upper third of the Phase 5 view before tool content began. | The complete editor remains only in Workbench. Other areas receive a compact formula/semantics context strip and an Edit action. |
| Parser implementation detail was primary UI. | The baseline visibly led with `bytes 6..7`, while the source location was not marked for a non-technical user. | Normal mode maps UTF-8 spans to a visible source marker and direct explanation. Raw byte offsets remain Advanced-only diagnostics. |
| Product chrome emphasized development state. | The permanent header included a prominent `Phase 5` badge but no workspace name, save status, or file actions. | The phase badge is removed. The restrained header exposes workspace state, New/Open/Save, Examples, Help, commands, and mode. |
| Primitive and derived operators competed visually. | NAND/NOR/XOR/XNOR appeared alongside primitive buttons without a strong category boundary. | NOT/AND/OR/IMPLIES/IFF remain primary; the four macros are visibly labelled Derived and still insert only primitive expansions. |
| Tool pages exposed implementation history. | Compare jobs were presented together, Logic Lab began with a long result list, inexpensive analyses depended on Refresh controls, and Synthesis exposed configuration/counters before a clear task flow. | Compare has Across logics/Logic Diff/Separator jobs; Logic Lab has hold/fail summary, filters, and failures-first; inexpensive summaries refresh from dependency changes; Synthesis uses a guided Normal flow with presets and precise terminal outcomes. |
| Matrix setup competed with matrix work. | Creation/clone controls remained visually dominant after editing had begun, while Apply had no neighboring disk-save concept to contrast with. | Creation controls collapse after initialization; the truth-value/matrix work is primary; Apply, Save, draft-unapplied, and workspace-unsaved are separate concepts. |
| The empty state assumed prior product knowledge. | An empty/invalid formula mainly produced a waiting state without a guided next action. | The first-run Workbench offers Paste a formula, Try an example, and Quick Start. |

The final after-captures and focused visual verdict will replace:

| View | Final evidence |
| --- | --- |
| Workbench, approximately 1366×768 | `evidence/visual/after-workbench-1366x768.png` |
| Common larger notebook/desktop size | `evidence/visual/after-workbench-1728x1000.png` |
| Narrow practical width | `evidence/visual/after-workbench-900x768.png` |
| Matrix Editor and Fuzzy Lab spot checks | `evidence/visual/after-matrix-1366x768.png`; `evidence/visual/after-fuzzy-production-smoke.png` |

## Information architecture and interaction changes

The application now exposes eight areas in four conceptual groups:

```text
EXPLORE  Workbench · Truth Table · Structure
ANALYZE  Compare · Logic Lab
BUILD    Matrix Editor · Synthesis
FUZZY    Fuzzy Lab
```

The current formula, semantics, and workspace save state remain visible without
duplicating the full editor. Normal mode is the default and retains genuine
mathematical terms while hiding stable numeric keys, register IDs, canonical
fingerprints, and detailed work counters unless Advanced mode is requested.

Additional implemented behavior includes:

- a paste-first, debounced formula editor with no Compile button;
- preserved ASCII, Unicode, and documented limited LaTeX aliases;
- an empty Workbench with three direct next actions;
- coherent Compare sub-jobs and a concise Logic Lab hold/fail summary;
- failures-only/category filters and failures-first exploration;
- matrix-first draft editing with keyboard-accessible Move Up/Move Down;
- bounded 100-snapshot draft-only undo/redo with `Ctrl+Z`, `Ctrl+Y`, and
  `Ctrl+Shift+Z` outside text fields;
- guided synthesis steps, Classical-like AND/OR, commutative, lattice-meet,
  and involutive-NOT presets; and
- outcome wording that distinguishes found, complete-with-none, exhausted, and
  cancelled searches without erasing candidates already found.

Phase 5 paths—traces, matrix-cell navigation, Logic Diff, separators, derived
macros, examples, command palette, synthesis, isomorphism, and candidate import—
remain part of the integrated UI rather than being duplicated under new names.

## Workspace persistence

### Schema and durable boundary

`.tinylogic` is UTF-8 JSON with an explicit envelope:

```json
{
  "format": "tinylogic-workspace",
  "schemaVersion": 1,
  "appVersion": "0.1.0",
  "workspace": { "...": "validated version-1 state" }
}
```

The reader accepts exactly schema version 1. A newer version receives a clear
newer-version error; another unsupported version or format ID is rejected
rather than guessed.

Persisted authoring state includes:

- primary and comparison formulas;
- selected Boolean, finite built-in, active custom, or fuzzy semantics;
- finite/Boolean assignments by variable name;
- compact section/tool/operator and Normal/Advanced orientation;
- synthesis request for the current Matrix Editor draft and up to 64
  explicitly pinned complete candidates;
- fuzzy family, direct named degrees, varying axes, independently named fixed
  sample degrees, and resolution; and
- the complete Matrix Editor state described below.

Evaluations, witnesses, truth-table pages, traces, property/diff results,
rendered graphs, fuzzy sample arrays, active synthesis workers/DFS stacks,
focus, hover, and open overlays are derived or transient. They are deliberately
not semantic authority in the file and are recomputed after load.

### Stable Matrix identity and active/draft separation

The workspace retains truth-value display order and exact stable `ValueKey`
identities, the monotonic next-key counter, designation, false/true mappings,
all five keyed matrices, and intentional incomplete cells. Loading rejects
duplicate/dangling keys, missing coordinates, invalid references, and a
counter that could reuse a deleted identity.

The applied custom source and editable draft are separate persisted snapshots.
An active revision A and newer unapplied draft revision B therefore remain
different after reopening. The active snapshot must compile as a valid
`FiniteLogic`; an incomplete draft may remain incomplete. Applying never saves,
and saving never applies.

Pinned synthesis candidates persist because the user deliberately promotes
them to authoring artifacts. Running jobs, progress, and ordinary unpinned
results do not.

### Transactional read, bounded input, and safe write

Loading bounds and reads the complete file, validates its header/schema,
authoring limits, every stable editor reference, active runtime, draft base,
and pinned candidates, constructs a complete candidate session, and only then
commits it. A malformed or semantically invalid file leaves the open workspace
unchanged.

| Input or structure | Limit |
| --- | ---: |
| `.tinylogic` | 16 MiB |
| `.tinylogic-logic` | 4 MiB |
| Formula | 256 KiB UTF-8 |
| Named finite or fuzzy assignments | 4,096 each |
| Fixed fuzzy sample assignments | 4,096 |
| Pinned candidates | 64 |
| Finite truth values | 256 |
| Fuzzy varying axes | 2 |
| Fuzzy resolution per axis | 201 |

Save/Save As serialize and validate the complete candidate first, write a
unique sibling temporary file, flush and synchronize it, and then replace the
target. Existing data is not opened with truncation before replacement is
ready. Replacement failure attempts recovery of the prior file. Symlinks and
non-regular output targets are refused.

Native local pickers support New/Open/Save/Save As and the export actions.
New, Open, and window close use a Save/Discard/Cancel guard whenever durable
workspace authoring is dirty.

## Portable custom logic and export

Save creates resumable authoring state. Export creates an interchange or
communication artifact and never clears workspace dirty state merely because
an export succeeded.

- **Portable logic (`.tinylogic-logic`)** uses its own format ID and schema-v1
  envelope. It preserves stable keys, next-key counter, order, designation,
  constants, and all five complete matrices. Import is transactional and opens
  an unapplied draft without replacing active custom semantics.
- **Markdown report** is deterministic structured Rust output, not scraped UI.
  It conditionally includes canonical formula, semantics, assignments,
  evaluation/designation, bounded validity/equivalence evidence, Matrix Editor
  status, synthesis configuration/pins, and explicitly sampled fuzzy analysis.
- **Truth-table CSV** has a preflight plan reporting total rows, selected limit,
  exported rows, and truncation. Rust streams canonical rows from a cursor;
  the frontend never receives the complete table. The explicit row limit is
  `1..=1,048,576`, and a bounded prefix is labelled truncated when applicable.
- **Fuzzy CSV** delegates to the core grid, includes one or two coordinate
  columns plus result, includes endpoints, uses X-fastest order, and writes at
  most 40,401 explicitly sampled rows.

All four outputs use the checked sibling-write path. A million-row derived
table is never embedded inside `.tinylogic`.

## Optional Quick Start

First run offers **Start Quick Start** and **Skip for now** before any lesson.
The tutorial is four short steps backed by real Rust results:

1. parse Unicode excluded middle `p ∨ ¬p` and show its canonical form;
2. select K3 and show the `p = U` counterexample;
3. inspect the ordinary K3 Evaluation Trace; and
4. connect a trace operation to its exact K3 matrix cell.

**Skip tutorial** is present at every lesson. Skipping immediately returns
unrestricted application access. “Don't show automatically again” is a local
presentation preference, not a feature lock, and Help can always reopen Quick
Start. Tutorial evidence is prepared in a temporary context and does not
replace formulas, semantics, assignments, editor state, synthesis state, or
dirty state in the real workspace.

## Contextual Help

Help opens a local drawer appropriate to Workbench, Truth Table, Compare,
Structure, Logic Lab, Matrix Editor, Synthesis, or Fuzzy Lab. It explains the
current task and its critical distinctions—for example raw value versus
designation, Logic Diff alignment, bounded synthesis outcomes, Apply versus
Save, and sampled fuzzy evidence.

A compact glossary covers designation, valuation, truth function, validity,
equivalence, counterexample, finite logic, fuzzy degree, associativity,
isomorphism, and synthesis. A separate entry explains that Normal mode keeps
the mathematics while Advanced mode adds implementation diagnostics. Essential
content is click/keyboard reachable and not hover-only.

## Fuzzy semantics

### Separate checked backend

Fuzzy semantics reuse the parser, AST, and semantics-neutral
`CompiledFormula`, but execute in a sibling backend over checked `f64` degrees
in `[0,1]`. `false` maps to `0`; `true` maps to `1`. `NaN`, infinities, and
out-of-range inputs are rejected rather than clamped. There is no hidden
designation threshold, fuzzy-validity verdict, or finite truth matrix.

For each family below, `IFF(a,b) = AND(IMPLIES(a,b), IMPLIES(b,a))` using that
same family's operations.

| Stable ID | NOT | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| `zadeh-kd` | `1-a` | `min(a,b)` | `max(a,b)` | `max(1-a,b)` | `min(max(1-a,b),max(1-b,a))` |
| `lukasiewicz-weak` | `1-a` | `min(a,b)` | `max(a,b)` | `min(1,1-a+b)` | `min(min(1,1-a+b),min(1,1-b+a))` |
| `lukasiewicz-strong` | `1-a` | `max(0,a+b-1)` | `min(1,a+b)` | `min(1,1-a+b)` | `max(0,min(1,1-a+b)+min(1,1-b+a)-1)` |
| `godel` | `1` if `a==0`, else `0` | `min(a,b)` | `max(a,b)` | `1` if `a<=b`, else `b` | `min(I(a,b),I(b,a))` with the preceding Gödel implication |

### Execution, sampling, and UI

The compiled scalar evaluator has allocating and caller-scratch APIs; the
repeated instruction loop allocates nothing. The independent recursive AST
oracle carries its own primitive equations and does not call the compiled
evaluator's `apply_*` functions. Fuzzy traces expose numeric inputs/results and
the equation used, not finite matrix coordinates.

Contiguous batches are limited to 40,401 assignments and 1,000,000 scalar
inputs. Grid sampling is endpoint-inclusive and deterministic: one-dimensional
curves default to 201 points; two-dimensional heatmaps default to 101×101;
resolution is limited to 2–201 per axis; and X changes fastest. One desktop
request can evaluate the same formula/grid across up to all four families, so
the WebView does not make one bridge call per point.

Fuzzy Workbench synchronizes slider and numeric inputs and updates direct
evaluation/trace through Rust. Fuzzy Lab can explore a formula or primitive,
vary one axis for an SVG curve or two for a Canvas heatmap, compare families,
inspect points by pointer or keyboard, and display fixed assignments plus
sampled minima/maxima as text. Truth Table redirects fuzzy work to Fuzzy Lab;
Matrix Editor and Synthesis remain finite-only.

Every chart, CSV, range, minimum, and maximum is labelled **Sampled**. A finite
grid is numerical exploration and is **not proof** of validity, equivalence,
or a universal extremum over `[0,1]^n`. Raising resolution never converts
sampling into an exact continuous decision procedure.

## Fuzzy correctness evidence

The focused core set contains 17 tests covering:

- exact stable registry IDs, metadata equations, and family-discriminating
  interior values;
- rejection of non-finite/out-of-range degrees without clamping;
- deterministic compiled-versus-recursive cross-validation for all four
  families, nine formulas, and the Cartesian grid
  `{0,0.25,0.5,0.75,1}^n` appropriate to each formula;
- classical primitive results at Boolean endpoints for every family;
- every unary and binary L3 primitive cell against Łukasiewicz weak;
- every unary and binary K3/Strong-Kleene grid cell against Zadeh/Kleene-Dienes;
- scratch reuse, trace/final-result agreement, and absence of finite matrix
  coordinates in fuzzy traces;
- contiguous batch equivalence, full validation before output mutation, hard
  request bounds, and constant-formula behavior; and
- grid axis/resolution validation, defaults, inclusive endpoints, row-major
  X-fastest coordinates, maximum size, and caller-owned buffer checks.

Desktop tests additionally exercise family DTO equations, named-assignment
validation, one-roundtrip multi-family sampling/extrema, fuzzy CSV ordering,
and saved fuzzy authoring round trips that reproduce direct evaluation while
keeping Fuzzy Lab fixed degrees separate. These are finite implementation
checks, not a proof about every real input.

## Focused Phase 6 performance evidence

The final focused rerun used:

```text
cargo bench --locked --offline --features benchmarks --bench phase6_fuzzy
```

It ran an optimized dependency-free harness on the recorded Windows 11 / Intel
Core i7-13620H host with rustc 1.97.0. Parsing/compilation were outside timing;
four warm-ups preceded calibration; 11 samples reported integer nanoseconds per
evaluation or sampled row.

| Workload | Units/call | Calls/sample | Median ns/unit | Min | Max |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scalar, allocating scratch | 1 | 65,536 | 61 | 57 | 73 |
| Scalar, reused scratch | 1 | 65,536 | 25 | 24 | 31 |
| Contiguous batch, 10,000 rows | 10,000 | 64 | 24 | 23 | 25 |
| Default 1D grid, 201 points | 201 | 4,096 | 21 | 21 | 22 |
| Default 2D grid, 101×101 | 10,201 | 64 | 22 | 21 | 30 |

On this one local run, scratch reuse removed most of the visible allocation
cost and bounded batch/grid paths were in the 21–24 ns/row median range. These
are non-isolated machine-specific microbenchmarks, not portable guarantees.

The Phase 3 evaluator/query suite was not rerun because Phase 6 added separate
fuzzy evaluator/batch/grid/oracle modules without modifying the Boolean/finite
hot loops, bit-parallel traversal, assignment enumeration, or Query engine it
times. The Phase 5 synthesis suite was not rerun because the synthesis search,
propagation, pruning, canonicalization, and certification engines it times were
untouched. GUI, persistence, Help, export, and separate fuzzy work do not by
themselves justify unrelated historical reruns. A final source-boundary review
confirmed that no later integration edit crossed those Boolean/finite query or
synthesis-engine boundaries.

## Accessibility

Implemented accessibility behavior includes:

- one shared modal/drawer/palette component with `role="dialog"`, accessible
  title and close label, initial focus, Tab/Shift+Tab cycling, Escape close,
  and focus restoration to the invoker;
- grouped navigation that changes to a native labelled selector at narrow
  widths instead of requiring horizontal scrolling;
- global keyboard access for commands, New/Open/Save/Save As, Help, and
  draft-only undo/redo, while preserving ordinary text-input undo;
- retained keyboard Move Up/Move Down for Matrix Editor reordering and explicit
  row/column/operator context for matrix controls;
- Fuzzy chart arrow/Home/End inspection, ARIA value text, exact coordinate and
  result readout, and textual sampled extrema/fixed assignments so colour is
  not the only information carrier; and
- essential tutorial/help explanations available by click and keyboard rather
  than hover alone.

This is meaningful implementation evidence, not a WCAG certification or a
substitute for a broad accessibility certification. The installed-production
smoke passed initial modal focus, Escape close and focus return, F1 Help,
command-palette navigation, matrix undo/redo shortcuts, and keyboard inspection
of both sampled fuzzy chart forms.

## Final verification matrix

The following results come from the final integrated source candidate.

| Gate | Final status/evidence |
| --- | --- |
| Core `cargo fmt --check` | Passed, exit 0 |
| Core locked/offline check | Passed, exit 0 |
| Core full tests | Passed, exit 0 — 221 tests |
| Core strict all-target Clippy | Passed, exit 0 |
| Core locked/offline release build | Passed, exit 0 |
| Desktop Rust formatting | Passed, exit 0 |
| Desktop Rust locked check | Passed, exit 0 |
| Desktop Rust full tests | Passed, exit 0 — 48 tests |
| Desktop Rust strict all-target Clippy | Passed, exit 0 |
| Frontend `pnpm check` | Passed, exit 0 — 0 errors and 0 warnings |
| Frontend Vitest | Passed, exit 0 — 30 tests in 3 files |
| Frontend production build | Passed, exit 0 — 165 modules transformed |
| Focused fuzzy benchmark | Passed; exact final rerun recorded above |
| Conditional Phase 3/5 benchmark decision | Historical suites not rerun; their engine boundaries remained untouched |
| Production Tauri executable build | Passed; approved retry completed after the first restricted-network NSIS lookup failed |
| NSIS installer build/test scope | Built, executed once in silent current-user mode, exit 0; installed 0.1.0 app launched |
| One approximately 39-action production smoke path | Passed as 9 grouped checkpoints; `evidence/smoke/phase6-production-smoke.json` plus cross-layer file and native-picker evidence |
| Focused 1366/large/narrow visual review | Passed; no horizontal overflow; `evidence/visual/after-workbench-*.png` plus Matrix/Fuzzy spot checks |

The manual smoke evidence must record the high-value cross-layer path: optional
first-run/skip/reopen behavior; Unicode parse; finite evaluation/trace/cell;
Matrix undo/redo/Apply and unsaved state; active-A/draft-B save/reload;
portable/Markdown/table exports; responsive bounded synthesis; fuzzy direct
evaluation/trace/1D/2D/sample labelling/CSV; fuzzy save/reload; and keyboard
access to commands, Help, Save, and navigation.

## Native and review artifacts

The installer remains unsigned and carries the configured offline WebView2
runtime. It was executed once in silent current-user mode, returned exit code
0, and the installed application was launched for the production checks.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `tinylogic-desktop.exe` | 11,014,144 | `F73E9F81E042ACCD38F94F6B9C3F67D7E5280DDBB562A183A52F017690F0B9A7` |
| `TinyLogic Laboratory_0.1.0_x64-setup.exe` | 215,023,054 | `E63A6B5C5AD98E6FC50E710829B56C3CB251523A352D9D340C5B356E06D1E45A` |
| `TinyLogic-0.1.0-Phase6-complete.zip` | Recorded after archive creation | See `TinyLogic-0.1.0-Phase6-SHA256SUMS.txt` |
| `TinyLogic-0.1.0-Phase6-source.zip` | Recorded after archive creation | See `TinyLogic-0.1.0-Phase6-SHA256SUMS.txt` |

Package structure and exclusion rules are documented in `PACKAGE_PHASE6.md`.

## Known limitations

- Fuzzy grids are bounded numerical samples, never continuous proofs; there is
  no thresholded fuzzy validity/equivalence and no exact general theorem prover
  over `[0,1]`.
- There are no fuzzy rule bases, linguistic-variable inference systems,
  neural-fuzzy features, or synthesis of continuous fuzzy functions.
- The primitive signature remains constants plus NOT, AND, OR, IMPLIES, and
  IFF. NAND/NOR/XOR/XNOR remain derived formulas, not independently editable
  primitive matrices.
- There is no SAT/SMT/Z3, GPU/distributed execution, Python binding, WASM, cloud
  synchronization, telemetry, or automatic update system.
- Workspace schema v1 has explicit rejection but no migration from a future
  schema, autosave, multi-document model, or crash-recovery journal.
- Truth-table export is streamed but deliberately capped at 1,048,576 rows;
  it has preflight/truncation rather than an unbounded export promise and no
  mid-write cancellation protocol.
- Matrix selectors are practical for small research domains (roughly 2–6
  values) and are not virtualized for the core's theoretical 256-value limit.
- Synthesis remains deterministic, bounded, and potentially exponential; one
  process-local job is supported.
- Only the Windows NSIS release target is configured. Code signing, broad
  installer validation, production accessibility certification, and extended
  usability testing remain Phase 7 hardening work.

## Phase 7 readiness and stop boundary

The architecture is positioned for a Phase 7 focused on final production
hardening and polish rather than first-time implementation of Save, Help, or
fuzzy exploration. All Phase 6 release, installed-production smoke,
cross-layer file, focused visual, and native artifact checks recorded above
passed within their stated boundaries.

Final decision: Phase 6 is complete and ready for a separately authorized
Phase 7 review; no Phase 7 work has started.

Phase 6 stops here. Phase 7 must not begin automatically.
