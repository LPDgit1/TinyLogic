# TinyLogic architecture

## Scope and invariants

Phase 7 preserves the Phase 2.1 Query boundary and Phase 3 execution strategies,
the presentation-neutral Laboratory, and the sibling desktop client while
adding versioned local persistence and a separate continuous fuzzy backend.
Syntax and compilation describe a formula; evaluators own truth values,
constants, connective meanings, and, for discrete logics, designation. Within
one prepared core operation, selecting a logic or execution backend never
changes or recompiles the AST or `CompiledFormula`. The desktop currently
prepares source independently for each command; cross-command caching remains
future work.

The semantic `tinylogic` crate uses stable Rust, no external crates, and no
`unsafe` code. The desktop wrapper has a separately locked Tauri/Svelte
dependency graph. Both are deterministic and local-only at runtime. Compact
symbol and truth-value IDs replace human-readable names in evaluation loops.

## Phase 7 lifecycle boundary

Destructive desktop actions are coordinated by the pure
`desktop/src/workspace-lifecycle.ts` reducer. It owns authoring dirty state,
pending New/Open/close intent, confirmation and file-operation phases,
monotonic operation tokens, and explicit exit intent. `App.svelte` performs I/O
effects but cannot bypass the same guard through a shortcut, button, native
close request, or stale asynchronous completion.

Successful exit crosses one narrow Tauri command to `AppHandle::exit(0)`. The
frontend does not recursively call `Window.close()` from a close-request
handler, and the removed `core:window:allow-close` permission is no longer in
the capability surface. Presentation-only navigation, mode, and inspection
changes may be serialized by explicit Save but do not independently trigger
the authoring data-loss guard.

These invariants remain architectural requirements:

- `CompiledFormula` is independent of the selected logic;
- all five connectives, including `Implies` and `Iff`, remain primitive
  structural instructions;
- finite semantics are validated data, not evaluator branches for particular
  built-ins;
- fuzzy semantics are equation-defined over checked degrees and do not reuse
  finite truth-value IDs, matrices, or designation;
- raw values and designated status remain distinct;
- the Boolean scalar, Boolean bit-parallel, finite scalar, fuzzy scalar, and
  corresponding recursive AST oracle paths remain independently
  cross-checkable implementations; and
- direct evaluation is checked but is not constrained by exhaustive-query
  budgets.

## Clients, queries, and semantic backends

```text
                         presentation clients
                   +-----------------------------+
                   | CLI | Tauri Desktop GUI     |
                   |     | Python/WASM if added  |
                   +--------------+--------------+
                                  |
                                  v
                   +-----------------------------+
                   | semantic service boundaries |
                   | discrete Query API          |
                   | fuzzy eval/trace/sample API |
                   +--------------+--------------+
                                  |
                         CompiledFormula
                                  |
        +-----------------+-----------------+-----------------+
        |                 |                 |                 |
        v                 v                 v                 v
 Boolean scalar   Boolean u64 blocks   finite scalar    fuzzy scalar /
  direct/table    valid/equivalent      evaluator       bounded grids
        \               /                  |                 |
         +---- Auto ---+          validated FiniteLogic  FuzzyFamily
```

The CLI is an argument-parsing and formatting adapter. It does not own a
second validity, equivalence, enumeration, witness-selection, or truth-table
implementation. The desktop is a sibling client of the Query and Laboratory
APIs: its Tauri adapter serializes typed DTOs and never parses terminal output
or reproduces semantic operations. Discrete exhaustive operations remain in
the Query API. Continuous fuzzy evaluation and bounded sampling use a sibling
API and do not manufacture a finite truth table or an exhaustive query.

## Front-end and compilation pipeline

```text
source text
    -> lexer (tokens with source positions)
    -> parser + symbol table
    -> AST using SymbolId and TruthConstant values
        |-> recursive Boolean AST oracle (tests)
        |-> recursive finite AST oracle (tests)
        |-> recursive fuzzy AST oracle with independent equations (tests)
        -> compiler / structurally hash-consed expression DAG
        -> one semantics-neutral CompiledFormula
```

`lexer` recognizes identifiers, logical constants, punctuation, and the five
operators while preserving source offsets. `parser` applies documented
precedence and associativity. Textual `true` and `false` become
`TruthConstant::True` and `TruthConstant::False`; the parser does not select a
backend, lower implication/equivalence, or simplify formulas.

Variable nodes contain dense `SymbolId` values. The symbol table interns names
on first appearance, which also fixes deterministic assignment order. Public
equivalence starts with `prepare_equivalence`, which parses both sources
against one symbol table and returns `PreparedEquivalence` plus its retained
`VariableLayout`. Evaluators still receive only dense slots; witness clients
receive the ordered names without reintroducing name lookups into hot loops.

The compiler shares literally identical subexpressions but performs no
semantic or commutative canonicalization. It emits instructions for constants,
variables, `Not`, `And`, `Or`, `Implies`, and `Iff`. `CompiledFormula` contains
only structural program data: instructions, output register, register count,
and variable count.

The current register invariant is one fresh destination register per emitted
instruction, so `register_count == instructions.len()`. This is an
implementation choice, not a permanent IR contract.

## Runtime finite-logic pipeline

The immutable execution path is:

```text
desktop EditableLogic (stable editor-side ValueKey identities)
    -> validation and dense reindexing
FiniteLogicDefinition
    -> FiniteLogic::try_new
validated immutable FiniteLogic
    -> finite evaluator
    -> Query API
    -> CLI / desktop GUI and other clients
```

`TruthValueId(u8)` is a dense positional runtime index for an ordered domain of
1 to 256 values. `FiniteLogicDefinition` supplies a stable logic ID and name,
ordered value names, designated IDs, mappings for syntactic `false` and `true`,
and complete `Not`, `And`, `Or`, `Implies`, and `Iff` tables.

`FiniteLogic::try_new` validates all metadata, domain sizes, names,
designation, constant mappings, table sizes, and table results. After
validation, unary lookup is contiguous `table[value]`; binary tables are
row-major `table[left * value_count + right]`. Every primitive instruction
uses its own table. No logic-name branch and no name lookup occurs in the
instruction loop.

The desktop editable model is intentionally not part of the runtime kernel.
Its truth values use stable `ValueKey(u64)` identities so visual reordering
cannot silently alter semantics. Validation/compilation resolves those keys
and produces fresh dense `TruthValueId`s for an immutable `FiniteLogic`.
Versioned workspace and portable-logic persistence retain stable keys and the
monotonic next-key counter, so identity survives a save/load round trip rather
than only one application session.

## Semantic inspection and validation boundary

`FiniteLogic` is the structured inspection boundary for all presentation
clients. It directly exposes:

- `id()` and `name()`;
- `value_count()`, `value_names()`, `value_name()`, and `value_by_name()`;
- `designated_values()` and `is_designated()`;
- `false_value()` and `true_value()`; and
- `not_table()`, `and_table()`, `or_table()`, `implies_table()`, and
  `iff_table()`.

`UnaryTable::entries()`/`get()` and `BinaryTable::entries()`/`get()` expose
validated values without requiring a client to know or duplicate the internal
dense layout. `inspect-logic` formats these same runtime objects; the desktop
adapter calls the accessors instead of scraping that command's text.

Definition errors remain semantic data. `TruthTableOperator` identifies the
primitive matrix and `TruthTableCellLocation` identifies the flat index plus
the unary row or binary row/column. `FiniteLogicError::TableLength` includes
the operator, while `TableResultOutOfRange` includes the operator and exact
cell location. A CLI can render the diagnostic. The Matrix Editor highlights a
draft cell only when its structural validation supplies an `editorKey`
coordinate; a later dense `FiniteLogicError` remains explicitly labeled
`denseIndex` and is not guessed back into editor-key space. Those coordinate
spaces are never silently interchanged.

## Laboratory and desktop adapter

`tinylogic::laboratory` sits above parsing, compilation, finite semantics, and
queries while remaining presentation-neutral. It prepares a formula once and
returns canonical text, formula metrics, deterministic AST/DAG graph models,
finite-algebra property results with concrete certificates, cross-logic
statistics, and bounded separating-formula outcomes. It does not depend on
Tauri, Svelte, JSON, terminal formatting, or editor state.

`desktop/src-tauri` is the stateful presentation adapter. Its registered Tauri
commands expose typed camel-case DTOs for Query, Laboratory, fuzzy,
persistence, export, and editable-logic operations. Potentially expensive
validity/equivalence, comparison, algebra analysis, table-page construction,
separator, synthesis, and fuzzy-grid calls run outside the WebView event loop.
Errors cross the bridge as structured data. The Svelte client owns view state,
debouncing, selection, paging, and witness navigation; semantic values and
sample grids are computed in Rust.

Truth-table display is range-virtualized at the data boundary: a request names
an exact start and limit and the adapter allocates only the returned page. The
current UI renders fixed 100-row pages rather than a windowed DOM. This paging
does not weaken universal semantics: a VALID/EQUIVALENT result has examined the
complete checked assignment space, while a failing result stops at the first
deterministic witness. For 10 Boolean variables, the final display range
`[1000, 1024)` contains 24 rows; a successful validity query examines all 1,024
rows, independently of how many pages the UI displays.

## Phase 5 semantic navigation and structural comparison

Unicode and limited LaTeX forms terminate at the lexer: they produce the same
existing tokens and AST operations as ASCII. Canonical rendering therefore
remains a Rust-owned stable ASCII operation. NAND/NOR/XOR/XNOR likewise expand
to ordinary `Expr` trees before compilation and do not extend the IR or finite
signature.

Evaluation traces instrument the existing scalar instruction executors. The
ordinary and trace entry points share instruction semantics; trace mode merely
records inputs, output, labels, and finite table coordinates. It is not a
parallel interpreter. For an active custom runtime, the desktop maps a dense
coordinate through the immutable active revision's captured editor keys.

`laboratory::diff` refuses positional comparison without value-alignment
evidence. Shared stable identity, explicit bijection, certified isomorphism, or
a defined known correspondence can authorize cell alignment. Equal numeric
IDs from unrelated domains never become an implicit semantic claim.

## Phase 6 continuous fuzzy boundary

Fuzzy semantics reuse the ordinary syntax and compiled structural program but
remain a separate backend from generic finite semantics. `FuzzyFamily` owns
the equations for all five primitive connectives over `[0,1]`; false and true
map to `0` and `1`. External degrees must be finite and in the closed unit
interval. They are rejected, never clamped. Exact family IDs and equations are
documented in `FUZZY.md`.

The production executor runs the compiled instruction stream with contiguous
`f64` registers. Repeated callers can supply scratch storage, and bounded batch
evaluation accepts contiguous row-major assignments. The independent
`fuzzy_reference` oracle recursively interprets the AST and contains its own
primitive equations rather than calling `FuzzyFamily::apply_*`. Sharing the
family enum and input validation does not share the equation implementation;
a primitive-equation defect in the compiled path can therefore be exposed by
cross-check tests.

`FuzzySampleGrid` samples one or two axes, includes both endpoints, and reuses
assignment and register buffers. Resolution is restricted to `2..=201` per
axis, so one grid contains at most 40,401 points. The general contiguous batch
API also limits a request to 40,401 assignments and 1,000,000 scalar inputs.
The desktop fuzzy adapter accepts up to four family IDs with one formula and
grid request, performs the bounded Rust work, and returns all grids in one
Tauri command round trip. This avoids one bridge call per point; it does not
make the finite grid exhaustive over a continuous domain.

Fuzzy results are degrees, not designated/undesignated values. The backend
defines no implicit threshold and exposes no fuzzy validity or equivalence
claim. Curves, heatmaps, CSV rows, and reported extrema are explicitly sampled
numerical evidence, never proofs over `[0,1]^n`.

## Synthesis boundary and desktop worker

The runtime model remains total:

```text
EditableLogic (partial stable-key GUI state)
    -> PartialFiniteLogic (bounded synthesis input)
    -> SynthesisSession (stateful core DFS)
    -> FiniteLogicDefinition
    -> FiniteLogic::try_new
    -> ordinary analyzer/query certification
    -> EditableLogic candidate draft
    -> explicit normal activation
```

`laboratory::synthesis` owns partial cells, constraints, estimates,
propagation, pruning, stepping, work accounts, and candidates. It depends only
on existing core structures. Exact isomorphism/canonicalization are independent
Laboratory services and are limited to five values. Search storage and every
work dimension have conservative limits; exhaustion is data, not
non-existence.

The desktop keeps the ordinary session mutex and synthesis job mutex separate.
Starting a job captures the core problem/editor template, releases session
state, and moves the resumable session to one native worker. The worker
publishes bounded snapshots and checks an atomic cancellation flag between
steps. Polling never owns the core session, and the WebView never executes the
search. Candidate import changes only the draft revision; active custom
semantics are replaced only by the ordinary explicit Apply boundary.

## Persistence and derived-state boundary

The desktop owns two versioned local JSON formats. A `.tinylogic` schema-v1
workspace stores reproducible authoring state: primary and comparison
formulas, selected semantics, named assignments, compact UI orientation,
synthesis request settings, pinned candidates, fuzzy family/assignments/grid
configuration, the exact stable-key Matrix Editor draft and revision, its base,
and an independently captured active custom logic when one is applied. A
`.tinylogic-logic` schema-v1 file stores one portable stable-key editor model.
Workspace and portable-logic reads are bounded to 16 MiB and 4 MiB
respectively.

Query results, algebra analyses, traces, rendered graph models, truth-table
pages, fuzzy sample arrays, validation summaries, focus/hover/popover state,
and running synthesis workers are derived or transient and are not serialized.
They are recomputed from the saved authoring inputs after load. Pinned
synthesis candidates are authoring artifacts and are persisted; an active
search job is not. This boundary prevents stale computed evidence from being
presented as if it had been reproduced in the restored environment.

Loading parses and validates a complete candidate document, reconstructs the
editable and active runtimes, and only then replaces session state. Saving
uses a flushed sibling temporary file followed by replacement. Portable logic
import changes the draft but does not silently replace active custom semantics;
Apply remains a separate explicit action. Editor undo/redo restores only a
validated draft snapshot and likewise preserves the active runtime.

## Discrete scalar evaluators

The Boolean backend maps `TruthConstant` to Rust `bool` and implements each
classical connective directly. The finite backend takes the same
`CompiledFormula`, a `FiniteLogic`, and a contiguous `TruthValueId` assignment.
Its public entry points validate assignment length, every value ID, and scratch
capacity before execution.

Both scalar backends support caller-owned register scratch so repeated
instruction execution allocates nothing. The finite query engine additionally
uses a crate-visible, safe trusted-assignment path after `AssignmentSpace` has
generated the correct assignment width/domain and the query has allocated
sufficient scratch. The trusted entry point is not public, contains no
`unsafe`, and is cross-checked against the checked public evaluator. Phase 3
measured checked and trusted K3 execution at the same 26 ns median in the final
local run, so no broader validation bypass was added.

`finite_reference` directly interprets the AST and remains independent from
compilation and the query path. It is a correctness oracle, not a presentation
or production enumeration route.

## Bit-parallel Boolean execution

`evaluator::bitparallel` executes the existing `CompiledFormula` with one
`u64` per variable/register and up to 64 valuations per word. Lane zero is the
earliest row in a block. Classical operations are backend-local word
operations: constants map to zero/all ones, and `Not`, `And`, `Or`, `Implies`,
and `Iff` execute directly as `!a`, `a & b`, `a | b`, `!a | b`, and
`!(a ^ b)`. Primitive `Implies`/`Iff` IR instructions are not rewritten.

`fill_variable_words` is separate from instruction execution so both costs can
be measured. It generates deterministic run patterns for each
most-significant-first variable. Register and variable-word vectors are
allocated once per query and reused across blocks. Intermediate words are not
masked: bitwise operations cannot move an inactive bit into an active lane.
Only interpreted result/difference words receive the active mask; the 64-lane
mask case is handled without shifting by 64.

Validity inspects `(!result_word) & active_mask`; equivalence inspects
`(left_word ^ right_word) & active_mask`. `trailing_zeros` selects the earliest
lane, and `AssignmentSpace::fill_assignment` reconstructs only that global row.
Structured witnesses therefore remain exactly identical to scalar results.

`BooleanBackend::{Scalar, BitParallel, Auto}` is separate from `QueryPolicy`.
Auto checks rows 0 and 1 scalarly and, if neither is a witness, starts blocks at
row 2. The two-row prefix is the measured compromise between full-scan gains
and scalar-fast early exits. Direct evaluation and truth-table cursors remain
scalar; explicit backend selection exists for tests and benchmarks.

## Assignment spaces and deterministic enumeration

`AssignmentSpace::new(value_count, variable_count)` validates that the base is
representable and computes `value_count ^ variable_count` with checked
arithmetic exactly once. It stores the base, width, and row count. A zero-width
space contains its single empty assignment.

`fill_assignment(row, &mut assignment)` decodes a row into caller-owned
storage, performs no allocation, and does not recompute the power. Rows are
base-k numbers from zero upward with the first variable as the most significant
digit and the last variable changing fastest. Query cursors reuse one
assignment buffer and one evaluator register buffer, preserving stable row
numbers and first-witness selection.

Random-access decoding remains the initialization path for an arbitrary query
or page start. A crate-internal `AssignmentOdometer` then increments compact
digits in place for sequential rows, with no per-row allocation or division.
The benchmark pilot measured about 1.99x faster base-2 generation and 1.69x
faster base-3 generation, so validity, equivalence, and both table cursors use
it. A high-offset page still decodes its start directly and never traverses
`0..start`.

## Public Query API

`tinylogic::query` owns exhaustive-query planning and presentation-neutral
semantic operations. Boolean and finite submodules expose validity,
equivalence, and truth-table cursors while sharing:

- `ValidityResult<V>`: `Valid` or `Invalid { assignment, result }`;
- `EquivalenceResult<V>`: `Equivalent` or
  `Different { assignment, left, right }`;
- `TruthTableRow<'a, V>` with `row_index`, a borrowed assignment, and the raw
  result;
- `PreparedEquivalence` and `VariableLayout`, constructed from two sources by
  `prepare_equivalence` using one shared symbol namespace;
- `BooleanBackend` for execution strategy, independently of resource policy;
- `QueryError` for assignment-space, budget, range, buffer-allocation,
  shared-width, and scalar/bit-parallel evaluator failures; and
- `QueryPolicy`, which keeps exhaustive, page, and display limits independent.

Public equivalence accepts only the prepared pair. Equal raw
`CompiledFormula::variable_count` values cannot establish variable identity;
the lower slot-aligned helper is crate-private and reached after shared-layout
preparation. Human-readable names are retained in `VariableLayout`, outside
all evaluator instruction loops.

Validity means every result is designated. For Boolean queries the designated
value is `true`; finite queries call `FiniteLogic::is_designated`. Equivalence
always compares exact raw results, even if two distinct finite values are both
designated. Both operations stop at and return the first separating row in the
deterministic assignment order.

Truth-table cursors own reusable buffers but return one structured row at a
time with a borrowed assignment. They can address a bounded row range directly
instead of allocating or evaluating all preceding rows. The desktop uses this
for current 100-row pagination, including direct high offsets; future work may
add windowed DOM virtualization. Clients that retain a row copy only the data
they need.

The cursor-oriented design also avoids forcing cancellation or
incremental-display clients through an eagerly materialized million-row
result. The desktop offloads long calls to a blocking pool; cancellation and
streamed progress remain future work.

## Compute and display policy

`QueryPolicy` provides three deliberately separate defaults:

- `DEFAULT_MAX_EXHAUSTIVE_ROWS = 1,048,576` bounds complete validity and
  equivalence scans;
- `DEFAULT_MAX_TABLE_PAGE_ROWS = 1,048,576` bounds one truth-table cursor/page
  request without rejecting a larger representable complete table; and
- `DEFAULT_MAX_DISPLAY_ROWS = 1,000` selects the initial presentation page.

The exhaustive guard applies to checked `k^n`, not a universal variable count.
Table construction checks representability and the requested page length, not
the complete row count against the exhaustive budget. The CLI's `--limit N`
selects how many rows it formats and never promises one impossible full render;
library clients can request another direct half-open page. Direct `eval`
bypasses query planning and remains unaffected by all three limits.

## Allocation and ownership

Parsing builds tokens, AST nodes, and symbol strings; compilation builds the
instruction program and structural-sharing map. Repeated query evaluation
allocates assignment and register buffers once per cursor/query and reuses
them for every row or block. Bit-parallel queries likewise allocate one
variable-word vector and one register-word vector per program, not per block.
Truth-table rows borrow the cursor assignment buffer rather than cloning a
complete table. Structured validity and equivalence failures own only the
first witness assignment so they remain practical for GUI, Python, or other
future clients without complex public lifetimes. Query-owned buffer reservation
is fallible and reports structured `QueryError::BufferAllocation` metadata,
including for a one-valued space whose tiny row count could otherwise hide an
impossible assignment width.

## Benchmark architecture and measured selection

The optional `benchmarks` Cargo feature exposes a dependency-free harness; it
is excluded from normal runtime builds. `cargo bench --locked --offline
--features benchmarks --bench phase3` performs warm-up, adaptive batching, and
11 repeated release samples using `Instant`, `black_box`, and result checksums.
Parsing/compilation occur outside evaluator timings. Immutable BEFORE, pilot,
and AFTER snapshots live under `benchmarks/results`; methodology, variance,
ratios, and limitations are in `BENCHMARKS.md`.

On the recorded i7-13620H environment, full 10-variable validity measured
89,421 ns scalar versus 4,004 ns bit-parallel; full equivalence measured
133,732 ns versus 4,330 ns. Row-0/row-1 witnesses favored scalar setup. Auto's
two-row prefix measured 4,373 ns and 4,699 ns for the full cases while retaining
152 ns and 334 ns early exits. These are machine-specific measurements, not
portable architectural speed guarantees.

Phase 6 adds the separate `phase6_fuzzy` harness for allocating scalar,
caller-scratch scalar, contiguous batch, and default 1D/2D grid paths. On the
same recorded host, its final medians were 41, 17, 16, 14, and 15 ns per
evaluation/row respectively. The methodology and full min/max table are in
`PHASE6_BENCHMARKS.md`. These local microbenchmarks motivate reusable buffers
and bounded native sampling; they do not imply portable speed or mathematical
coverage of the continuous domain. The Phase 3 and Phase 5 timed engines were
unchanged, so their historical suites were not rerun for the focused Phase 6
report.

## Testing strategy

Tests protect parser/compiler neutrality, primitive instructions, structural
sharing, exact built-in matrices, malformed definitions, designation,
deterministic assignment order, overflow and budget handling, structured query
results, cursor ranges, CLI/query agreement, explicit display truncation, and
legacy Boolean compatibility. The finite compiled evaluator is exhaustively
compared with the independent AST oracle, and the internal trusted query path
is compared with checked finite evaluation over deterministic valuations.

Bit-parallel tests cover every primitive word operation; masks with 1, 2, 31,
32, 63, and 64 lanes; zero-variable constants; partial blocks; and witnesses at
rows 31/32, 63/64, and 127/128. Seeded formulas at widths 0, 1, 2, 3, 4, 5, 6,
7, 8, and 10 compare every active lane and complete Scalar, BitParallel, and
Auto structured query results.

Phase 4 tests additionally cover canonical rendering and graph determinism,
every algebra-law witness branch, cross-logic distributions, separator order
and hard caps, editor-key preservation through reorder/remove/rename, exact
matrix-error coordinates, DTO serialization, final-page ranges, custom-runtime
activation, and frontend state helpers. A backend integration smoke test
clones K3, renames and reorders a value, changes a stable-key matrix cell,
compiles the custom logic, observes the expected failed law, and evaluates a
formula under the activated runtime.

Phase 6 tests cross-check compiled fuzzy execution against the recursive AST
oracle for every family, boundary/interior degrees, constants, formulas, and
malformed inputs. They cover pre-mutation validation, batch budgets, endpoint
and row-major grid coordinates, default and maximum resolutions, trace values,
and one-roundtrip multi-family desktop DTOs. Persistence tests cover exact
stable-key round trips, independent active/draft restoration, transactional
failure, schema and size rejection, fuzzy authoring reproduction, portable
logic behavior, bounded exports, and exclusion of derived runtime state.

The routine verification gate is:

```text
cargo fmt --check
cargo check --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
cargo build --release --locked --offline
```

## Deferred extension boundaries

Workspace and portable custom-logic persistence now use explicit schema-v1
formats. Migration for a future schema version remains deferred; a document
declaring a newer unsupported version is rejected rather than guessed or
partially loaded.

FOUR also remains deferred. Belnap-Dunn FOUR/FDE does not uniquely determine
all five TinyLogic connectives, particularly implication and biconditional. A
future complete expansion must use a stable ID that identifies and documents
the exact convention instead of a misleading bare `four` name.

Generic finite bit-slicing is documented in `FINITE_BIT_SLICING.md` but remains
deferred; no production circuit synthesizer was added. Python/WASM clients,
optional solver research, formal continuous fuzzy decision procedures, and
broader desktop polish remain future work. Phase 6 fuzzy grids are deliberately
numerical samples, not a substitute for such a decision procedure.

Phase 5 supports NAND/NOR/XOR/XNOR only as displayed derived formulas. A future
**Extensible Logical Signatures / Primitive Custom Operators** milestone must
coordinate operator name/symbol/arity/precedence, lexer/parser, AST, structural
DAG, IR, logic signature, evaluator dispatch, finite tables, Matrix Editor,
Laboratory, synthesis, and persistence. The current fixed evaluator is not
prematurely generalized for that future work.
