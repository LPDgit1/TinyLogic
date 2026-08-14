# TinyLogic Benchmarks

TinyLogic uses a dependency-free, local benchmark harness built from
`std::time::Instant` and `std::hint::black_box`. The suite runs on stable Rust,
requires no network access, and is excluded from ordinary library and CLI
builds unless the `benchmarks` Cargo feature is enabled.

Run the release suite with:

```text
cargo bench --locked --offline --features benchmarks --bench phase3
```

## Methodology

Parsing and compilation happen before timing. A timed direct-evaluation
operation is one execution of an already compiled formula. A timed query
operation is one complete query, including its query-owned buffers and
assignment traversal. A timed assignment-generation operation decodes every
row of the named assignment space.

Each workload receives eight untimed invocations followed by adaptive batch
calibration. Batch sizes double until a sample lasts at least 20 ms or reaches
1,048,576 operations. The harness then records 11 samples and reports the
median, minimum, and maximum integer nanoseconds per operation. Inputs and
outputs pass through `black_box`, and each traversal contributes to a checksum
to resist dead-code elimination.

These are microbenchmarks on a non-isolated desktop system. CPU frequency,
background activity, timer granularity, compiler version, and thermal state can
affect the numbers. In particular, single-digit nanosecond results are useful
only as local relative indicators. They are not portable performance promises.

## Phase 5 regression repeat

Phase 5 reran this unchanged suite after adding evaluation traces and
synthesis. An initial trace refactor outlined the scalar per-instruction helper
and produced a repeatable hot-loop slowdown. The final implementation expands
one shared macro semantic definition directly into both ordinary and traced
loops, retaining one source of instruction meaning while restoring the Phase
3 optimizer-visible loop.

The final immutable output is
`benchmarks/results/phase5-phase3-regression-2026-08-08.txt`. Key medians versus
the Phase 3 AFTER snapshot are:

| Workload | Phase 3 AFTER | Phase 5 final |
| --- | ---: | ---: |
| Direct Boolean shallow | 4 ns | 4 ns |
| Direct Boolean implication-heavy | 48 ns | 43 ns |
| Direct Boolean negation-heavy | 18 ns | 18 ns |
| Direct Boolean larger program | 76 ns | 73 ns |
| Direct finite classical / K3 | 45 / 45 ns | 43 / 43 ns |
| Boolean validity, 10 vars, Auto | 4,373 ns | 4,113 ns |
| Boolean equivalence, 10 vars, Auto | 4,699 ns | 4,588 ns |
| Early equivalence, Auto | 334 ns | 299 ns |
| Finite K3 table, 6 vars | 15,239 ns | 16,089 ns |
| Finite K3 validity, 6 vars | 17,208 ns | 16,807 ns |
| Crossover 20 vars scalar / block | 124,858,500 / 4,828,687 ns | 123,375,600 / 4,872,925 ns |

No material evaluator/query regression remains. The K3 table difference is
about 5.6% on this non-isolated host, K3 validity is slightly faster, and
direct finite execution is also faster in this repeat. The suite's earlier
variance note already demonstrates larger environmental swings. Phase 5
synthesis measurements remain separate in
[PHASE5_BENCHMARKS.md](PHASE5_BENCHMARKS.md).

## Measured environment

- TinyLogic 0.1.0; supplied workspace has no Git commit metadata
- Windows 11 Home 25H2, build 26200.8875
- 13th Gen Intel Core i7-13620H, 16 logical processors
- `x86_64-pc-windows-msvc`
- rustc 1.97.0 (2026-07-07), LLVM 22.1.6
- Cargo optimized bench profile; offline execution

## Deterministic workload families

The suite covers shallow conjunction, implication chains, nested negation,
mixed connectives, repeated structural subexpressions that exercise compiled
DAG sharing, and larger compiled programs. Query cases distinguish full scans
from witnesses at row 0 or row 1. Finite measurements cover classical and K3
traversal, checked and trusted finite execution, base-2/base-3 assignment
decoding, and allocating versus caller-reused scratch.

## BEFORE: scalar baseline

This baseline was captured after the mandatory Phase 3 preflight corrections
and before any bit-parallel implementation. The complete immutable output is in
`benchmarks/results/phase3-before-2026-08-08.txt`.

| Workload | Median ns/op | Min | Max |
|---|---:|---:|---:|
| direct Boolean, shallow | 4 | 4 | 6 |
| direct Boolean, implication-heavy | 43 | 42 | 64 |
| direct Boolean, negation-heavy | 18 | 17 | 19 |
| direct Boolean, mixed | 14 | 13 | 14 |
| direct Boolean, repeated DAG | 11 | 11 | 13 |
| direct Boolean, larger program | 70 | 65 | 76 |
| Boolean table, full 10 variables | 71,894 | 68,941 | 75,283 |
| Boolean validity, full 10 variables | 75,564 | 73,022 | 85,576 |
| Boolean validity, witness at row 0 | 146 | 140 | 157 |
| Boolean equivalence, full 10 variables | 124,151 | 121,227 | 129,485 |
| Boolean equivalence, separator at row 1 | 340 | 329 | 345 |
| finite classical table, 10 variables | 54,736 | 52,702 | 56,874 |
| finite K3 table, 6 variables | 18,109 | 17,741 | 18,558 |
| assignment decoding, base 2, 10 variables | 19,101 | 18,343 | 20,922 |
| assignment decoding, base 3, 7 variables | 24,578 | 23,986 | 25,320 |
| finite K3 evaluation, checked/reused | 26 | 25 | 28 |
| finite K3 evaluation, trusted/reused | 28 | 27 | 30 |
| Boolean scratch, allocating | 78 | 76 | 86 |
| Boolean scratch, reused | 53 | 52 | 59 |
| finite K3 scratch, allocating | 72 | 71 | 73 |
| finite K3 scratch, reused | 43 | 42 | 46 |

On this run, base-2 decoding alone consumed about 27% of the full Boolean table
time, so assignment generation is a meaningful component rather than noise.
Scratch reuse reduced the measured median for the selected larger Boolean case
from 78 ns to 53 ns and for the finite K3 case from 72 ns to 43 ns. The checked
and trusted finite medians were effectively inconclusive at this scale: the
checked path measured 26 ns and the trusted path 28 ns, with overlapping local
variance. No validation-overhead claim is based on that difference.

Early exit changes the performance regime sharply: the row-0 validity case was
146 ns versus 75,564 ns for the full 10-variable scan. Backend selection must
therefore consider setup cost and preserve deterministic early witnesses.

## AFTER: optimized results

The final optimized output is preserved separately in
`benchmarks/results/phase3-after-2026-08-08.txt`. Ratios below divide the
same-run scalar median by the bit-parallel median, so values above 1 mean the
word backend was faster.

| Exhaustive workload | Scalar ns/op | Bit-parallel ns/op | Scalar / bit | Auto ns/op |
|---|---:|---:|---:|---:|
| validity, full scan, 10 variables | 89,421 | 4,004 | 22.33x | 4,373 |
| validity, full scan, 15 variables | 2,988,325 | 136,265 | 21.93x | not separately sampled |
| validity, full scan, 20 variables | 124,858,500 | 4,828,687 | 25.86x | not separately sampled |
| validity, witness at row 0 | 156 | 383 | 0.41x | 152 |
| equivalence, full scan, 10 variables | 133,732 | 4,330 | 30.89x | 4,699 |
| equivalence, separator at row 1 | 352 | 459 | 0.77x | 334 |

Auto checks rows 0 and 1 scalarly and switches any remainder to word blocks.
That rule follows the measured split: complete scans favored bit-parallel at
every tested width from 0 through 10 variables, while the explicit early
witnesses favored scalar setup. On the two 10-variable full scans, Auto was
20.45x and 28.46x faster than same-run scalar execution while retaining
scalar-like early-exit medians.

The 15-/20-variable rows came from the stable late portion of an expanded
scale run and are preserved in
`benchmarks/results/phase3-scale-and-variance-2026-08-08.txt`. That run also
exposed transient 3-4x absolute slowdowns in earlier duplicate workloads; an
immediate repeat remained heavily loaded. Full-scan scalar/bit ratios stayed
large, but the absolute loaded timings are not mixed into the primary AFTER
table. This is direct evidence for treating these results as local samples,
not constants.

The immutable BEFORE-to-AFTER comparison is necessarily cross-run and should
be read with the recorded variance:

| Workload | BEFORE ns/op | AFTER selected ns/op | Ratio |
|---|---:|---:|---:|
| Boolean validity, full 10 variables | 75,564 | 4,373 Auto | 17.28x |
| Boolean equivalence, full 10 variables | 124,151 | 4,699 Auto | 26.42x |
| Boolean validity, row-0 witness | 146 | 152 Auto | 0.96x |
| Boolean equivalence, row-1 separator | 340 | 334 Auto | 1.02x |
| finite classical table, 10 variables | 54,736 | 36,342 sequential | 1.51x |
| finite K3 table, 6 variables | 18,109 | 15,239 sequential | 1.19x |

## Component findings

The initial correct variable-word generator measured 5,354 ns for all 16
blocks of the 10-variable space. A run-pattern implementation, added only
after that component was identified as the bottleneck, measured 2,927 ns in
the final run. The final raw block traversal was 3,888 ns; one already prepared
10-variable instruction word took 41 ns. Block preparation therefore remains
the dominant component for this formula family.

The benchmark-only odometer pilot justified a separate production sequential
enumerator. Final random-access decode versus sequential traversal medians
were:

| Assignment space | Decode every row | Decode start + odometer | Ratio |
|---|---:|---:|---:|
| base 2, 10 variables | 18,960 ns | 9,506 ns | 1.99x |
| base 3, 7 variables | 24,466 ns | 14,474 ns | 1.69x |

`AssignmentSpace::fill_assignment` remains intact for direct random access.
Each query/page decodes its starting row once, then increments in place. Thus a
page beginning at row 1,000,000 does not traverse the preceding rows.

For the same 12-variable implication-chain program and corresponding explicit
assignment, direct Boolean scalar evaluation measured 48 ns, generic finite
classical measured 45 ns, and K3 measured 45 ns. This run did not expose a
generic finite penalty worth optimizing. Checked and trusted reused-scratch K3
evaluation both measured 26 ns; the existing narrow trusted path is retained,
but no further validation bypass is justified.

Scratch reuse remained useful: 81 ns allocating versus 56 ns reused for the
Boolean case, and 72 ns versus 44 ns for K3. K3 full validity over six
variables measured 17,208 ns, while its full truth-table traversal measured
15,239 ns.

## Integration decisions

- `valid` and `equivalent` use Auto; explicit Scalar and BitParallel modes
  remain available for testing and measurement.
- Direct single-assignment `eval` remains scalar.
- Truth-table cursors remain scalar and range-addressable. The 3,888 ns block
  result pipeline was much faster than the 76,759 ns scalar cursor traversal,
  but it did not produce each borrowed scalar assignment or include rendering
  and I/O. Replacing the cursor would add buffering complexity without a
  representative end-to-end table benchmark.
- No register reuse, packed IR, SIMD intrinsics, threads, or `unsafe` code were
  introduced.
- Generic finite bit-slicing remains a documented future design rather than a
  production backend; see `FINITE_BIT_SLICING.md`.

## Limitations

The classical finite and Boolean cursors have different internal assignment
representations, and the K3 case has 729 rows rather than the Boolean case's
1,024 rows. Those rows are component measurements, not direct speedup ratios.
No result here justifies a semantic change, different row ordering, or a
machine-independent claim. Auto's two-row prefix is intentionally simple and
should be remeasured on materially different target hardware or compiler
versions.
