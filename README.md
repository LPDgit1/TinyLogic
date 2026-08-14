# TinyLogic

TinyLogic is a local-first computational laboratory for classical, finite,
and fuzzy truth-functional propositional logic. It parses and compiles a
formula once, then interprets the same semantics-neutral instruction program
with a Boolean, finite, or continuous fuzzy evaluator. The dependency-free
Rust core remains the semantic authority for the CLI, the desktop application,
and other library clients.

The finite layer provides classical logic, strong Kleene K3, Priest's Logic of
Paradox LP, and Łukasiewicz L3; structured Query and Laboratory APIs provide
deterministic witnesses, range-addressable truth tables, formula inspection,
finite-algebra analysis, Logic Diff, separator search, and bounded finite-table
synthesis. Phase 6 adds a separate checked-`f64` fuzzy backend with four
explicit families, reusable scalar and batch execution, equation traces, and
bounded one- and two-dimensional sampling.

The `desktop/` sibling is a local Tauri 2 + Svelte 5 application. Phase 7
hardens its shutdown, dirty-state, file-operation, installer, evidence, and
packaging boundaries without changing the semantic engine. Its Phase 6
interface groups Workbench, analysis, construction, and Fuzzy Lab workflows;
adds optional Quick Start and contextual help; preserves Matrix Editor undo and
redo; and supports versioned `.tinylogic` workspaces plus Markdown, truth-table
CSV, fuzzy-sample CSV, and portable `.tinylogic-logic` export. Active custom
semantics and a newer unapplied draft remain distinct across save and reload.
See [DESKTOP.md](DESKTOP.md), [SYNTHESIS.md](SYNTHESIS.md),
[FUZZY.md](FUZZY.md), and [PHASE7_REPORT.md](PHASE7_REPORT.md).

TinyLogic is intentionally not a proof assistant, Prolog system, SMT solver,
or general symbolic-mathematics framework.

## Features

- variables such as `p`, `q`, `foo`, and `proposition_17`;
- constants `true` and `false`;
- negation `!`, conjunction `&`, disjunction `|`, implication `->`, and
  equivalence `<->`;
- syntactic Unicode aliases `¬ ∧ ∨ → ↔ ⊤ ⊥` and the exact documented
  LaTeX-style control words, all normalized by Rust to canonical ASCII;
- visible NAND/NOR/XOR/XNOR formula macros expanded only into the fixed five
  primitive operations;
- parenthesized expressions;
- scalar compiled-IR evaluation under Boolean, finite, or checked fuzzy
  semantics, plus safe bit-parallel Boolean blocks for exhaustive queries;
- lazy structured truth-table rows, validity checks, raw-value
  semantic-equivalence checks, and concrete deterministic counterexamples;
- compact finite truth-value IDs, validated dense connective tables, and a
  designation set independent from raw values;
- a public Query API with structured outcomes and range-addressable table
  cursors for CLI, GUI, and other clients;
- deterministic checked base-k assignment spaces with random-access decoding
  and allocation-free sequential increment after a page/query start;
- independent exhaustive-query, truth-table page, and default-display policies;
- an `inspect-logic` command that prints the actual runtime values,
  designation, constants, and connective tables for a built-in logic;
- a deterministic Laboratory API for canonical rendering, AST/DAG graphs,
  exhaustive algebra analysis, evaluation traces, mapped Logic Diff, exact
  small-domain isomorphism, bounded separator search, and constrained finite
  synthesis;
- four precisely named fuzzy families, an independent recursive AST oracle,
  contiguous bounded batch evaluation, and bounded `FuzzySampleGrid` slices;
- versioned local workspace and portable-logic files with stable Matrix Editor
  identities, separate active/draft revisions, synthesis configuration and
  pinned candidates, and reproducible fuzzy authoring state;
- bounded local Markdown and CSV exporters, including streaming truth-table
  rows and explicitly sampled fuzzy data; and
- a grouped Windows desktop interface whose Rust adapter returns typed
  structured data rather than parsing CLI text or reimplementing semantics in
  TypeScript.

Variable names are case-sensitive. `true` and `false` are reserved constants.
Variables are ordered deterministically by first appearance. For
`equivalent`, variables first seen in the first formula precede new variables
first seen in the second.

The parser, AST, compiler, and `CompiledFormula` do not contain a chosen
semantics. `true` and `false` become `TruthConstant::True` and
`TruthConstant::False`, and all five connectives remain independent structural
IR operations. Each evaluator supplies the meanings of the constants and
connectives.

## Desktop workflow

The wide-window navigation rail groups the eight areas as follows; narrower
windows use one compact grouped selector without horizontal navigation
scrolling:

- **EXPLORE:** Workbench, Truth Table, Structure;
- **ANALYZE:** Compare, Logic Lab;
- **BUILD:** Matrix Editor, Synthesis;
- **FUZZY:** Fuzzy Lab.

Workbench owns the full formula editor. Other areas retain orientation through
a compact formula/semantics context strip with an Edit action. The first-run
screen offers Paste a formula, Try an example, and the optional four-step Quick
Start. The tutorial can be skipped before or during any step, disabled for
automatic presentation, and reopened from contextual Help. Help also provides
section-specific explanations, a compact glossary, and the Normal/Advanced
distinction. Shared modal behavior moves focus inside, traps Tab, closes with
Escape where appropriate, and restores focus to the invoker.

File actions distinguish **Save workspace** from **Export** and from **Apply
custom logic**. Save preserves both an applied custom revision and any newer
unapplied Matrix Editor draft; Apply changes runtime semantics but does not
save. New, Open, and window close show Save/Discard/Cancel when the workspace
is dirty. Matrix draft history is separately bounded to 100 undo snapshots.
The guided synthesis flow selects a target/preset, exposes its explicit
constraints, checks the search size, runs the bounded search, and inspects
results. A candidate may be added as an unapplied draft or pinned into the
workspace (up to 64 pinned candidates).

Desktop keyboard shortcuts are:

| Shortcut | Action |
| --- | --- |
| `Ctrl+K` | Open the command palette |
| `Ctrl+N` | New workspace, with an unsaved-work guard |
| `Ctrl+O` | Open a workspace, with an unsaved-work guard |
| `Ctrl+S` | Save; an untitled workspace prompts for a path |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+Z` | Undo a Matrix Editor draft mutation when focus is not in a text field |
| `Ctrl+Y` or `Ctrl+Shift+Z` | Redo a Matrix Editor draft mutation |
| `F1` | Open contextual Help |
| `Escape` | Close the active modal/palette when permitted |

On platforms where it is conventional, the application also accepts the
Command modifier in place of Ctrl for these global combinations.

## Grammar and precedence

From highest to lowest precedence:

| Operator | Meaning | Associativity |
| --- | --- | --- |
| `!` | negation | prefix |
| `&` | conjunction | left |
| `\|` | disjunction | left |
| `->` | implication | right |
| `<->` | equivalence | left |

Thus `!p & q -> r` means `((!p) & q) -> r`, and `p -> q -> r`
means `p -> (q -> r)`. Parentheses are recommended whenever grouping matters
to a reader.

Unicode symbols are lexical aliases for the corresponding rows above.
TinyLogic also recognizes exactly `\neg`, `\lnot`, `\land`, `\wedge`, `\lor`,
`\vee`, `\to`, `\rightarrow`, `\leftrightarrow`, `\top`, and `\bot`; it is not
a general LaTeX parser. Canonical rendering remains fully parenthesized ASCII,
so `(p → q) ∧ ¬q` is interpreted as `((p -> q) & (!q))`.

The desktop palette's derived operations have these exact, visible
definitions:

| Macro | Primitive expansion |
| --- | --- |
| NAND(a,b) | `!(a & b)` |
| NOR(a,b) | `!(a \| b)` |
| XOR(a,b) | `!(a <-> b)` |
| XNOR(a,b) | `a <-> b` |

They do not add instructions or independently editable matrices. Under a
many-valued logic, the displayed expansion is the definition TinyLogic uses.

## Build locally

### Core library and CLI

Install a stable Rust toolchain, open a terminal in the repository directory,
and run:

```text
cargo test
cargo build --release
```

On Windows, the resulting executable is:

```text
target\release\tinylogic.exe
```

TinyLogic has no third-party crate dependencies and performs no network,
cloud, telemetry, or database access. After the Rust toolchain and source are
available locally, building and using it works offline.

During development, substitute `cargo run --` for the executable name in the
examples below. Quote formulas so that the shell does not interpret logic
operators.

### Desktop application

The desktop build requires Rust 1.88 or newer, Node.js 24 or newer, pnpm
11.7.0, and the Windows WebView2/Tauri build prerequisites. From `desktop/`:

```text
pnpm install --frozen-lockfile
pnpm check
pnpm test
pnpm tauri dev
pnpm tauri build
```

The application performs no runtime network access. The first dependency
installation normally needs registry access unless the Cargo and pnpm caches
are already populated; locked offline reproduction is documented in
[DESKTOP.md](DESKTOP.md).

## CLI

### Default Boolean interface

Omitting `--logic` preserves the original Boolean syntax and semantic result
format. The only presentation exception is explicit truncation for truth
tables above the new 1,000-row display default:

```text
tinylogic eval "p & !q" p=true q=false
```

```text
true
```

Boolean assignments accept `true`, `false`, `1`, or `0`. Truth-table rows use
`0` and `1`. Every variable must be assigned exactly once; unknown, duplicate,
missing, or malformed assignments are errors.

```text
tinylogic table "(p -> q) & p"
tinylogic valid "(p & (p -> q)) -> q"
tinylogic equivalent "p -> q" "!p | q"
```

These print the same Phase 1 results, including deterministic witnesses for
`NOT VALID` and `NOT EQUIVALENT`.

### Select finite semantics

Supply one of the lowercase built-in IDs `classical`, `k3`, `lp`, or `l3`:

```text
tinylogic eval "p & !q" --logic k3 p=T q=U
```

```text
U
```

The `--logic LOGIC` pair is accepted anywhere after the command. Logic IDs and
truth-value names are exact and case-sensitive: K3 uses `F/U/T`, LP uses
`F/B/T`, and L3 uses `F/M/T`. Under an explicitly selected logic, Boolean
spellings such as `true` are not aliases for `T`.

Finite truth tables display names rather than numeric IDs:

```text
tinylogic table "p -> p" --logic l3
```

```text
p | result
F | T
M | T
T | T
```

Truth-table presentation is deliberately bounded. `table` displays at most
1,000 rows by default. For example, a seven-variable K3 table has 2,187 rows:

```text
tinylogic table "p | q | r | s | t | u | v" --logic k3
```

After the first 1,000 rows, TinyLogic appends:

```text
Showing first 1000 of 2187 rows.
Use --limit 2187 to show all rows.
```

Use a positive `--limit ROWS` to request another bound. `--limit` changes only
terminal display; it does not raise the independent exhaustive compute budget.

Validity means that the result is designated on every row. A finite
counterexample reports its named raw result and designation status:

```text
tinylogic valid "p | !p" --logic k3
```

```text
NOT VALID

Counterexample:
p = U

Result: U
Designated: no
```

Equivalence is deliberately stricter than equal designation: two formulas
are equivalent only when they return the same raw truth value on every row.
For example, LP's `B` and `T` are both designated but remain distinct:

```text
tinylogic equivalent "p | !p" true --logic lp
```

The first separating row is `p = B`, where the left formula returns `B` and
the right formula returns `T`.

### Inspect a built-in

```text
tinylogic inspect-logic k3
```

The report is rendered from the validated runtime `FiniteLogic`; it includes
value IDs and names, designated values, the interpretations of `false` and
`true`, and the complete `NOT`, `AND`, `OR`, `IMPLIES`, and `IFF` tables.

## Rust Query API

The CLI is a thin presentation adapter over `tinylogic::query`. Library
clients use the same operations directly:

- `query::boolean::{valid, equivalent, truth_table, truth_table_range}` for
  the Boolean backend;
- `query::boolean::{valid_with_backend, equivalent_with_backend,
  BooleanBackend}` for explicit Scalar, BitParallel, or Auto execution;
- `query::finite::{valid, equivalent, truth_table, truth_table_range}` for any
  validated `FiniteLogic`;
- `ValidityResult<V>` with either `Valid` or an owned
  `Invalid { assignment, result }` witness;
- `EquivalenceResult<V>` with either `Equivalent` or an owned
  `Different { assignment, left, right }` separating valuation; and
- `TruthTableRow<'a, V>` with a stable `row_index`, borrowed assignment, and
  raw result; and
- `prepare_equivalence(left_source, right_source)`, which parses and compiles
  both formulas against one retained `VariableLayout`.

Public equivalence accepts `PreparedEquivalence`, not two unrelated compiled
programs. This prevents independently compiled `p` and `q` from both occupying
slot zero and being reported as equivalent accidentally. `CompiledFormula`
remains compact and name-free in evaluator loops; source names live only in
the preparation/layout boundary used for witnesses and clients.

`BooleanTruthTableCursor` and `FiniteTruthTableCursor` evaluate lazily through
`next_row()`. They expose the complete `total_rows()`, selected half-open
`selected_range()`, `remaining_rows()`, and `is_truncated()`. The corresponding
`truth_table_range` functions can jump directly to a page such as
`10_000..10_100`; they do not build or traverse a complete table first.
Assignments and evaluator register scratch are reused between rows.

`QueryPolicy` separates `max_exhaustive_rows`, `max_table_page_rows`, and
`default_display_rows`. Their defaults are 1,048,576, 1,048,576, and 1,000.
A large representable table may therefore serve a bounded page even when
validity/equivalence correctly reject a complete scan. Query results contain
semantic values only, never terminal-formatted messages, so the desktop GUI
renders the same witnesses, pages, and raw/designated distinction without
duplicating logic from the CLI.

The same structured inspection boundary exposes `FiniteLogic` IDs/names,
ordered value names and compact IDs, designated flags, `false`/`true`
mappings, and exact unary/binary tables. Structured definition errors identify
the operator and offending cell coordinates, allowing the Matrix Editor to
highlight an invalid cell directly.

## Exact built-in semantics

In every binary table below, `a` is the row input and `b` the column input.
The compact ID is the value's position in the listed order, starting at zero.
For every built-in, `<->` is defined by the selected logic's own operations as
`(a -> b) & (b -> a)`; it is stored as its own dense runtime table.

### Classical (`classical`)

Values and IDs are `F=0, T=1`; only `T` is designated. The constants map
`false -> F` and `true -> T`.

| a | NOT a |
| --- | --- |
| F | T |
| T | F |

| a | b | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| F | F | F | F | T | T |
| F | T | F | T | T | F |
| T | F | F | T | F | F |
| T | T | T | T | T | T |

### Strong Kleene K3 (`k3`)

Values and IDs are `F=0, U=1, T=2`; only `T` is designated. `U` means
undetermined. `AND` and `OR` are minimum and maximum in the displayed order,
negation reverses it, and implication is the material definition
`(!a) | b`. Constants map to `F` and `T`.

| a | NOT a |
| --- | --- |
| F | T |
| U | U |
| T | F |

| a | b | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| F | F | F | F | T | T |
| F | U | F | U | T | U |
| F | T | F | T | T | F |
| U | F | F | U | U | U |
| U | U | U | U | U | U |
| U | T | U | T | T | U |
| T | F | F | T | F | F |
| T | U | U | T | U | U |
| T | T | T | T | T | T |

### Logic of Paradox LP (`lp`)

Values and IDs are `F=0, B=1, T=2`; both `B` and `T` are designated. `B`
means both true and false. TinyLogic's LP uses the same strong-Kleene truth
functions as K3. In particular, this documented material-conditional variant
uses exactly `A -> B = !A OR B`; designation and the interpretation of the
middle value differ. Constants map to `F` and `T`.

This material conditional does **not** validate unrestricted modus ponens in
LP. For example, when `p=B` and `q=F`, both `p` and `p -> q` have the
designated value `B`, while `q` is not designated. TinyLogic keeps the stated
table rather than substituting a different LP conditional to obtain modus
ponens.

| a | NOT a |
| --- | --- |
| F | T |
| B | B |
| T | F |

| a | b | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| F | F | F | F | T | T |
| F | B | F | B | T | B |
| F | T | F | T | T | F |
| B | F | F | B | B | B |
| B | B | B | B | B | B |
| B | T | B | T | T | B |
| T | F | F | T | F | F |
| T | B | B | T | B | B |
| T | T | T | T | T | T |

### Łukasiewicz L3 (`l3`)

Values and IDs are `F=0, M=1, T=2`; only `T` is designated. `M` is the
middle value. When `F/M/T` are read as `0, 1/2, 1`, the exact operations are:

```text
NOT a  = 1 - a
a AND b = min(a, b)
a OR b  = max(a, b)
a -> b  = min(1, 1 - a + b)
```

Constants map to `F` and `T`. Implication remains its own dense primitive
runtime table; the evaluator does not derive the `Implies` instruction from
other connectives.

| a | NOT a |
| --- | --- |
| F | T |
| M | M |
| T | F |

| a | b | AND | OR | IMPLIES | IFF |
| --- | --- | --- | --- | --- | --- |
| F | F | F | F | T | T |
| F | M | F | M | T | M |
| F | T | F | T | T | F |
| M | F | F | M | M | M |
| M | M | M | M | T | T |
| M | T | M | T | T | M |
| T | F | F | T | F | F |
| T | M | M | T | M | M |
| T | T | T | T | T | T |

The conventions are explicit because a logic's name alone does not always
determine every connective. For background on these three-valued matrices,
see Graham Priest's [*An Introduction to Non-Classical Logic* excerpt](https://users.fmi.uni-jena.de/~mundhenk/Webseite/FDE/PriestAuszug.pdf).

## Exact fuzzy semantics

Fuzzy evaluation is a separate `f64` backend over the closed interval
`[0,1]`; it does not represent degrees as finite `TruthValueId`s and does not
make `CompiledFormula` generic. Externally supplied degrees must be finite and
inside `[0,1]`. Invalid values are rejected, never silently clamped. For every
family, `false = 0`, `true = 1`, and IFF uses that family's own conjunction of
the two directed implications.

For `a,b ∈ [0,1]`, the exact stable, case-sensitive family IDs and equations
are:

| Family ID | NOT(a) | AND(a,b) | OR(a,b) | IMPLIES(a,b) | IFF(a,b) |
| --- | --- | --- | --- | --- | --- |
| `zadeh-kd` | `1-a` | `min(a,b)` | `max(a,b)` | `max(1-a,b)` | `min(max(1-a,b), max(1-b,a))` |
| `lukasiewicz-weak` | `1-a` | `min(a,b)` | `max(a,b)` | `min(1,1-a+b)` | `min(min(1,1-a+b), min(1,1-b+a))` |
| `lukasiewicz-strong` | `1-a` | `max(0,a+b-1)` | `min(1,a+b)` | `min(1,1-a+b)` | `max(0,min(1,1-a+b)+min(1,1-b+a)-1)` |
| `godel` | `1` if `a==0`, otherwise `0` | `min(a,b)` | `max(a,b)` | `1` if `a<=b`, otherwise `b` | `min(IMPLIES(a,b),IMPLIES(b,a))` |

`zadeh-kd` explicitly uses Kleene-Dienes implication. The weak
Łukasiewicz family uses lattice `min`/`max`; the strong family instead uses
the bounded t-norm and t-conorm shown above. Gödel negation is discontinuous
at zero. On `{0, 1}` all four families reproduce the classical primitive
operations; `lukasiewicz-weak` also agrees with finite L3 on
`{0, 0.5, 1}`, while `zadeh-kd` agrees with the corresponding raw K3 tables on
that grid.

The library exposes checked scalar evaluation, caller-owned register scratch,
fuzzy traces without finite matrix coordinates, contiguous bounded batch
evaluation, an independently implemented recursive AST oracle, and
`FuzzySampleGrid`. Desktop curves use 201 points by default; heatmaps use
101 × 101; each axis is capped at 201.

Every curve, heatmap, sampled minimum/maximum, and fuzzy CSV is a finite
numerical sample. It is exploration, not proof of validity, equivalence, or
any other universal property over the continuous domain. TinyLogic defines no
automatic designation threshold. See [FUZZY.md](FUZZY.md) for the backend and
interpretation boundary.

## Limits and error behavior

`valid` and `equivalent` are exhaustive and default to at most **1,048,576
rows**. TinyLogic computes `k^n` once with checked arithmetic, where `k` is the
selected logic's value count and `n` the number of distinct variables. This
permits 20 variables for a two-valued exhaustive query (`2^20`) and 12 for a
three-valued one (`3^12`); the next power in either case is rejected. Boolean
exhaustive queries use Auto: rows 0 and 1 are checked scalarly, then any
remainder uses 64-lane blocks. Finite exhaustive queries remain scalar.

Truth-table requests have two different limits: a default display page of
**1,000 rows** and a maximum single page of **1,048,576 rows**. The complete
table may be much larger than the exhaustive-query budget; a bounded default
or high-offset library page still succeeds. `--limit N` changes the terminal
page size only and cannot exceed the page budget. For a table too large for one
page, the CLI does not suggest rendering all rows and points library clients to
the range API. `eval` uses one explicit checked assignment, remains scalar,
and is not subject to exhaustive or page limits.

`AssignmentSpace` validates the value cardinality and assignment dimensions,
stores the checked row count, and retains direct row decoding. Sequential
queries decode their first requested row once and then increment an internal
odometer in place. Rows remain deterministic base-k numbers from zero upward;
the first-appearing variable is the most significant digit, so truth tables
and first witnesses are stable across runs.

Malformed formulas, invalid command syntax, incomplete assignments, unknown
logic/value names, malformed finite definitions, and evaluation failures
produce a diagnostic on standard error and a non-zero exit status. `NOT VALID`
and `NOT EQUIVALENT` are mathematical results and therefore return success.

Recursive compiler/evaluator paths accept an AST depth of at most **256
nodes**. Parenthesis nesting has a separate limit of **64**. Inputs beyond
either boundary fail with a positioned diagnostic rather than risking stack
exhaustion.

Finite synthesis is deliberately smaller than ordinary finite evaluation. It
accepts at most 5 values and 20 unknown cells, with hard ceilings of 1,000,000
search nodes, 128 stored candidates, 10,000,000 formula-semantic rows, and
100,000,000 effective possibilities. The desktop defaults are lower. Budget
exhaustion is reported separately from a completed no-solution search. See
[SYNTHESIS.md](SYNTHESIS.md) and
[PHASE5_BENCHMARKS.md](PHASE5_BENCHMARKS.md).

Fuzzy batches accept at most **40,401 assignments** and **1,000,000 scalar
input values**. A sample grid has one or two axes, each with resolution
`2..=201`, so a two-dimensional grid has at most **40,401 points**. These are
computational bounds, not claims that the continuous domain has been searched
exhaustively.

Desktop workspace input is bounded before parsing: a `.tinylogic` file is at
most **16 MiB** and a portable `.tinylogic-logic` file is at most **4 MiB**.
The version-1 schema also bounds formulas, text fields, named assignments,
synthesis limits, and pinned candidates (at most 64). Loading validates the
entire candidate workspace before replacing the current session. Save and
export write a flushed temporary sibling and then replace the destination,
restoring the previous file if replacement fails. Truth-table CSV streams at
most **1,048,576 rows** instead of building the complete table in frontend
memory.

Current limitations include:

- finite evaluation remains scalar; generic finite bit-slicing has a Phase 3
  design investigation but no production backend;
- the desktop manages one open workspace at a time and has no autosave,
  multi-document window model, crash-recovery journal, or schema migration
  beyond explicit version acceptance/rejection;
- no FOUR built-in yet: Belnap-Dunn FOUR fixes negation, conjunction,
  disjunction, and designation, but not a unique implication or biconditional;
- the Windows installer is unsigned; Phase 7 process/installer/package
  hardening and the real installed native Save/Open picker success path are
  accepted, while authentic signing remains a distribution limitation;
- bounded constraint-driven finite synthesis exists, but unrestricted
  full-signature search and metadata enumeration do not;
- fuzzy support is propositional equation evaluation and sampled
  visualization, not a fuzzy inference/rule-base system or exact theorem
  prover over the continuum; and
- there is no satisfiability/models command, SAT/SMT integration, Python
  binding, WebAssembly interface, cloud synchronization, or configurable
  primitive signature.

FOUR is deferred rather than silently choosing one implicative expansion. The
literature contains many such choices; for example, Robles and Mendez identify
15 four-valued C-extending implication functions satisfying their stated
conditions in [their study of implicative expansions of Belnap-Dunn logic](https://academic.oup.com/jigpal/article/32/3/493/7079130).

The implemented local-only desktop pipeline keeps its editable model separate
from the runtime:

```text
editable definition with stable editor identities
    -> FiniteLogicDefinition
    -> validated immutable FiniteLogic
    -> evaluator and Query API
```

Stable editor identities ensure that visually reordering truth values does not
accidentally change matrix semantics; compilation reindexes them into dense
runtime `TruthValueId`s. See [MATRIX_EDITOR.md](MATRIX_EDITOR.md) for the exact
coordinate contract and validation flow.

See [ARCHITECTURE.md](ARCHITECTURE.md) for implementation boundaries,
[BENCHMARKS.md](BENCHMARKS.md) for reproducible BEFORE/AFTER measurements,
[PHASE5_BENCHMARKS.md](PHASE5_BENCHMARKS.md) for constrained-search evidence,
[PHASE6_BENCHMARKS.md](PHASE6_BENCHMARKS.md) for focused fuzzy measurements,
[FUZZY.md](FUZZY.md) for continuous family equations and sampling limits,
[WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md) for the versioned persistence
contract, [EXPORT.md](EXPORT.md) for Save-versus-Export formats and bounds,
[FINITE_BIT_SLICING.md](FINITE_BIT_SLICING.md) for the deferred finite design,
[LABORATORY.md](LABORATORY.md) for mathematical definitions,
[DESKTOP.md](DESKTOP.md) for the GUI adapter, build, security, and dependency
details, [PHASE7_REPORT.md](PHASE7_REPORT.md) for corrective evidence and the
release decision, and [ROADMAP.md](ROADMAP.md) for planned work.

## License

TinyLogic is available under either the MIT License or Apache License 2.0, at
your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
