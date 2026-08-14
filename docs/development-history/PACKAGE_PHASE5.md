# TinyLogic Phase 5 package contents

Two review archives are produced from this repository:

- `TinyLogic-0.1.0-Phase5-complete.zip` contains the complete reviewed source,
  documentation, tests, benchmark evidence, GUI-smoke evidence, Windows desktop
  executable, and NSIS installer.
- `TinyLogic-0.1.0-Phase5-source.zip` contains the same reviewable project and
  evidence but deliberately contains no `.exe` executable or installer.

Both packages exclude disposable build/cache trees (`target`, `node_modules`,
`dist`, `.svelte-kit`), earlier release archives, and unrelated temporary work.
These files are reproducible from the checked-in sources and lockfiles and
would otherwise duplicate hundreds of megabytes. Selected final evidence is
copied into `evidence/` inside each archive.

Every archive root contains `SHA256SUMS.txt`, which hashes each packaged file
other than the manifest itself. The complete package places native artifacts
under `artifacts/windows-x86_64/`. See `PHASE5_REPORT.md` for the implementation,
verification, limitations, and native-artifact hashes.
