# TinyLogic workspace formats

TinyLogic saves resumable local work in `.tinylogic` files and portable custom
finite logics in `.tinylogic-logic` files. Both formats are UTF-8 JSON with an
explicit format identifier and schema version. They are intentional file
schemas, not serialized Svelte stores or snapshots of every runtime object.

All file operations are local. The formats require no account, network
service, telemetry, or cloud storage.

## Workspace envelope

Schema version 1 has this top-level shape:

```json
{
  "format": "tinylogic-workspace",
  "schemaVersion": 1,
  "appVersion": "0.1.2",
  "workspace": {
    "authoring": {},
    "draft": {},
    "draftRevision": 7,
    "activeCustom": null,
    "draftBase": null
  }
}
```

`format` and `schemaVersion` control interpretation. `appVersion` records the
writer version for diagnostics; it is not used as a substitute for schema
versioning.

The current implementation accepts exactly schema version 1. A higher version
is rejected with a clear newer-version error. Any other unsupported version is
also rejected; it is never silently interpreted as version 1.

## Persisted authoring state

`workspace.authoring` preserves inputs needed to continue or recompute work:

- `primaryFormula` and `comparisonFormula`;
- `selectedSemantics`;
- Boolean/finite assignments as `{ variable, value }` records keyed by
  variable name rather than transient parser slots;
- durable UI orientation: major section, Workbench tool, selected matrix
  operator, and Normal/Advanced mode;
- synthesis request constraints and limits plus the selected base;
- at most 64 explicitly pinned synthesis candidates; and
- fuzzy family, named direct-evaluation assignments, varying variables,
  independently named fixed sample assignments, and sample resolution.

Its version-1 shape is:

```json
{
  "primaryFormula": "p -> q",
  "comparisonFormula": "!p | q",
  "selectedSemantics": "k3",
  "assignments": [
    { "variable": "p", "value": 1 },
    { "variable": "q", "value": 2 }
  ],
  "orientation": {
    "majorSection": "workbench",
    "workbenchTool": "evaluate",
    "matrixOperator": "and",
    "advancedMode": false
  },
  "synthesis": {
    "request": {
      "operator": "and",
      "commutative": true,
      "associative": true,
      "idempotent": false,
      "involutive": false,
      "twoSidedIdentity": null,
      "twoSidedAbsorber": null,
      "requiredFixedPoints": [],
      "forbiddenFixedPoints": [],
      "andDistributesOverOr": false,
      "orDistributesOverAnd": false,
      "absorption": false,
      "deMorganAnd": false,
      "deMorganOr": false,
      "excludedMiddle": false,
      "nonContradiction": false,
      "modusPonens": false,
      "contraposition": false,
      "explosion": false,
      "maxSearchNodes": 100000,
      "maxSemanticRows": 2000000,
      "maxStoredCandidates": 64,
      "maxNaivePossibilities": 10000000
    },
    "selectedBase": null
  },
  "pinnedCandidates": [],
  "fuzzy": {
    "familyId": "zadeh-kd",
    "assignments": [
      { "variable": "p", "value": 0.25 },
      { "variable": "q", "value": 0.75 }
    ],
    "sample": {
      "varyingVariables": ["p"],
      "fixedAssignments": [
        { "variable": "q", "value": 0.4 }
      ],
      "resolutionX": 101,
      "resolutionY": null
    }
  }
}
```

The formulas may be works in progress; they are bounded as text and parsed
again when a semantic operation is requested. `selectedSemantics` is normally
`boolean`, a finite built-in ID (`classical`, `k3`, `lp`, or `l3`), `custom`,
or `fuzzy:<familyId>`. Selecting `custom` requires a valid `activeCustom`
snapshot in the same workspace.

Pinned candidates are the deliberate exception to the derived-state rule.
Each pin has a stable pin ID, a label, and a complete portable editor
definition. Ordinary transient synthesis results are not copied into the
workspace automatically.

Fuzzy degrees must be finite values in `[0,1]`. The top-level fuzzy
`assignments` reproduce direct Workbench evaluation. `sample.fixedAssignments`
separately reproduces the values held constant while its axes vary, so changing
a Fuzzy Lab control does not overwrite a direct-evaluation degree. A sample may
vary at most two variables. Its fixed names must cover exactly the remaining
formula variables and cannot duplicate an axis. Each axis resolution must be
in `2..=201`; a two-dimensional grid uses the same resolution on both axes.
Generated plots and sample outputs are recomputed after loading.

## Stable-key Matrix Editor representation

`draft`, `activeCustom.editor`, `draftBase`, and pinned candidate logics use the
same portable editor representation:

```json
{
  "id": "custom-k3",
  "name": "My K3 variant",
  "values": [
    { "key": 0, "name": "F", "designated": false },
    { "key": 2, "name": "T", "designated": true },
    { "key": 1, "name": "U", "designated": false }
  ],
  "nextValueKey": 3,
  "falseValue": 0,
  "trueValue": 2,
  "matrices": {
    "not": [
      { "row": 0, "output": 2 }
    ],
    "and": [
      { "row": 0, "column": 0, "output": 0 }
    ],
    "or": [],
    "implies": [],
    "iff": []
  }
}
```

The shortened example omits most required matrix coordinates. A real snapshot
contains exactly one `NOT` entry per value and exactly one entry for every
ordered value pair in each binary matrix.

The order of `values` is the display order and the dense runtime compilation
order. Semantic references never use that position. Constants, matrix inputs,
and matrix outputs use stable `key` values. `nextValueKey` is persisted so a
deleted key cannot be reused after reopening.

An `output` of `null` is an intentional incomplete cell. Workspace drafts may
therefore be incomplete. Loading checks that every expected coordinate exists,
that no coordinate or key is duplicated, that every reference names an
existing key, and that `nextValueKey` remains monotonic. It does not fill or
repair incomplete draft cells.

## Active custom semantics versus draft

The Matrix Editor draft and active custom runtime source are separate:

```json
{
  "draftRevision": 12,
  "activeCustom": {
    "revision": 9,
    "editor": {}
  }
}
```

This represents an applied revision 9 and newer unapplied draft revision 12.
After loading:

- Workbench `custom` semantics are compiled from `activeCustom.editor`;
- Matrix Editor reopens `draft` exactly, including incomplete cells;
- `activeRevision` remains 9 and `draftRevision` remains 12; and
- the UI reports `unappliedChanges`.

The active revision may not be newer than the draft revision. If both revision
numbers are equal, their editor snapshots must also be equal. The active
snapshot must compile into a valid finite runtime logic before the workspace
can be committed.

`draftBase` retains the complete finite definition used as the draft's
synthesis comparison/base context when one exists. It is validated and
recompiled on load.

## State deliberately not persisted

The workspace does not treat derived results as semantic authority. It omits:

- evaluations and evaluation traces;
- validity and equivalence results or witnesses;
- truth-table pages;
- algebra-property analysis and Logic Diff results;
- fuzzy sample arrays and rendered plots;
- active synthesis workers, DFS stacks, progress counters, and unpinned
  candidates; and
- focus, hover, open popovers, and other transient widget state.

These results are recomputed from formulas, selected semantics, assignments,
editor definitions, and saved analysis configuration. Opening or creating a
workspace cancels and removes the current in-process synthesis job.

## Transactional loading

Opening a workspace follows this order:

1. require a `.tinylogic` path and regular file;
2. inspect and bound its size;
3. read at most the configured limit plus one byte;
4. parse the format/version header;
5. verify `format` and `schemaVersion`;
6. deserialize the complete version-1 schema;
7. validate authoring limits and references;
8. restore and structurally validate all stable-key editor snapshots;
9. compile and validate active custom, draft-base, and pinned complete logics;
10. construct the complete candidate session; and
11. acquire both desktop state locks and commit it.

Any failure before the final commit leaves the currently open workspace and
active custom semantics unchanged. Malformed JSON, an incorrect format ID, a
newer schema, a dangling matrix output, or an invalid runtime definition
cannot partially replace the live session.

## File and structural limits

The version-1 implementation enforces these conservative bounds:

| Item | Limit |
|---|---:|
| `.tinylogic` file | 16 MiB |
| `.tinylogic-logic` file | 4 MiB |
| Each formula | 256 KiB UTF-8 |
| General text field or variable name | 4 KiB UTF-8 |
| Named finite/Boolean assignments | 4,096 |
| Named fuzzy assignments | 4,096 |
| Fixed fuzzy sample assignments | 4,096 |
| Pinned candidates | 64 |
| Finite truth values | 256 |
| Fuzzy varying variables | 2 |
| Fuzzy resolution per axis | 201 |

Persisted synthesis limits are also bounded: 100,000,000 search nodes,
100,000,000 semantic rows, 10,000 configured stored results, and 1,000,000,000
naive possibilities. These validation bounds protect file loading; the normal
synthesis engine may apply stricter operational limits.

## Safe atomic-style sibling replacement

Save never truncates the destination before the replacement is ready:

1. the complete workspace or portable logic is serialized and size-checked;
2. a uniquely named temporary sibling is created with exclusive creation;
3. bytes are written through a buffer, flushed, and synchronized to the file;
4. for a new destination, the sibling is renamed into place;
5. for an existing destination, the old file is moved to a sibling recovery
   name, the completed temporary file is renamed into place, and the old file
   is restored if replacement fails; and
6. the recovery sibling is removed after a successful replacement.

This provides atomic rename behavior where the platform permits it and a
recoverable replacement sequence on Windows. A valid existing file is never
opened with truncation before the new content has been produced.

`Save` requires an existing workspace path. `Save As` chooses and records a
new `.tinylogic` path only after the write succeeds. Failed saves do not update
the session's saved authoring state or current path.

## Portable `.tinylogic-logic` files

A standalone finite logic uses this envelope:

```json
{
  "format": "tinylogic-logic",
  "schemaVersion": 1,
  "appVersion": "0.1.2",
  "logic": {}
}
```

`logic` is the same stable-key representation described above. Export requires
the current draft to compile successfully. Import performs format, version,
size, structural editor, and complete runtime validation before replacing the
draft. A successful import increments the draft revision and opens the logic
as an unapplied editable draft. It never silently replaces the active custom
runtime logic; the user must choose **Apply custom logic** separately.

## Compatibility policy

Version 1 has no implicit migrations:

- format IDs are exact and case-sensitive;
- `.tinylogic` and `.tinylogic-logic` schemas are independent even though they
  share the portable editor shape;
- a future/higher schema produces a newer-version error;
- an unsupported older schema produces an unsupported-version error;
- unknown top-level version-1 structure is rejected rather than silently
  reinterpreted; and
- `appVersion` does not authorize schema changes.

Future backward compatibility should be implemented as an explicit
`schemaVersion` dispatch and migration into the current validated candidate
session. New fields must not be added under version 1 when their absence or
meaning would be ambiguous to existing readers.
