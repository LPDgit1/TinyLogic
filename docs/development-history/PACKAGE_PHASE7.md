# TinyLogic Phase 7 package

Phase 7 creates two deterministic ZIP archives without modifying Phase 6:

- `TinyLogic-0.1.2-Phase7-source.zip`
- `TinyLogic-0.1.2-Phase7-complete.zip`

The source ZIP contains source, lockfiles, docs, tests, release scripts, Phase
7 evidence, and an internal `SHA256SUMS.txt`. It excludes `target`,
`node_modules`, `dist`, `work`, old `outputs`, caches, temporary files, and all
`.exe`, `.msi`, or `.dll` payloads.

The complete ZIP adds:

```text
artifacts/windows-x86_64/tinylogic-desktop.exe
artifacts/windows-x86_64/TinyLogic Laboratory_0.1.2_x64-setup.exe
```

## Reproducible command

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-phase7.ps1 `
  -ExecutablePath "desktop/src-tauri/target/release/tinylogic-desktop.exe" `
  -InstallerPath "desktop/src-tauri/target/release/bundle/nsis/TinyLogic Laboratory_0.1.2_x64-setup.exe" `
  -EvidenceDirectory "work/evidence/phase7" `
  -OutputDirectory "outputs"
```

The script builds clean staging under `work/package-phase7`, writes lexically
ordered members with fixed timestamps and `/` separators, rejects absolute,
drive-qualified, or traversal paths, extracts both archives with .NET, verifies
internal hashes/exclusions, and matches complete-package native files to the
final build. An independent Python `zipfile` pass repeats path, CRC, internal
manifest, and source-exclusion checks.

`TinyLogic-0.1.2-Phase7-SHA256SUMS.txt` is the detached authoritative ZIP
manifest. The evidence tree includes baseline logs, exact-PID lifecycle,
installer lifecycle, the deliberately failed native-picker boundary, six
responsive screenshots, the 8-area × 6-viewport audit, and final counts.

All Phase 7 JSON must pass the strict UTF-8/no-BOM evidence checker. The
corrective candidate is release-candidate ready within the scoped limitations
recorded in `PHASE7_REPORT.md`.
