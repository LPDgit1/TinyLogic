# TinyLogic Phase 5 synthesis benchmarks

This report is separate from the Phase 3 evaluator benchmark. Run it with:

```text
cargo bench --locked --offline --features benchmarks --bench phase5_synthesis
```

The dependency-free harness uses an optimized Cargo bench build,
`std::time::Instant`, `black_box`, and 31 complete samples per workload. The
reported value is the median wall time for constructing and completing one
small search (or one canonicalization). Measurements were captured on
2026-08-08 Europe/Rome on the same Windows 11 / Intel Core i7-13620H machine
documented in `BENCHMARKS.md`, using rustc 1.97.0. They are local comparative
evidence, not portable promises.

`naive nodes` is the complete `n`-ary tree through the original unknown-cell
depth, including the root. `visited nodes` is the engine counter after direct
propagation, commutative grouping, and partial pruning. Thus reduction measures
algorithmic work avoided relative to literal cell-by-cell enumeration.

| Workload | Median | Naive nodes | Visited | Pruned | Reduction | Raw | Unique |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Naive two-valued binary table | 71.0 µs | 31 | 31 | 0 | 0.00% | 16 | 16 |
| Commutative + idempotent two-valued | 10.8 µs | 31 | 3 | 0 | 90.32% | 2 | 2 |
| Associative two-valued, partial pruning | 42.4 µs | 31 | 21 | 6 | 32.26% | 8 | 8 |
| Classical AND direct propagation + certification | 5.8 µs | 31 | 1 | 0 | 96.77% | 1 | 1 |
| Already fixed candidate certification | 5.7 µs | 1 | 1 | 0 | 0.00% | 1 | 1 |
| Four-valued involution + isomorphism dedup | 126.7 µs | 341 | 39 | 78 | 88.56% | 10 | 7 |
| Canonicalize complete K3 | 1.3 µs | — | — | — | — | — | — |

The negative `pruned`/reduction distinction is intentional: direct equations
and symmetry grouping avoid creating nodes, while a global equation such as
associativity rejects an already reached partial node. The classical AND case
shows why constraint propagation matters more than nanosecond tuning for this
phase: every unknown cell is fixed before DFS.

The four-valued case measures both partial involution pruning and exact
canonical deduplication. Ten certified raw functions become seven semantic
classes. The standalone K3 result isolates fingerprint construction at this
small domain.

The suite does not justify an external solver. It establishes a repeatable
native baseline for later reviewed decisions. Larger domains or less
constrained signatures can still grow exponentially and are refused by the
documented Phase 5 limits.
