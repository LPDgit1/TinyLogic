# TinyLogic matrix-editor model

The desktop crate contains a stable-identity adapter model and a live visual
finite-logic matrix editor. The Rust model lives in
`desktop/src-tauri/src/editor.rs`; it is intentionally separate from the
immutable `tinylogic::logic::FiniteLogic` runtime representation.

This distinction is essential:

```text
editable, transient, possibly incomplete `EditableLogic`
    -> deterministic dense compilation
`FiniteLogicDefinition`
    -> core validation
immutable executable `FiniteLogic`
    -> evaluator / Query API / Laboratory API
```

`EditableLogic` is allowed to represent work in progress. `FiniteLogic` is
complete, validated, dense, and ready for execution. Evaluators and analyses
continue to consume only the latter; GUI state never becomes a second semantic
kernel.

## Live implementation status

The following path is implemented, wired, and unit-tested:

- the Rust `EditableLogic` model and stable-key matrix operations;
- deterministic conversion to a validated `FiniteLogic`;
- cloning every built-in into an editable draft;
- structured editor errors with stable cell coordinates;
- serializable editor snapshot DTO shapes;
- all editor commands registered by the Tauri builder and exposed through the
  TypeScript invocation adapter;
- the Svelte matrix editor for draft metadata, values, designation, constants,
  reorder/remove operations, and all five operation tables;
- validation after every returned snapshot, including exact cell highlighting;
- in-memory activation of a valid draft as the selectable `custom` runtime
  logic;
- explicit active/draft revision state, synthesis-oriented clearing/import,
  trace-to-cell and property-witness navigation;
- bounded 100-snapshot Undo/Redo with transactional Rust draft restoration;
- separate draft-unapplied and workspace-unsaved indicators;
- versioned workspace persistence that retains active and draft snapshots;
- validated `.tinylogic-logic` import/export with stable keys; and
- regression tests for add/remove/rename/reorder, cloning, validation, exact
  highlighting coordinates, activation-flow state, restoration, persistence,
  and portable round trips.

`desktop/src/components/MatrixEditor.svelte` is the live screen. A user can
start an empty draft or clone a built-in, make an incomplete definition valid,
activate it, and immediately use the compiled copy in the Workbench and the
other finite-logic views. Every successful edit invalidates the previously
applied status of the draft but preserves the previously activated immutable
custom object. The selector therefore keeps stable runtime semantics until the
user explicitly applies the newer draft.

## Stable editor identity

Runtime `TruthValueId(u8)` values are dense positions. They are excellent for
table lookup but unsuitable as durable row/cell identity while a user is
reordering values.

The editor therefore uses an opaque `ValueKey(u64)`:

- keys are allocated monotonically inside one draft;
- a removed key is never reused by that draft;
- rename and reorder leave the key unchanged;
- constants, designation, matrix inputs, and matrix outputs refer to keys; and
- `raw()` exposes the numeric representation used at the DTO boundary.

Keys are local to a draft, not globally unique IDs. A new draft starts its own
counter at zero. Cloning a runtime logic initially assigns keys in its current
dense order, then allocates any new key after that initial range.

`EditableTruthValue` couples a stable key with its editable display name and
designation flag. The `values: Vec<EditableTruthValue>` order has only two
roles: it is the current visual row/column order and the order that will be
reindexed to dense runtime IDs at the next successful compilation.

Matrix meaning is stored separately in keyed maps:

```text
NOT:                   ValueKey -> Option<ValueKey>
AND/OR/IMPLIES/IFF:   (ValueKey, ValueKey) -> Option<ValueKey>
```

Consequently, moving a value in the display vector does not rewrite or
reinterpret the keyed function. Compilation builds a fresh
`ValueKey -> TruthValueId` map from the new display order, emits rows/columns
in that order, and translates every keyed output through the same map.

## Editing operations

### Create and clone

`EditableLogic::new(id, name)` creates an empty draft with no values, no
constant mappings, and empty matrices. It can remain invalid while the user
builds it.

`EditableLogic::from_logic(logic)` copies a validated runtime logic into a
complete stable-key draft. `from_builtin(logic_id)` resolves an exact built-in
ID and returns `None` for an unknown ID. Cloning copies:

- logic ID and display name;
- ordered value names and designation;
- `false` and `true` mappings; and
- every `NOT`, `AND`, `OR`, `IMPLIES`, and `IFF` cell.

Compiling an untouched clone reproduces the source logic's metadata and exact
runtime tables. The clone is independent; editing it does not mutate a built-in
singleton.

### Metadata, names, and designation

`set_id` and `set_name` replace logic metadata without prematurely rejecting
transient invalid text. `rename_value(key, name)` changes only the keyed
value's label. All matrix references, constant mappings, and designation stay
attached to the same key.

`set_designated(key, bool)` changes designation independently of the raw
value. The draft does not silently designate a new value. An empty designated
set is permitted by the core model.

Unknown keys produce `EditableLogicError::UnknownValue`; failed mutations do
not silently retarget another value.

### Add

`add_value(name)` appends one non-designated value with a fresh key. It:

- creates its incomplete unary `NOT` cell;
- expands all four binary matrices to the new complete coordinate square;
- initializes every newly introduced row/column cell to `None`; and
- preserves every pre-existing cell and output.

The method rejects a 257th value with `TooManyTruthValues` and reports the
unlikely exhaustion of the monotonic `u64` key counter separately.

### Remove

`remove_value(key)` removes the value from display order and designation,
deletes its `NOT` input and every binary row/column using it, and clears either
constant mapping when it selected the removed key.

Any surviving matrix cell whose **output** was the removed value becomes
explicitly incomplete (`None`). It is never redirected to a neighbor or to the
value that later occupies the removed dense position. This forces the user to
make the semantic choice explicitly before compilation can succeed.

### Rename and reorder

`rename_value` changes presentation only. It can temporarily produce an empty
or duplicate name; core validation reports that on compilation.

`reorder_value(key, new_position)` moves the existing keyed value in the
visual/dense-compilation vector. Positions are zero-based and must be smaller
than the current value count. The method does not rewrite keyed matrix entries,
constants, names, or designation.

The critical three-valued regression moves K3's `U` after `T`, recompiles, and
maps the resulting dense IDs back to stable keys. It verifies that:

- `false` and `true` still denote the same stable values;
- the designated set still contains the same stable values;
- every `NOT` input has the same stable output; and
- every cell of `AND`, `OR`, `IMPLIES`, and `IFF` has the same stable output.

The numeric dense IDs and physical table layout necessarily change, but the
truth functions over stable editor values do not. UI list and matrix components
must therefore use `ValueKey`, never array index, as their identity.

## Incomplete cells and constants

An editor must distinguish “this coordinate does not exist” from “this valid
coordinate is awaiting a result.” The getter APIs encode that distinction with
nested options:

```text
None             unknown input/operator/coordinate
Some(None)       existing but incomplete cell
Some(Some(key))  complete output selection
```

`unary_output` and `set_unary_output` serve primitive `NOT` only.
`binary_output` and `set_binary_output` serve `AND`, `OR`, `IMPLIES`, and
`IFF`. Passing the wrong arity yields `WrongOperatorArity`. Setters validate
row, column, and selected output keys, but deliberately accept `None` so a
visual control can clear a choice.

The syntax constants are independent optional key mappings:

- `false_value(): Option<ValueKey>`;
- `true_value(): Option<ValueKey>`; and
- `set_constant(EditableConstant::{False, True}, Option<ValueKey>)`.

Both mappings must be selected before compilation, but they may select the same
truth value if the underlying finite definition is otherwise valid. Removing a
selected value clears the affected constant rather than guessing a replacement.

## Deterministic validation and compilation

`EditableLogic::compile()` never repairs a draft. It returns the first
deterministic `EditableLogicError` or a fully validated immutable
`FiniteLogic`.

The pipeline order is:

1. reject an empty value domain;
2. map stable keys to dense `TruthValueId`s in current display order;
3. require the `false` mapping, then the `true` mapping;
4. compile `NOT` rows in current display order;
5. compile binary tables in `AND`, `OR`, `IMPLIES`, `IFF` order;
6. within each binary table, visit rows then columns in current display order;
7. build `FiniteLogicDefinition`; and
8. call `FiniteLogic::try_new`, preserving any structured core error as
   `EditableLogicError::Core`.

For a matrix coordinate, validation distinguishes:

- `MissingCell`: the required keyed coordinate is absent;
- `IncompleteCell`: the coordinate exists but has no output; and
- `DanglingCellResult`: the output key is no longer in the draft.

Each carries `EditableCellLocation { operator, row, column }`. `row` and
`column` are stable keys, with `column: None` for `NOT` and `Some(key)` for a
binary cell. The adapter converts that location to a structured matrix
coordinate, and the live UI maps it to the same stable key used by its matrix
widget. The TypeScript helpers `editorCellKey` and
`highlightedEditorCoordinate` implement that exact mapping after any reorder.

### Coordinate-space contract

`MatrixCoordinateDto.coordinateSpace` is a required discriminator. Its numeric
fields have different meanings in the two spaces:

- `editorKey` is emitted for draft `MissingCell`, `IncompleteCell`, and
  `DanglingCellResult` errors. `row` and optional `column` are stable
  `ValueKey` numbers, and `flatIndex` is absent. The editor can highlight this
  coordinate directly.
- `denseIndex` is emitted by validated-runtime table diagnostics such as a
  `FiniteLogicError::TableResultOutOfRange`. `row` and optional `column` are
  dense positions in the immutable runtime table, and `flatIndex` is present.
  They are not editor keys and must not be sent back in an edit command.

The live highlighting helper deliberately returns no editor cell for a
`denseIndex` coordinate. Consumers must branch on `coordinateSpace`; equality
of two numeric values across the spaces is accidental and carries no semantic
meaning.

Public edit operations normally prevent missing/dangling references, but the
defensive error variants keep the compilation boundary complete. Core errors
remain structured too; for example, duplicate value names are returned as
`Core(FiniteLogicError::DuplicateTruthValueName { ... })` rather than flattened
into an editor string.

## Draft revisions and immutable active custom semantics

Every editor command returns an `EditorSnapshotDto` (or, for add-value, a new
key plus the snapshot). It contains metadata, ordered keyed values, optional
constants, every keyed matrix cell, structured validation, `draftRevision`,
optional `activeRevision`, `applyState`, and an optional `compiledCustom`
summary. `applyState` is `neverApplied`, `applied`, or `unappliedChanges`.

The activation boundary is deliberately explicit:

1. compile the current draft successfully;
2. store the owned immutable `FiniteLogic` in `DesktopState`;
3. expose it as the distinct `custom` selection to evaluation, queries,
   inspection, comparison, and Laboratory commands;
4. return its summary in `compiledCustom`;
5. refresh the frontend logic list, select `custom`, and move to the Workbench;
6. retain that immutable active object when later draft mutations occur;
7. mark the newer draft as unapplied until another explicit activation; and
8. when the workspace is saved, persist the active editor source and current
   draft separately so both can be reconstructed and revalidated on load.

Activation must not mutate the built-in registry. The active custom logic is
an owned runtime object selected separately from immutable built-ins. Editing,
clearing cells, importing a synthesis candidate, renaming, or reordering the
draft never silently changes Workbench semantics.

## Apply, Save, and the two dirty states

**Apply custom logic** and **Save workspace** are independent operations:

- **Apply** compiles the current draft and makes that immutable result the
  active `custom` semantics used by Workbench and Laboratory commands. It does
  not write a file.
- **Save** writes the resumable `.tinylogic` workspace. It does not compile or
  activate a newer draft in place of the current active custom semantics.
- **Export logic** writes a complete `.tinylogic-logic` interchange file. It
  is neither Apply nor workspace Save.

The UI consequently tracks two independent states:

- **Draft has unapplied changes** means the Matrix Editor revision differs
  from the active custom revision.
- **Workspace has unsaved changes** means persistable workspace inputs differ
  from the last successful Save/Open/New state. The title adds a `●` marker.

The combinations are meaningful. Applying a draft clears the unapplied marker
but makes the workspace unsaved because its active custom source changed.
Saving a workspace clears the unsaved marker but may intentionally leave the
draft-unapplied marker: the file then contains an earlier active revision and a
newer draft. Loading that file restores the same distinction.

New, Open, and window close are protected when the workspace is unsaved. The
user can Save, Discard, or Cancel rather than losing the draft implicitly.

## Undo and Redo

The frontend retains an immutable zipper of at most 100 portable editor
snapshots. Every successful draft mutation records the previous state. A new
edit after Undo clears the redo branch. The keyboard bindings are:

```text
Undo:  Ctrl+Z
Redo:  Ctrl+Y or Ctrl+Shift+Z
```

Undo and Redo are not implemented as TypeScript-only state mutations. They
send the chosen `PortableEditorDto` through `editor_restore_snapshot`, which
validates stable keys, exact matrix coordinates, the monotonic next-key
counter, and all references before replacing the draft. Failure leaves the
current draft unchanged. Success allocates a new draft revision, clears stale
synthesis-base context, marks the workspace unsaved, and never alters the
active custom runtime object.

The history itself is session-local and bounded; it is not serialized as an
unbounded edit log. Saving persists its current draft endpoint. Opening or
creating a workspace resets history around the loaded/new snapshot.

## Synthesis, trace, and property navigation

The Matrix Editor can clear every cell of the selected primitive operation.
Cleared cells render as `Incomplete`; this state is not a truth value and a
partial draft cannot be activated. **Synthesize missing cells** opens the
Synthesis Laboratory with the same draft. Fixed cells remain constraints;
only missing cells of the chosen operator are searched, and the other
operators must be complete in the desktop workflow.

The adapter captures the editor's stable-key ordering with a synthesis job.
Opening a candidate uses `load_logic_preserving_keys`: dense candidate inputs
and outputs are projected back onto those keys, producing a new unapplied
draft. The frontend outlines imported outputs as synthesized results while
retaining missing/fixed distinction. Reordering values afterward changes only
visual/dense compilation order, not keyed semantic identity.

Pinning is separate from opening a candidate in the editor. **Pin candidate**
stores a bounded complete portable definition in workspace authoring state
without changing the draft. **Add candidate to workspace** follows the normal
candidate-to-editor path and creates a newer unapplied draft. At most 64 pins
are retained in a workspace; transient job results remain derived state.

Finite evaluation traces identify every primitive table application. For a
built-in, **Show matrix cell** opens the read-only Logic Lab. For the active
custom logic, the backend converts the active revision's dense coordinate to
stable keys and the editor highlights that exact cell. A draft may have moved
on; the mapping is taken from the immutable active revision, never inferred
from numeric equality.

Failed algebra properties retain concrete tuples and intermediate outputs.
**Inspect cells** derives the finite set of primitive applications used by the
witness and highlights them in the read-only runtime matrices. This avoids
pretending to solve the global “all formulas affected by this cell” problem.

## Practical UI scale

The core runtime and editor model support up to 256 truth values because dense
runtime IDs are `u8`. That capacity is not a promise that a literal on-screen
matrix remains usable at that size.

With `n` values, the fixed five-operator editor contains `n + 4n²` result
selectors: 150 at `n = 6`, but 262,400 at `n = 256`. The first production
matrix UI should therefore optimize clarity and direct manipulation for the
practical 2–6 value range:

- keep value names and designation visible beside row/column headers;
- edit one operator at a time with stable headers;
- make incomplete outputs visually unmistakable;
- highlight the exact structured validation coordinate;
- retain stable keyed focus/selection during rename and reorder; and
- avoid implying that visual position is semantic identity.

The live UI implements the practical 2–6-value interaction: keyed value cards,
one operator subtab at a time, scrollable sticky-headed matrices, explicit
`Incomplete` outputs, and exact invalid-cell emphasis. Larger domains remain
valid at the model/runtime boundary, but the current literal table is not
virtualized and has no filtering or general bulk-fill facility. Complete
custom definitions can be exchanged through portable logic files.

## Workspace persistence

Stable identity survives save/load. A version-1 `.tinylogic` workspace stores:

- ordered values with their exact `ValueKey`s;
- the monotonic `nextValueKey` counter;
- names, designation, and `false`/`true` mappings;
- every stable-key coordinate and output in all five matrices, including
  incomplete `null` outputs;
- the current draft revision;
- a separate complete active-custom editor snapshot and revision when one has
  been applied; and
- an optional complete synthesis base plus explicitly pinned candidates.

Loading reconstructs a candidate editor without assigning new keys. It rejects
duplicate keys, key reuse through an invalid counter, missing or duplicate
coordinates, unknown input keys, and dangling outputs. The active custom,
synthesis base, and pinned candidates are compiled through the normal core
validation boundary. Only after every check succeeds is the candidate session
committed; a failed load leaves the current editor and active semantics intact.

The workspace does not persist derived traces, truth-table pages, property
results, fuzzy sample arrays, synthesis workers, or Undo history. Those are
recomputed from the saved authoring state. The full schema, 16 MiB workspace
limit, safe sibling replacement protocol, and migration policy are documented
in [WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md).

## Portable logic import and export

`.tinylogic-logic` is the versioned interchange format for one complete custom
finite logic. It uses the same stable-key editor representation and has a
4 MiB input limit.

Export requires the current draft to compile successfully. Import performs
format, schema, size, stable-editor, and runtime validation before changing
anything. A successful import opens the definition as a newer unapplied draft
and preserves the existing active custom semantics. The user must Apply it
explicitly before Workbench semantics change.

Portable logic export does not clear the workspace-unsaved indicator, and
workspace Save does not implicitly export a standalone logic file. See
[EXPORT.md](EXPORT.md) for the Save/Export distinction and output behavior.
