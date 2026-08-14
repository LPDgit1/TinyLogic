# TinyLogic Phase 6 fuzzy benchmarks

This focused report measures only the new continuous fuzzy evaluator, its
caller-reused scratch path, contiguous batching, and the default sampling
grids. Run it with:

```text
cargo bench --locked --offline --features benchmarks --bench phase6_fuzzy
```

## Method

The dependency-free optimized harness uses `std::time::Instant`,
`std::hint::black_box`, and a result checksum. Parsing and compilation happen
before timing. Each workload receives four untimed warm-up calls. The call
batch then doubles until it lasts at least 10 ms or reaches 65,536 calls. The
harness records 11 complete samples and reports the integer median, minimum,
and maximum nanoseconds per work unit.

For scalar cases, one unit is one evaluation. For the contiguous batch and
grid cases, one unit is one assignment row or sampled grid point. The batch
case contains 10,000 two-variable assignments. The 1D and 2D cases contain
201 and 10,201 points respectively and reuse caller-owned assignment,
register, and output buffers.

## Recorded result

The final run was captured on 2026-08-09 Europe/Rome on the same local
Windows 11 / Intel Core i7-13620H environment documented in `BENCHMARKS.md`:
TinyLogic 0.1.0, `x86_64-pc-windows-msvc`, rustc 1.97.0, LLVM 22.1.6, and the
optimized Cargo bench profile.

| Workload | Units/call | Calls/sample | Median ns/unit | Min | Max |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scalar, allocating scratch | 1 | 65,536 | 61 | 57 | 73 |
| Scalar, reused scratch | 1 | 65,536 | 25 | 24 | 31 |
| Contiguous batch, 10,000 rows | 10,000 | 64 | 24 | 23 | 25 |
| Default 1D grid, 201 points | 201 | 4,096 | 21 | 21 | 22 |
| Default 2D grid, 101 × 101 | 10,201 | 64 | 22 | 21 | 30 |

The exact benchmark workload labels were
`fuzzy/scalar_allocating`, `fuzzy/scalar_reused_scratch`,
`fuzzy/contiguous_batch_10k`, `fuzzy/default_1d_201`, and
`fuzzy/default_2d_101x101`.

## What the measurements support

On this run, reusing the register buffer removed most of the visible
per-evaluation allocation cost: the scalar median changed from 61 to 25
ns/evaluation. The contiguous batch and default grid paths measured 21–24
ns/row at their medians. The allocating and 2D samples also show visible
non-isolated run-to-run spread, which is retained rather than smoothed away.

They do not establish portable latency or throughput. This is a non-isolated
desktop microbenchmark; CPU frequency, background load, timer granularity,
compiler changes, formula shape, register count, variable count, and thermal
state can all change the results. Integer nanoseconds per unit also hide
sub-nanosecond variation after division. The grid results measure numerical
sampling performance only and say nothing about continuous-domain proof.

## Regression-suite scope

The Phase 3 evaluator/query benchmark and the Phase 5 synthesis benchmark were
not rerun for this report. Phase 6 added separate fuzzy evaluator, batch, grid,
and recursive-oracle modules; it did not modify the Boolean/finite hot loops,
bit-parallel/query engines, or synthesis search engine timed by those suites.
The routine full test, Clippy, check, and release-build gates still cover the
integrated crate. A future change to any of those established timed paths
should rerun its corresponding historical suite instead of relying on this
focused result.
