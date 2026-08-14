# TinyLogic Phase 7 corrective release report

Date: 2026-08-11  
Candidate version: 0.1.2  
Target: Windows x86-64 (`x86_64-pc-windows-msvc`)  
Decision: **READY FOR RELEASE-CANDIDATE STATUS**

Phase 7 is corrective hardening only. It does not add logical families or
change parser, compiler, evaluator, Query, synthesis, enumeration, or fuzzy
semantics. Phase 6 archives, reports, manifests, and evidence remain unchanged.

## Post-Phase-6 corrective findings

| Finding | Correction | Regression protection |
| --- | --- | --- |
| An installed `tinylogic-desktop.exe` could remain alive after apparent close. | Every close enters one lifecycle reducer; successful exit calls a narrow Rust `AppHandle::exit(0)` command. Recursive `Window.close()` and the allow-close escape flag were removed. | 19 reducer tests and exact-PID production evidence. |
| Discard/Open could clear dirty state before replacement succeeded. | Discard is conditional permission. Cancelled/failed Open preserves the old dirty document; only committed replacement is clean. | Save/Discard/Cancel, picker cancel/error/success, Save failure, and stale-completion cases. |
| Phase 6 smoke did not prove process exit. | The harness records the exact TinyLogic PID, performs a real window-manager close, waits boundedly, and cleans only its own PID after recording failure. | Six built/installed scenarios plus clean-reinstall close. |
| File actions had several UI entry paths. | One exclusive operation guard serializes New/Open/Save/Save-As/export and rejects stale completions. | Reducer and frontend integration coverage. |
| Presentation browsing could create an unsaved warning. | Navigation, mode, and inspected-operator changes remain serializable but no longer mark authoring dirty. | Mutation-classification tests and clean navigation close. |
| Some stored smoke JSON had a BOM or mojibake. | Phase 7 JSON is direct UTF-8 without BOM. A fatal decoder rejects BOM, invalid UTF-8, known mojibake, and formula-byte mismatches. | Checker self-test and all-evidence validation. |
| Phase 6 ZIP members used Windows separators. | The checked-in packager writes sorted `/` members, rejects unsafe paths, verifies internal manifests, and produces a detached outer manifest. | .NET extraction plus independent Python `zipfile` verification. |
| A prior report treated the standalone and installer-installed EXE as necessarily byte-identical. | Phase 7 now records them separately: Tauri adds bundle metadata to the standalone output while NSIS installs its bundled payload. Both identities and versions are verified without claiming false byte equality. | Final build, installation, version, hash, and exact-PID evidence. |
| The More file menu stayed open after commands and outside clicks; the dirty dot was easy to miss; focus outlines crowded labels. | More closes before actions, on outside pointer, and on Escape with focus restoration. A visible `Unsaved` badge replaces the dot, and label/control spacing exceeds the measured focus border. | Installed 0.1.2 interaction smoke and six-viewport screenshots. |

## Lifecycle and persistence

`desktop/src/workspace-lifecycle.ts` owns authoring dirty state, pending
New/Open/close intent, confirmation/file phases, monotonic tokens, and exit
intent. `App.svelte` performs effects but cannot bypass the same guard through
a shortcut, button, native close, or stale async completion.

Save still uses validated serialization, an exclusive sibling temporary file,
flush, `sync_all`, and replacement. If replacement fails after moving the old
target, restoration is attempted; if restoration also fails, the recovery
sibling is retained and reported. Failed Save and Save-As cancellation keep
dirty state. Autosave and crash recovery remain deferred.

The desktop Rust suite contains 50 tests, including interrupted sibling output
and failed Save As. The frontend suite contains 49 tests, including 19 focused
lifecycle tests and mandatory scenarios A–O. The unchanged core suite contains
221 tests.

## Installed-production evidence

- Upgrade over the existing 0.1.0 installation completed through 0.1.1; the
  final UI-corrected candidate installed as 0.1.2.
- Six lifecycle scenarios passed exact-PID assertions: clean close, dirty
  Cancel, dirty Discard, repeated close, Help-modal close, and close during
  bounded synthesis.
- Silent uninstall returned 0, removed binaries/checked shortcuts, left no
  TinyLogic process, and preserved both user-owned fixtures byte-for-byte.
- Clean reinstall returned 0; the exact PID terminated after a real
  window-manager close.
- The final 0.1.2 installer returned 0, installed version 0.1.2, and the
  corrected installed UI terminated its exact PID without leftovers.

| Preserved user file | SHA-256 before and after uninstall |
| --- | --- |
| `Ricerca Ł3 con spazi.tinylogic` | `36C5673A6228B4A5951233B17875BF29633C1AA5937A7E8CFBFEC920970B6F70` |
| `Logica Ł3 utente.tinylogic-logic` | `7678561E20509D921DC1706B60802239800EAACFCFE365895D701157B8DA6636` |

## Native picker acceptance boundary

The installed application uses the real Windows Common Item Dialog. Automated
Save confirmation was not reliable in the available UI Automation surface, so
the user performed the missing installed-production acceptance directly. The
following passed on 0.1.1: Save As with spaces and `Ł3`, overwrite, Open and
restore `p → q`, Save-As cancellation preserving dirty state, and Open plus
Discard plus picker cancellation preserving both document and dirty state.

The final 0.1.2 change touches only the file-menu presentation, label spacing,
badge, release identity, docs, and scripts. Picker commands, lifecycle reducer,
Rust persistence, and filesystem code are unchanged. On installed 0.1.2 the
real Save As dialog was opened and cancelled again: More closed before the
action and remained closed afterward while dirty state remained visible.
Malformed and future-schema files were not repeated manually through the
picker; their transactional rejection remains covered by backend/lifecycle
tests. This is recorded as a scoped acceptance limit, not a release blocker.

## Responsive/accessibility spot check

The final installed 0.1.2 application was audited at 760×600, 900×768, 1024×768,
1366×768, 1728×1000, and 1920×1080. All eight areas were selected at each size.
The checked default states had no document-level horizontal overflow, exactly
one `main`, no stacked modal, and no visible form control without an accessible
name. Screenshots were captured for every size; 760×600 and 1920×1080 were
visually inspected. The minimum view uses expected vertical scrolling without
clipping header actions or the area selector. The visible `Unsaved` badge fits
at both extremes. The measured formula-label/control gap is 6.4 px against a
2.4 px focus outline.

Existing focused coverage protects modal initial focus, Tab containment,
Escape, restoration, and the single-modal rule. This is a practical audit, not
WCAG certification. Narrator, forced-colors, Windows 125%/150% scaling, and a
full manual keyboard traversal were not repeated.

## Verification policy and counts

Successful checks were reused when later work touched only docs or release
scripts; no ceremonial duplicate test was run without a plausible regression
path.

| Boundary | Result |
| --- | --- |
| Core Rust | 221 tests; fmt/check/strict Clippy/release build green at baseline; semantic source unchanged |
| Desktop Rust | 50 tests; fmt/check/strict Clippy green after persistence corrections |
| Frontend | 49 tests; Svelte check 0 errors/0 warnings; production build green after the final UI correction |
| Lifecycle reducer | 19 tests, A–O included |
| Installed process | 6 scenarios plus clean-reinstall close; no leftover PID |
| Evidence | self-test and all Phase 7 JSON strict UTF-8/no BOM |
| Responsive | 8 areas × 6 viewports passed |
| Native picker confirmation | Manual installed Save/Open/overwrite/cancellation passed; final 0.1.2 Save-As open/cancel boundary passed |

No historical benchmark was rerun because no Phase 3, Phase 5, or Phase 6
semantic/performance boundary changed.

## Release artifacts

Native artifacts are version 0.1.2, Windows x86-64, and unsigned:

| Artifact | Bytes | SHA-256 | Signature |
| --- | ---: | --- | --- |
| `tinylogic-desktop.exe` | 11,017,728 | `43F4A5782192242242C7A4203FE8DE01C0DAA8F3643027029B693C64EA538C54` | NotSigned |
| `TinyLogic Laboratory_0.1.2_x64-setup.exe` | 215,065,827 | `EA4D1CB2B1E7147D979627FF2A216E10CA86D01FCE3112E5BE91A52405415FF6` | NotSigned |

The source/complete ZIP SHA-256 values are in the adjacent
`TinyLogic-0.1.2-Phase7-SHA256SUMS.txt`; byte counts and independent-verifier
details are in `TinyLogic-0.1.2-Phase7-package-verification.json`. Embedding an
archive's own final hash inside a report contained by that archive would be
recursive, so these detached sidecars are authoritative. Each ZIP also has its
own non-recursive internal `SHA256SUMS.txt`.

## Remaining limitations and decision

- Malformed and future-schema Open were not repeated manually through the
  native picker; transactional rejection is covered below that UI boundary.
- Windows artifacts are unsigned; no fake/self-signed certificate was made.
- No autosave, recovery journal, multi-document model, or schema-v1 migration
  was introduced.
- Standalone and NSIS-installed EXE hashes differ because the Tauri bundler
  applies bundle metadata to the standalone output; both are separately
  identified and the installed version is verified.
- Accessibility evidence is a bounded practical audit, not certification.

**READY FOR RELEASE-CANDIDATE STATUS**

P0 process, dirty-state, serialization, persistence-safety, installer,
evidence, packaging, installed native-picker success, and the final UI
corrections are accepted within the documented limits. Phase 8 was not
started.
