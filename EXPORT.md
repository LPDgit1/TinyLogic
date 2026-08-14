# TinyLogic export formats

TinyLogic distinguishes saving from exporting:

- **Save** writes a resumable `.tinylogic` workspace containing authoring
  inputs, stable Matrix Editor state, and the applied custom definition.
- **Export** creates a reading or interchange artifact: a Markdown report, a
  truth-table CSV, a fuzzy sample CSV, or a portable `.tinylogic-logic` file.

Exported reports and CSV files are derived output. They are not loaded as a
workspace and are not stored inside one. See
[WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md) for the workspace and portable-logic
schemas.

All exports are generated locally by Rust. Output uses the same safe sibling
temporary-write, flush/synchronize, and replacement path as workspace saves.

## Markdown report

**Export Report** writes a `.md` file from structured engine and session data.
It does not scrape rendered HTML, copy terminal output, or depend on a browser
representation.

The report is deterministic for the same application version, authoring
inputs, and active session state. It contains no current timestamp or random
identifier. Relevant sections are included only when their inputs are
available:

- source and canonical formula;
- selected Boolean or finite semantics;
- named assignment and evaluation result when every formula variable has an
  assignment;
- designation of finite/Boolean values;
- validity and the first canonical counterexample when the bounded query can
  run;
- raw-value equivalence and its first witness when a comparison formula is
  present;
- Matrix Editor draft validation, revision, and Apply state;
- synthesis target, selected constraints, limits, base, and pinned candidates;
  and
- fuzzy family, sample axes, resolution, fixed assignments, and sampled
  extrema when a grid is configured.

If a validity or equivalence query exceeds its query budget, the report records
that it was not computed and includes the structured error code. It does not
convert missing computation into a semantic conclusion.

Fuzzy sections always say **Sampled fuzzy analysis** and explicitly state that
the finite numerical grid is not a proof over the continuum `[0,1]`.

The command boundary is:

```text
export_markdown_report(path, authoring) -> FileWriteDto
```

`FileWriteDto` reports the final path and byte count. The output path must end
in `.md`.

## Truth-table CSV

Truth-table export has a preflight step so the UI can show scale before writing
a large file:

```text
plan_truth_table_csv_export(source, logicId, rowLimit)
    -> TruthTableCsvPlanDto
```

The plan reports:

- selected logic summary;
- canonical formula and variable order;
- complete `totalRows`;
- requested `rowLimit`;
- actual `exportedRows`; and
- whether the export will be `truncated`.

The write command is:

```text
export_truth_table_csv(path, source, logicId, rowLimit)
    -> TruthTableCsvExportDto
```

`rowLimit` is explicit and must be in `1..=1,048,576`. TinyLogic computes the
complete assignment count before opening the output. It writes
`min(totalRows, rowLimit)` rows. If the table is larger than the chosen limit,
the CSV is the canonical prefix of the table and the result returns
`truncated: true`; truncation is never hidden.

### Streaming architecture

Rust prepares the formula once and creates the Boolean or finite
`truth_table_range` cursor for `0..exportedRows`. Each row borrows the cursor's
reused assignment buffer, is encoded immediately, and is then discarded. The
desktop frontend never receives or materializes the complete table as an
array.

Memory therefore remains bounded by formula state, evaluator scratch, one
assignment, output buffering, and small metadata rather than by the number of
CSV rows. The explicit hard cap remains in force even though generation is
streamed.

### Columns and ordering

Boolean CSV columns are:

```text
<variable columns>,result
```

Finite CSV columns are:

```text
<variable columns>,result,designated
```

Variables follow the compiled formula's deterministic first-appearance order.
Rows follow TinyLogic's canonical assignment enumeration, so witnesses and CSV
rows use the same ordering convention. Boolean cells are `false` or `true`.
Finite cells use display names from the selected validated logic, and
`designated` is `false` or `true` for the result.

Fields containing commas, quotes, carriage returns, or newlines use standard
CSV quoting and doubled embedded quotes. Rows use `\n` line endings. The path
must end in `.csv`.

## Fuzzy sample CSV

Fuzzy CSV exports a bounded numerical sample, not an exhaustive continuous
truth table:

```text
export_fuzzy_sample_csv(path, source, fuzzy) -> FuzzyCsvExportDto
```

The configuration names one or two varying formula variables. Every remaining
formula variable must have a separate `sample.fixedAssignments` entry in
`[0,1]`; direct Workbench assignments do not silently substitute for the
sample controls. The selected family must be one of:

- `zadeh-kd`;
- `lukasiewicz-weak`;
- `lukasiewicz-strong`; or
- `godel`.

Sampling delegates to the validated core `FuzzySampleGrid`; the desktop layer
does not reimplement connective equations. Resolution must be in `2..=201`.
A two-axis request uses the same resolution on both axes, so the maximum output
is 40,401 sampled rows.

One-dimensional columns are:

```text
<x variable>,result
```

Two-dimensional columns are:

```text
<x variable>,<y variable>,result
```

Both axes include endpoints `0` and `1`. In two dimensions, X changes fastest
and Y changes slowest. `FuzzyCsvExportDto` reports the dimension, row count,
final path, and byte count.

These values support visualization and external numerical processing. They do
not establish fuzzy validity, equivalence, a universal minimum, or any other
claim over every real input in `[0,1]`.

## Portable custom logic export

**Export logic** writes `.tinylogic-logic`, not CSV. It preserves stable truth
value keys, their next-key counter and display order, designation, constants,
and all five matrices. The current draft must be complete and compile into a
valid finite logic before export.

Import validates the complete file and opens it as a new unapplied Matrix
Editor draft. It does not change the active custom semantics. Full schema and
compatibility details are in [WORKSPACE_FORMAT.md](WORKSPACE_FORMAT.md).

## Resource and failure behavior

- Output extensions are enforced: `.md`, `.csv`, or `.tinylogic-logic`.
- A destination directory must already exist.
- TinyLogic refuses to replace a symbolic link or non-regular output target.
- Content is written and synchronized to a temporary sibling before
  replacement.
- A failed export removes its incomplete temporary file where possible and
  leaves an existing destination recoverable.
- Truth-table row limits and fuzzy grid limits are validated before writing.
- Parse, semantics-selection, assignment, sampling, query, and filesystem
  failures return structured command errors rather than partial success.

Exporting does not clear the workspace's unsaved indicator because export is
not Save. Conversely, saving a workspace does not implicitly create or refresh
any report or CSV.
