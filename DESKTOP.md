# TinyLogic Desktop

`desktop/` is the live TinyLogic Laboratory application. Phase 7 identifies
the corrective Windows candidate as version 0.1.2. It is a
single-window Svelte 5 application inside Tauri 2, backed by a thin Rust
adapter that calls the same `tinylogic` library used by the CLI. The frontend
does not implement a second parser, evaluator, query engine, algebra engine,
fuzzy semantics engine, or persistence schema.

```text
Svelte views
    -> typed TypeScript invoke wrappers
    -> 51 registered Tauri commands and local session/job/file state
    -> TinyLogic parser / compiler / evaluators / Query API / Laboratory API
```

The application is local-only: it has no account, cloud service, telemetry,
database, or network API. Phase 6 adds local workspace files and exports, but
does not add any network dependency.

## Application shell and shared formula state

The persistent header focuses on workspace and user actions: workspace name
and unsaved marker, New/Open/Save, additional import/export actions, Commands,
Examples, Help, and Normal/Advanced mode. The wide layout uses a grouped
navigation rail; below 1,100 CSS pixels it becomes a compact grouped select.
Primary navigation never requires horizontal scrolling.

The groups are **EXPLORE** (Workbench, Truth Table, Structure), **ANALYZE**
(Compare, Logic Lab), **BUILD** (Matrix Editor, Synthesis), and **FUZZY**
(Fuzzy Lab). Only Workbench shows the complete formula editor. Every other
area shows a compact Formula Context strip with the current formula,
semantics, and an Edit action that returns to and focuses Workbench.

Operator buttons insert TinyLogic's ASCII syntax for `NOT`, `AND`, `OR`,
`IMPLIES`, and `IFF`. The lexer also accepts `¬ ∧ ∨ → ↔ ⊤ ⊥` and the
documented exact LaTeX-style aliases; the canonical interpretation preview
always comes back from Rust in stable ASCII. NAND/NOR/XOR/XNOR remain visibly
labelled Derived macros and insert primitive expansions rather than new IR
operations. Formula changes immediately invalidate stale semantic results and
start a 250 ms debounced parse. Revision counters prevent older responses from
replacing newer edits. Normal mode turns a parser span into a readable message
and marked source line; Advanced mode additionally exposes the raw UTF-8 byte
range.

When parsing succeeds, the frontend holds the ordered variable list and keeps
the current valuation within the selected semantic domain. Matrix Editor and
Synthesis remain accessible while a formula is invalid; formula-dependent
areas wait for valid shared input.

## Grouped navigation and eight live areas

| Area | Live behavior |
| --- | --- |
| **Workbench** | Evaluates one Boolean/finite valuation, validity, and raw equivalence, or one checked fuzzy assignment. Explain Result renders the authoritative Rust trace. Finite counterexamples load their assignment, page/highlight the exact table row, and link trace operations to exact matrix cells. |
| **Truth Table** | Requests a range-addressed page, supports direct offset and Previous/Next, and renders at most 100 rows. Selecting it from Fuzzy Lab restores the last finite semantics before loading rows; any row can be loaded into Workbench with a trace. |
| **Structure** | Shows AST size/depth, compiled DAG size, instruction/register counts, shared-subexpression savings, operator counts, and local AST/DAG graph views. |
| **Compare** | Separates Across logics, mapped Logic Diff, and bounded Separator jobs. Candidate and aggregate semantic-work exhaustion remain explicitly bounded rather than being reported as non-existence. |
| **Logic Lab** | Summarizes properties that hold/fail; filters All, Failures, Algebra, and Semantic laws; can show failures first; and links recomputable witnesses to concrete matrix applications. |
| **Matrix Editor** | Edits stable-key partial drafts, distinguishes fixed/missing/synthesized cells, maintains 100-step draft-only undo/redo, keeps Apply separate from Save, and explicitly activates a validated immutable custom revision. |
| **Synthesis** | Guides target/preset, explicit properties, checked search size, search, and results; keeps Advanced counters secondary; supports cancel, candidate/base inspection, pinning, and import as an unapplied draft. |
| **Fuzzy Lab** | Evaluates equation-defined families, compares one or more families, renders keyboard-inspectable 1D curves or 2D heatmaps, reports sampled extrema, and exports explicitly sampled CSV data. |

The scalar Boolean backend is available in the Workbench and truth-table
queries. Cross-logic comparison, separator search, inspection, and algebra
analysis operate on finite logics, including the finite classical built-in and
an activated custom logic. Fuzzy Workbench and Fuzzy Lab call the separate
checked-`f64` backend; they do not reinterpret finite IDs or implement a
threshold in TypeScript.

## Tauri command adapter

`desktop/src/api.ts` exposes one typed wrapper for every command registered in
`desktop/src-tauri/src/lib.rs`:

| # | Command | Responsibility |
| -: | --- | --- |
| 1 | `list_logics` | List scalar Boolean, immutable finite built-ins, and the active custom logic when present. |
| 2 | `parse_formula` | Parse/compile once and return canonical source, variables, and formula metrics. |
| 3 | `evaluate_formula` | Evaluate one externally supplied assignment with normal checked evaluator entry points. |
| 4 | `validity` | Return validity, total row count, and an optional deterministic counterexample. |
| 5 | `equivalence` | Return exact raw-value equivalence and an optional separating witness. |
| 6 | `truth_table_page` | Return one bounded half-open row range without materializing preceding pages. |
| 7 | `formula_structure` | Return formula metrics plus AST and compiled-DAG graph DTOs. |
| 8 | `compare_logics` | Analyze one formula independently across selected finite domains. |
| 9 | `inspect_logic` | Return logic metadata, constants, designation, and primitive tables. |
| 10 | `analyze_logic` | Return finite-algebra property results and witnesses. |
| 11 | `find_separator` | Run bounded deterministic validity-separator enumeration. |
| 12 | `editor_new` | Replace the current draft with a new empty stable-key draft. |
| 13 | `editor_clone_builtin` | Replace it with an editable copy of a named built-in. |
| 14 | `editor_set_metadata` | Change the draft ID and/or display name. |
| 15 | `editor_add_value` | Add a fresh stable key and return it with the updated snapshot. |
| 16 | `editor_remove_value` | Remove a keyed value and make affected outputs/constants explicitly incomplete. |
| 17 | `editor_rename_value` | Rename a value without changing its identity or matrix meaning. |
| 18 | `editor_reorder_value` | Change visual/dense-compilation order without rewriting keyed semantics. |
| 19 | `editor_set_designated` | Toggle designation for a keyed value. |
| 20 | `editor_set_constant` | Select or clear the syntactic `false`/`true` mapping. |
| 21 | `editor_set_cell` | Select or clear one unary or binary keyed matrix output. |
| 22 | `editor_snapshot` | Return the current draft, validation, and active-custom summary. |
| 23 | `editor_use_custom` | Compile the draft and install the owned immutable result for this session. |
| 24 | `evaluation_trace` | Instrument ordinary execution and return deterministic steps plus exact finite matrix coordinates. |
| 25 | `logic_diff` | Compare finite structures only under explicit, known, shared-key, or certified alignment. |
| 26 | `synthesis_estimate` | Validate and propagate a draft/request, then return checked search-space counters. |
| 27 | `synthesis_start` | Start the single process-local worker without retaining the desktop-session lock. |
| 28 | `synthesis_poll` | Return status, progress, exhaustion, and bounded candidate count. |
| 29 | `synthesis_cancel` | Request cooperative cancellation atomically. |
| 30 | `synthesis_candidate` | Return matrix inspection, certified properties, isomorphism, fingerprint, and base comparison. |
| 31 | `synthesis_candidate_to_editor` | Project a candidate onto captured stable keys as an unapplied draft. |
| 32 | `editor_restore_snapshot` | Transactionally restore one validated draft snapshot for bounded undo/redo without changing active custom semantics. |
| 33 | `list_fuzzy_families` | Return stable fuzzy IDs, labels, descriptions, and all five primitive equations. |
| 34 | `evaluate_fuzzy_formula` | Evaluate one checked named degree assignment under a selected fuzzy family. |
| 35 | `fuzzy_evaluation_trace` | Return an equation trace with numeric register values and no finite matrix coordinate. |
| 36 | `sample_fuzzy_formula` | Batch one bounded formula/grid request across selected fuzzy families and return sampled extrema. |
| 37 | `workspace_new` | Replace session authoring/editor state with a clean untitled workspace and stop transient synthesis state. |
| 38 | `workspace_snapshot` | Return the durable authoring/editor state used by Save and frontend hydration. |
| 39 | `workspace_open` | Read, bound, parse, and transactionally validate a versioned `.tinylogic` workspace before replacing the session. |
| 40 | `workspace_save` | Validate and safely replace the workspace at its current path. |
| 41 | `workspace_save_as` | Validate and safely write a workspace to a checked `.tinylogic` path. |
| 42 | `portable_logic_import` | Validate a `.tinylogic-logic` file and load it as an unapplied Matrix Editor draft. |
| 43 | `portable_logic_export` | Export the complete validated stable-key draft as a versioned portable logic. |
| 44 | `export_markdown_report` | Produce a deterministic local report from current authoring and structured Rust results. |
| 45 | `plan_truth_table_csv_export` | Return total/exported rows and truncation before a bounded CSV write. |
| 46 | `export_truth_table_csv` | Stream canonical Boolean/finite rows to bounded CSV without a frontend-sized table array. |
| 47 | `export_fuzzy_sample_csv` | Recompute and export one explicitly sampled 1D/2D fuzzy grid. |
| 48 | `synthesis_pin_candidate` | Copy one complete inspected candidate into the bounded workspace library. |
| 49 | `synthesis_unpin_candidate` | Remove one pinned candidate by workspace ID. |
| 50 | `pick_open_path` | Open a native local file picker for a supported input kind. |
| 51 | `pick_save_path` | Open a native local save picker with a checked suggested name. |

The adapter returns structured camel-case DTOs. Errors have a stable `code`, a
human-readable `message`, and optional fields such as `span`, `formulaSide`,
`operator`, `matrix`, `requiredRows`, and `maximumRows`. Presentation strings
remain in Svelte; semantic answers remain structured.

Validity, equivalence, truth-table paging, cross-logic comparison, algebra
analysis, and separator search run through Tauri's blocking-task pool. A
synthesis session instead lives in its own named native worker and publishes
small mutex-protected snapshots; it has explicit polling and cancellation.

## Truth-table range contract

The UI always invokes `truth_table_page(source, logicId, start, 100)`. The
backend calculates `end = min(start + limit, totalRows)` with checked addition
and returns the half-open range `[start, end)`. It creates only those rows; it
does not allocate or traverse earlier pages. An offset beyond the total is a
structured `rowRangeOutOfBounds` error.

For a 1,024-row formula the starts are `0, 100, ..., 900, 1000`. The final
request is exactly:

```text
start       1000
end         1024
row indices 1000..1023
row count   24
```

The UI therefore displays rows `1,000–1,023`, and disables Next because
`end >= totalRows`. A witness at row `1,023` maps to start `1,000` by
`floor(row / 100) * 100`, so witness navigation uses the same final partial
page rather than requesting an overlapping window.

## Fuzzy Workbench and Fuzzy Lab

The semantics selector keeps Boolean, finite, and fuzzy systems in separate
categories. Fuzzy Workbench synchronizes slider and numeric degree inputs,
rejects non-finite or out-of-range values in Rust, returns one degree, and can
show an equation trace. It never maps a degree to `TruthValueId`, a finite
matrix coordinate, or an automatic designated/not-designated label.

The four stable family IDs and backend equations are:

| ID | NOT | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| `zadeh-kd` | `1-a` | `min(a,b)` | `max(a,b)` | `max(1-a,b)` | `min(IMPLIES(a,b),IMPLIES(b,a))` |
| `lukasiewicz-weak` | `1-a` | `min(a,b)` | `max(a,b)` | `min(1,1-a+b)` | `min(IMPLIES(a,b),IMPLIES(b,a))` |
| `lukasiewicz-strong` | `1-a` | `max(0,a+b-1)` | `min(1,a+b)` | `min(1,1-a+b)` | `max(0,IMPLIES(a,b)+IMPLIES(b,a)-1)` |
| `godel` | `1` iff `a==0`, else `0` | `min(a,b)` | `max(a,b)` | `1` if `a<=b`, else `b` | `min(IMPLIES(a,b),IMPLIES(b,a))` |

Fuzzy Lab can explore a formula or one primitive connective, hold remaining
variables fixed, compare multiple families in one backend request, and render
one varying variable as an SVG curve or two as a Canvas heatmap. Defaults are
201 points for 1D and 101 × 101 for 2D; the hard maximum is 201 per axis.
Charts expose the current sampled point, fixed assignments, sampled minimum,
and sampled maximum as text in addition to the graphic.

All UI and export language deliberately says **Sampled analysis**, **Sampled
minimum**, and **Sampled maximum**. A finite grid is numerical exploration,
not proof of continuous validity or equivalence over `[0,1]`. See
[FUZZY.md](FUZZY.md) for the complete semantic and sampling contract.

## Matrix coordinates and custom activation

Editor snapshots are validated by compiling the current `EditableLogic`. A
valid snapshot enables **Apply custom logic**. Activation stores an owned,
immutable `FiniteLogic` in `DesktopState`, exposes it under selection ID
`custom`, refreshes the logic selector, selects it, and returns to the
Workbench. Every later successful draft mutation advances the draft revision
and marks it unapplied, but preserves the active immutable custom revision.
Only explicit Apply replaces active semantics. Built-ins remain immutable.

`MatrixCoordinateDto.coordinateSpace` must be checked before interpreting its
numbers:

| `coordinateSpace` | Meaning of `row` / `column` | `flatIndex` | Frontend action |
| --- | --- | --- | --- |
| `editorKey` | Stable draft `ValueKey` values | Absent | Match the exact keyed editor cell and highlight it. |
| `denseIndex` | Dense row/column positions in a validated runtime table | Present | Report the runtime diagnostic; never treat these positions as editor keys. |

The frontend highlighting helper accepts only `editorKey`. This prevents a
dense runtime position from being accidentally retargeted after value reorder.
The complete identity, edit, validation, and reindexing rules are documented in
`MATRIX_EDITOR.md`.

Matrix Editor history is frontend-owned and draft-only. It retains at most 100
immutable snapshots and covers successful metadata, value, designation,
constant, matrix, clear-operator, and candidate-import mutations. Undo/redo
uses transactional `editor_restore_snapshot`; it never silently rolls back the
already applied immutable custom logic. New edits after Undo discard the redo
branch. `Ctrl+Z`, `Ctrl+Y`, and `Ctrl+Shift+Z` are ignored while typing in a
text field so normal text editing is preserved.

## Workspace persistence, dirty state, and export

`.tinylogic` is a dedicated JSON workspace format, not a serialization of the
Svelte store or transient Tauri DTO cache. Version 1 has the explicit envelope:

```json
{
  "format": "tinylogic-workspace",
  "schemaVersion": 1,
  "appVersion": "...",
  "workspace": { "...": "validated durable authoring state" }
}
```

The workspace saves primary/comparison formulas, selected semantics,
assignments by variable name, useful section/tool/operator orientation,
synthesis request, at most 64 complete pinned candidates,
and the primary fuzzy family, direct assignments, and formula-sample
axes/fixed assignments/resolution. Matrix state retains exact stable value
keys, the next-key counter, display order, designation, constants, all five
partial matrices, and incomplete cells. The active compiled custom logic and
editable draft are serialized separately, so applied revision A and newer
unapplied revision B remain distinct after load. Derived truth tables, traces,
analysis results, fuzzy plot points, and active synthesis workers are
recomputed rather than treated as persistent semantic authority. Primitive
connective sample targets and extra comparison-family selections are transient;
the persisted formula sample is re-requested after load.

Loading is transactional. TinyLogic first bounds the file (16 MiB), checks the
format and supported schema envelope, reconstructs and validates all stable
references, compiles any active custom/pinned logic, and validates
authoring limits. Only then does it replace the current session. A malformed,
oversized, wrong-format, newer/older unsupported, or semantically invalid file
therefore leaves the open workspace unchanged. Portable `.tinylogic-logic`
files use their own format ID, the same schema version, and a 4 MiB limit;
import loads a complete logic as an unapplied draft and does not change active
semantics.

Save and export create a unique temporary sibling, flush and sync it, and then
replace the target. If replacement fails, TinyLogic attempts to restore the
previous file and reports any recovery path. It refuses to replace symlinks or
non-regular targets. New, Open, and native window close are guarded whenever
the workspace is dirty, with explicit Save, Discard, and Cancel choices.

Two independent indicators remain visible:

- **Draft has unapplied changes** means Matrix Editor differs from the active
  custom runtime logic;
- **Workspace has unsaved changes** means durable authoring differs from the
  last file write.

Apply changes active runtime semantics and marks the workspace unsaved; it does
not write a file. Save writes active and draft state exactly as they stand; it
does not apply the draft.

The More file menu provides four distinct communication exports:

- `.tinylogic-logic`: a validated portable stable-key finite logic;
- Markdown: a deterministic report generated from current authoring and
  structured Rust results;
- truth-table CSV: canonical Boolean/finite rows streamed from Rust, planned
  first, explicitly bounded/truncated, and capped at 1,048,576 rows;
- fuzzy-sample CSV: a recomputed bounded 1D/2D grid in backend row order,
  explicitly described as sampled data.

Save preserves work for continued editing; Export produces a communication or
interchange artifact. Neither action applies a Matrix Editor draft. See
[WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md) for schema fields and limits and
[EXPORT.md](EXPORT.md) for exact output contracts.

## First run, contextual Help, dialogs, and keyboard

An empty Workbench offers three primary actions: **Paste a formula**, **Try an
example**, and **Quick Start**. On the first run, the tutorial offers **Start
Quick Start** and **Skip for now** before any lesson. Its four optional steps
use live Rust results to show a Unicode excluded-middle formula, the K3
counterexample, its Evaluation Trace, and the linked matrix cell. Skip is
available at every step, never restricts application access, and never replaces
the real workspace. “Don't show automatically again” is stored locally; Help
can always reopen the tutorial.

Help is contextual to the current area and includes short explanations, a
compact glossary, and the Normal/Advanced distinction. Essential information
is available by click and keyboard rather than hover alone. The shared Modal
component gives dialogs an accessible title and close action, moves focus
inside, cycles Tab/Shift+Tab, closes with Escape where permitted, and restores
focus to the invoker.

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open the searchable command palette |
| `Ctrl+N` | New workspace, through the unsaved-work guard |
| `Ctrl+O` | Open a workspace, through the unsaved-work guard |
| `Ctrl+S` | Save the current workspace |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+Z` | Undo a Matrix Editor draft mutation outside text inputs |
| `Ctrl+Y` or `Ctrl+Shift+Z` | Redo a Matrix Editor draft mutation outside text inputs |
| `F1` | Open contextual Help |
| `Escape` | Close the applicable modal, palette, or examples overlay |

The application accepts the platform Command modifier in place of Ctrl for
the global combinations. Inside the command palette, Arrow Up/Down changes
selection, Enter invokes, and Escape closes. Fuzzy curve/heatmap inspection is
keyboard reachable with Arrow keys and Home/End, with exact coordinates and
results exposed as text and ARIA value text so colour is not the only carrier.

## Command Palette, examples, and synthesis lifecycle

Ctrl+K opens a searchable keyboard palette. Arrow keys change selection,
Enter invokes, and Escape closes. Commands call the same tab/action functions
as visible buttons: evaluation, validity, equivalence, truth table, trace,
structure, logic analysis, comparisons, diff, separator, clone/editor,
synthesis, and examples. An impossible command remains visibly disabled; no
semantic computation is implemented inside the palette.

The local Examples Gallery contains ten stateful examples: classical excluded
middle and modus ponens, K3 excluded-middle failure, LP paraconsistency, L3
implication, K3/LP separator, evaluation trace, clone K3, a one-cell
associativity break, and classical AND synthesis. Selecting one changes the
live formula/logic/editor/synthesis state and runs the relevant existing
action. No example loads remote content.

A synthesis start captures a validated partial draft and stable-key template,
installs one active job record, then moves the core `SynthesisSession` into a
native worker. The frontend polls every 120 ms only while status is `running`.
Cancellation sets an atomic flag; the worker observes it between bounded core
steps and publishes `cancelled`. Terminal statuses are `complete`,
`workBudgetExhausted`, `cancelled`, or `failed`. There is no fake percentage:
the UI renders nodes, depth, prunes, completed candidates, raw solutions,
duplicates, classes, and semantic rows in Advanced mode. Normal mode presents
five steps: choose what to complete, select explicit properties, review the
checked search size, search, and inspect results. Presets for classical-like
AND/OR, a commutative operation, lattice-like meet, and involutive negation
populate visible controls; they do not add hidden constraints.

Candidate inspection invokes ordinary matrix inspection and algebra analysis,
the exact isomorphism engine, and structured Logic Diff. Import creates an
unapplied editor revision. The user must use the ordinary Apply action before
the candidate becomes Workbench semantics. Pin candidate instead stores a
complete validated definition in the bounded workspace library, where it is
saved with the workspace. Full search definitions and limits are in
[SYNTHESIS.md](SYNTHESIS.md).

## Local runtime and security boundary

The production webview CSP is restrictive:

```text
default-src 'self'
connect-src ipc: http://ipc.localhost
font-src 'self'
img-src 'self' data:
style-src 'self' 'unsafe-inline'
object-src 'none'
frame-src 'none'
base-uri 'none'
form-action 'none'
```

The development CSP adds only the local Vite server at
`http://127.0.0.1:1420` and its WebSocket. `withGlobalTauri` is disabled,
JavaScript prototype freezing is enabled, and the sole `main` capability grants
only close-event/window-close permissions needed for the native unsaved-work
guard. The frontend reaches the Rust adapter through the explicit invoke
surface. The only configured Tauri plugin is the local native dialog plugin,
which is hidden behind typed open/save path commands; no shell, updater, HTTP,
or telemetry plugin is configured.

The release bundle target is a Windows NSIS current-user installer. Tauri is
configured with WebView2 `offlineInstaller` mode, so the bundle carries the
offline runtime installer instead of requiring an installer-time download.
The window opens at 1440×900, is resizable, and has a 760×600 minimum.

Once installed, TinyLogic computation is offline and process-local. The CSP
does not permit external HTTP(S) connections, and the app has no feature that
attempts one. This runtime guarantee is separate from dependency acquisition:
the first Rust/Node dependency install normally needs a pre-populated cache or
registry access.

## Toolchain, versions, and build commands

The root semantic crate and desktop wrapper deliberately have different
minimum supported Rust versions (MSRVs):

- `tinylogic` core: Rust 1.74, dependency-free;
- `tinylogic-desktop`: Rust 1.88, because the locked Tauri graph includes
  `time`/`serde_with` releases that require 1.88.

The frontend manifest requires Node.js 24 or newer and pins pnpm 11.7.0. The
important locked versions are Svelte 5.56.8, Vite 7.3.6, TypeScript 5.9.3,
Vitest 3.2.7, Tauri JavaScript API 2.11.1, Tauri CLI 2.11.4, Tauri Rust crate
2.11.5, and `tauri-build` 2.6.3. Vite targets ES2022 and emits source maps.

From `desktop/`:

```powershell
pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm build
pnpm tauri dev
pnpm tauri build
```

`pnpm build` is not just a Vite invocation: the checked-in wrapper first runs
`svelte-check --tsconfig ./tsconfig.json`, then builds with Vite's runner
config loader. `pnpm tauri dev` starts the loopback-only Vite server through
the checked-in dev wrapper. `pnpm tauri build` repeats the checked frontend
build before compiling and bundling Tauri.

From the repository root, the Rust desktop adapter can be verified directly:

```powershell
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --check
cargo check --manifest-path desktop/src-tauri/Cargo.toml --locked
cargo test --manifest-path desktop/src-tauri/Cargo.toml --locked
cargo clippy --manifest-path desktop/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

After the Cargo registry and pnpm store are populated, add Cargo's `--offline`
flag and use `pnpm install --offline --frozen-lockfile` to reproduce the build
without dependency downloads. Lockfiles are checked in separately for the
frontend and desktop Rust graph.

## Locked direct dependencies and licenses

The frontend manifest has these direct runtime and development dependencies:

| Package | Version | Role | Declared license |
| --- | ---: | --- | --- |
| `@tauri-apps/api` | 2.11.1 | Runtime invoke API | Apache-2.0 OR MIT |
| `svelte` | 5.56.8 | Runtime UI framework | MIT |
| `@sveltejs/vite-plugin-svelte` | 6.2.4 | Build integration | MIT |
| `@tauri-apps/cli` | 2.11.4 | Desktop dev/bundle CLI | Apache-2.0 OR MIT |
| `svelte-check` | 4.7.4 | Svelte/TypeScript checking | MIT |
| `typescript` | 5.9.3 | Type checking | Apache-2.0 |
| `vite` | 7.3.6 | Frontend build/dev server | MIT |
| `vitest` | 3.2.7 | Frontend unit tests | MIT |

The desktop Rust manifest has these direct production, build, and test
dependencies:

| Package | Version | Role | Declared license |
| --- | ---: | --- | --- |
| `tauri` | 2.11.5 | Desktop runtime | Apache-2.0 OR MIT |
| `serde` | 1.0.228 | DTO serialization/derive | MIT OR Apache-2.0 |
| `serde_json` | 1.0.150 | Versioned workspace/portable JSON parsing and serialization | MIT OR Apache-2.0 |
| `tinylogic` | 0.1.2 (local path) | Semantic engine | MIT OR Apache-2.0 |
| `tauri-build` | 2.6.3 | Build dependency | Apache-2.0 OR MIT |
| `tauri-plugin-dialog` | 2.7.1 | Native local open/save dialogs | Apache-2.0 OR MIT |

The locked Windows GUI-transitive Rust graph contains exactly five packages
whose declared license is MPL-2.0:

| Package | Version |
| --- | ---: |
| `cssparser` | 0.36.0 |
| `cssparser-macros` | 0.6.1 |
| `dtoa-short` | 0.3.5 |
| `option-ext` | 0.2.0 |
| `selectors` | 0.36.1 |

These tables summarize direct packages and the MPL-2.0 subset. The generated
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) records the complete locked
Windows Cargo and installed pnpm graphs used for the Phase 7 distribution,
including development/build dependencies and any metadata-review boundary.

## Current limitations

- State contains one editable draft and at most one activated custom runtime
  logic. One versioned workspace is open at a time; there is no multi-document
  window model, autosave, crash-recovery journal, or schema migration beyond
  explicit version acceptance/rejection.
- Truth-table browsing is fixed at 100 rows per page and has no table
  virtualization, filtering, or sorting. CSV export is separately streamed and
  bounded rather than making the interactive table unbounded.
- The matrix editor renders literal selectors (`n + 4n²` for `n` values). The
  core accepts up to 256 values, but the current interaction is designed for
  roughly 2–6 and has no general bulk-fill/file-import or virtualization.
  Operator clearing and synthesis-candidate import are the two bounded bulk
  operations.
- The logical signature is fixed to constants plus primitive `NOT`, `AND`,
  `OR`, `IMPLIES`, and `IFF`; the editor is not an arbitrary-signature builder.
- Fuzzy support evaluates propositional equations and numerical sample grids;
  it is not a fuzzy rule/inference system and sampled results are not exact
  continuous proofs.
- Non-synthesis CPU-heavy commands use a blocking pool but do not stream
  progress or expose cancellation. Synthesis alone has a process-local
  poll/cancel protocol and supports one active job.
- Only the Windows NSIS target is configured here, and no code-signing settings
  are present in the repository.
- The native Windows Save/Open picker is used by the installed application.
  Phase 7 accepted its Save As, overwrite, Open/restore, and cancellation paths
  through direct user operation; CDP/WebView checks alone were not treated as
  proof of Common Item Dialog behavior. Malformed/future-schema selection was
  not repeated manually through that dialog and remains covered transactionally
  below the native-picker boundary.
- The interface uses semantic HTML, keyboard-reachable native controls, and a
  responsive minimum layout, but it has not undergone a production
  accessibility certification or a full installer/usability release audit.

These are explicit release or future-feature boundaries. None
changes the semantic authority:
every executable custom logic must pass the same core validation and becomes
an immutable `FiniteLogic` before any evaluator, query, comparison, or algebra
analysis consumes it.
