# TinyLogic fuzzy semantics

Phase 6 adds a continuous semantics backend over the closed unit interval
`[0,1]`. It reuses the ordinary parser, AST, and semantics-neutral
`CompiledFormula`, but it does not turn a fuzzy family into a finite truth
matrix. Inputs and results are checked `f64` degrees; `false` is `0` and
`true` is `1`.

## Exact built-in families

For inputs `a,b in [0,1]`, write `N` for negation, `T` for conjunction, `S`
for disjunction, and `I` for implication. In every family, biconditional is
defined from that same family's conjunction and implication:

```text
E(a,b) = T(I(a,b), I(b,a))
```

This is the implemented equation, not an alias for a separately chosen fuzzy
equivalence.

### `zadeh-kd` — Zadeh min/max with Kleene-Dienes implication

```text
N(a)   = 1 - a
T(a,b) = min(a,b)
S(a,b) = max(a,b)
I(a,b) = max(1-a,b)
E(a,b) = min(max(1-a,b), max(1-b,a))
```

### `lukasiewicz-weak` — Łukasiewicz weak (lattice)

```text
N(a)   = 1 - a
T(a,b) = min(a,b)
S(a,b) = max(a,b)
I(a,b) = min(1,1-a+b)
E(a,b) = min(min(1,1-a+b), min(1,1-b+a))
```

“Weak” here names the lattice `min`/`max` conjunction and disjunction used
with Łukasiewicz negation and implication. It is not the strong Łukasiewicz
t-norm/t-conorm pair below.

### `lukasiewicz-strong` — Łukasiewicz strong

```text
N(a)   = 1 - a
T(a,b) = max(0,a+b-1)
S(a,b) = min(1,a+b)
I(a,b) = min(1,1-a+b)
E(a,b) = max(0,min(1,1-a+b)+min(1,1-b+a)-1)
```

### `godel` — Gödel with residual negation

```text
N(a)   = 1 if a == 0, otherwise 0
T(a,b) = min(a,b)
S(a,b) = max(a,b)
I(a,b) = 1 if a <= b, otherwise b
E(a,b) = min(I(a,b), I(b,a))
```

The stable IDs are case-sensitive. An external degree must be finite and lie
in `[0,1]`; TinyLogic rejects `NaN`, infinities, and out-of-range values rather
than silently clamping them.

## Evaluation and cross-checking

The production scalar evaluator executes the ordinary compiled instruction
stream with contiguous `f64` registers. `evaluate_with_scratch` lets repeated
callers reuse the register buffer, and its instruction loop allocates nothing.
Trace evaluation records the equation used at each primitive operation; fuzzy
traces have no finite-matrix coordinate.

`evaluator::fuzzy_reference` is a deliberately recursive AST oracle. Its four
sets of primitive equations are implemented independently and do not call the
compiled evaluator's `FuzzyFamily::apply_*` operations. Tests compare the two
paths across boundary values, interior values, formulas, and families. This is
a strong implementation cross-check, but it is not a mathematical proof about
all real-valued inputs.

## Bounded batch and grid sampling

The batch API accepts row-major contiguous assignments and output storage. A
request is fully shape-, value-, scratch-, and budget-checked before output is
modified. One batch is limited to 40,401 assignments and 1,000,000 scalar
input values.

`FuzzySampleGrid` explores one- or two-dimensional slices. Samples include
both endpoints and use coordinate `i / (resolution - 1)`. In two dimensions,
X changes fastest and Y changes slowest. Defaults and hard bounds are:

| Slice | Default | Supported per-axis resolution | Maximum points |
| --- | ---: | ---: | ---: |
| One variable | 201 | 2–201 | 201 |
| Two variables | 101 × 101 | 2–201 | 40,401 |

The desktop adapter can request one formula, one grid, and up to all four
families in a single Tauri command round trip. The Rust backend validates the
formula, axes, fixed assignments, families, and resolution, computes the
bounded grids, and returns contiguous values plus sampled minima and maxima.

## Interpretation boundary

Every curve, heatmap, CSV, minimum, maximum, and range produced by this system
is a **finite numerical sample**. It is **not a proof** that a formula has the
same property at every point of the continuous domain `[0,1]^n`. Increasing
resolution can reveal more sampled behavior; it cannot convert sampling into
exhaustive continuous verification.

TinyLogic does not impose a hidden threshold such as `value >= 0.5`, does not
mark fuzzy values as designated or undesignated, and does not report fuzzy
validity, tautology, satisfiability, or equivalence from a grid. A direct fuzzy
evaluation returns a degree. A sampled analysis reports sampled values and
sampled extrema. Any thresholded interpretation would be a separate semantic
choice and must be explicit; Phase 6 does not make that choice.
