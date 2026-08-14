# TinyLogic Phase 6 package contents

Phase 6 produces two new review archives without overwriting or modifying any
earlier Phase 1–5 artifact:

- `TinyLogic-0.1.0-Phase6-complete.zip` contains the complete reviewable source,
  documentation, tests, benchmark and GUI evidence, the final Windows desktop
  executable, and the final NSIS installer.
- `TinyLogic-0.1.0-Phase6-source.zip` contains the same reviewable project and
  non-executable evidence but deliberately contains no compiled application
  executable or installer.

The source archive is therefore the requested “everything except executable
and installer” delivery. It is not a reduced code sample.

## Common reviewable contents

Both archives contain, at their root:

- the core crate source under `src/`, integration tests under `tests/`, and
  benchmark harnesses under `benches/`;
- `Cargo.toml`, `Cargo.lock`, and retained benchmark result documentation;
- the complete `desktop/` Tauri/Svelte source, configuration, Rust/JavaScript
  lockfiles, frontend tests, and packaging scripts/configuration;
- README, architecture, desktop, Matrix Editor, synthesis, workspace, export,
  fuzzy, benchmark, roadmap, changelog, and Phase 1–6 review documentation;
- MIT and Apache-2.0 project license texts; and
- a curated `evidence/` tree described below.

Build inputs and lockfiles are included even when their generated outputs are
excluded. A reviewer can inspect the exact dependency graph and reproduce the
normal offline build when the locked dependency caches/toolchains are
available.

## Complete-only native artifacts

The complete archive adds:

```text
artifacts/
  windows-x86_64/
    tinylogic-desktop.exe
    TinyLogic Laboratory_0.1.0_x64-setup.exe
```

Only the final reviewed executable and installer are curated into this
directory. Intermediate debug executables, dependency helpers, compiler
artifacts, symbol/import-library files, and duplicate copies from `target/`
are not packaged.

The native files must match the final-build rows in `PHASE6_REPORT.md`:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| `tinylogic-desktop.exe` | 11,014,144 | `F73E9F81E042ACCD38F94F6B9C3F67D7E5280DDBB562A183A52F017690F0B9A7` |
| `TinyLogic Laboratory_0.1.0_x64-setup.exe` | 215,023,054 | `E63A6B5C5AD98E6FC50E710829B56C3CB251523A352D9D340C5B356E06D1E45A` |

The NSIS installer is unsigned. Packaging it is not evidence that it was
executed; the report must state the exact installer test scope separately.

## Source archive executable exclusion

`TinyLogic-0.1.0-Phase6-source.zip` must contain no path whose final extension
is `.exe` (case-insensitive), including no desktop binary, installer, WebView2
bootstrapper/offline installer, test executable, or dependency helper. It also
contains no alternative compiled installer package such as `.msi`, `.msix`, or
`.appx`.

Source files, lockfiles, Markdown/JSON/text evidence, and useful PNG screenshots
remain included. The `artifacts/windows-x86_64/` directory is omitted rather
than included empty.

## Curated evidence layout

Disposable `work/` output is not copied wholesale. Evidence needed to audit
the final claims is selected into stable archive-relative paths:

```text
evidence/
  baseline/
    baseline-summary.md
  benchmarks/
    phase6-fuzzy-final.txt
  verification/
    final-verification.md
  smoke/
    phase6-production-smoke.json
    phase6-files-smoke.json
    phase6-native-dialog-smoke.json
    files/
  visual/
    before-workbench-1366x768.png
    before-workbench-1728x1000.png
    before-workbench-900x768.png
    after-workbench-1366x768.png
    after-workbench-1728x1000.png
    after-workbench-900x768.png
    after-matrix-1366x768.png
    after-fuzzy-production-smoke.png
```

The selected evidence should be small and decision-relevant:

- baseline status and the three useful Phase 5 before references;
- raw focused Phase 6 fuzzy benchmark output matching
  `PHASE6_BENCHMARKS.md`;
- one final integrated gate summary with exact command exits/test counts;
- one production cross-layer smoke result and its representative screenshot;
  and
- the focused final 1366/large/narrow visual captures, plus only additional
  Matrix Editor/Fuzzy Lab captures needed to support an actual finding.

Do not create a redundant screenshot gallery or copy transient dev-server
logs that do not support a report claim. Evidence must not contain private
paths, credentials, tokens, or unrelated workspace data.

## Exclusions from both archives

Both archives exclude disposable or duplicated material:

- Rust build trees such as root or desktop `target/`;
- frontend dependency/build caches such as `node_modules/`, `dist/`,
  `.svelte-kit/`, and Vite caches;
- package staging and extraction-verification directories;
- the uncurated remainder of `work/`, including temporary logs, dev-server
  state, CDP profiles, and intermediate screenshots;
- previous Phase 1–5 ZIPs and checksum manifests under `outputs/`;
- the new Phase 6 ZIPs themselves while each archive is being staged;
- compiler/linker by-products such as `.pdb`, `.ilk`, `.exp`, and `.lib`;
- temporary/recovery sibling files; and
- OS/editor metadata unrelated to the project.

Generated release output is recoverable from included sources and lockfiles;
excluding build trees avoids hundreds of megabytes of duplicate and
machine-specific content.

## Integrity manifests

Every archive root contains `SHA256SUMS.txt`. It lists the SHA-256 of every
packaged file other than `SHA256SUMS.txt` itself, using normalized relative
paths and deterministic lexical ordering. The manifest is generated only
after staging is complete.

The repository `outputs/` directory additionally receives:

```text
TinyLogic-0.1.0-Phase6-SHA256SUMS.txt
```

That outer manifest hashes the two finished ZIP files. Earlier output archives
and their manifests remain untouched.

## Package verification

Before delivery, verify both archives from clean temporary extraction
directories:

1. reject absolute, drive-qualified, or `..` traversal member paths;
2. extract and verify every archive-root `SHA256SUMS.txt` entry;
3. confirm required source, documentation, lockfiles, tests, and curated
   evidence exist in both archives;
4. confirm the complete archive's two native artifacts match the final build
   byte counts and hashes in `PHASE6_REPORT.md`;
5. recursively confirm the source archive contains no `.exe`, installer
   package, or `artifacts/windows-x86_64/` payload;
6. confirm no cache/build/staging/earlier-archive path was included; and
7. hash the two final ZIPs into the outer Phase 6 manifest.

Final verification evidence:

- complete archive manifest: passed for every listed member;
- source archive manifest: passed for every listed member;
- source executable/installer scan: passed with zero forbidden members;
- clean extraction audit: passed for both archives, including traversal and
  excluded-path checks.

## Final archive identifiers

| Archive | Bytes | SHA-256 |
| --- | ---: | --- |
| `TinyLogic-0.1.0-Phase6-complete.zip` | Recorded after archive creation | See `TinyLogic-0.1.0-Phase6-SHA256SUMS.txt` |
| `TinyLogic-0.1.0-Phase6-source.zip` | Recorded after archive creation | See `TinyLogic-0.1.0-Phase6-SHA256SUMS.txt` |

See `PHASE6_REPORT.md` for the implementation review, exact fuzzy equations,
performance evidence, final release gates, manual smoke, visual findings,
limitations, and Phase 7 readiness decision.
