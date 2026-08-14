import {
  mkdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, resolve } from "node:path";

const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const outputDirectory = resolve(process.argv[2] ?? "work/phase6-files-smoke");
const reportPath = resolve(process.argv[3] ?? "work/phase6-files-smoke.json");
let activeSocket;

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

async function connect() {
  const targets = await fetch(endpoint).then((response) => {
    if (!response.ok) throw new Error(`CDP endpoint returned HTTP ${response.status}`);
    return response.json();
  });
  const target = targets.find(
    (candidate) => candidate.type === "page" && candidate.title.includes("TinyLogic"),
  );
  if (target === undefined) throw new Error("TinyLogic CDP page target was not found");

  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolveOpen, rejectOpen) => {
    socket.addEventListener("open", resolveOpen, { once: true });
    socket.addEventListener(
      "error",
      () => rejectOpen(new Error("Could not open the CDP WebSocket")),
      { once: true },
    );
  });

  let messageId = 0;
  const pending = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id === undefined) return;
    const request = pending.get(message.id);
    if (request === undefined) return;
    pending.delete(message.id);
    if (message.error !== undefined) request.reject(new Error(message.error.message));
    else request.resolve(message.result);
  });

  const call = (method, params = {}) =>
    new Promise((resolveCall, rejectCall) => {
      const id = ++messageId;
      pending.set(id, { resolve: resolveCall, reject: rejectCall });
      socket.send(JSON.stringify({ id, method, params }));
    });

  return { socket, call, target };
}

async function main() {
  mkdirSync(outputDirectory, { recursive: true });
  const cdp = await connect();
  activeSocket = cdp.socket;
  await cdp.call("Runtime.enable");

  async function invoke(command, args = {}) {
    const expression = `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`;
    const response = await cdp.call("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (response.exceptionDetails !== undefined) {
      const description = response.exceptionDetails.exception?.description
        ?? response.exceptionDetails.text
        ?? `Tauri command '${command}' failed`;
      throw new Error(description);
    }
    return response.result.value;
  }

  const workspacePath = resolve(outputDirectory, "roundtrip.tinylogic");
  const logicPath = resolve(outputDirectory, "draft.tinylogic-logic");
  const markdownPath = resolve(outputDirectory, "report.md");
  const truthCsvPath = resolve(outputDirectory, "truth-table.csv");
  const fuzzyCsvPath = resolve(outputDirectory, "fuzzy-sample.csv");

  const fresh = await invoke("workspace_new");
  const clone = await invoke("editor_clone_builtin", { logicId: "classical" });
  const falseKey = clone.falseValue;
  const trueKey = clone.trueValue;
  assert(falseKey !== null && trueKey !== null, "The classical clone has no constants");

  await invoke("editor_set_cell", {
    operator: "and",
    row: falseKey,
    column: falseKey,
    output: trueKey,
  });
  const applied = await invoke("editor_use_custom");
  assert(applied.applyState === "applied", "The modified active custom logic was not applied");

  const activeBeforeSave = await invoke("evaluate_formula", {
    source: "p ∧ q",
    logicId: "custom",
    assignment: [falseKey, falseKey],
  });
  assert(activeBeforeSave.result.id === trueKey, "The active custom logic did not use the modified cell");

  const newerDraft = await invoke("editor_set_cell", {
    operator: "and",
    row: falseKey,
    column: falseKey,
    output: falseKey,
  });
  assert(newerDraft.applyState === "unappliedChanges", "The newer draft was not kept separate");

  const authoring = structuredClone(fresh.authoring);
  authoring.primaryFormula = "(p → q) ∧ ¬q";
  authoring.comparisonFormula = "p ∧ q";
  authoring.selectedSemantics = "custom";
  authoring.assignments = [
    { variable: "p", value: trueKey },
    { variable: "q", value: falseKey },
  ];
  authoring.orientation = {
    majorSection: "explore",
    workbenchTool: "evaluation",
    matrixOperator: "and",
    advancedMode: true,
  };
  authoring.fuzzy = {
    familyId: "zadeh-kd",
    assignments: [
      { variable: "p", value: 0.25 },
      { variable: "q", value: 0.8 },
    ],
    sample: {
      varyingVariables: ["p"],
      fixedAssignments: [{ variable: "q", value: 0.8 }],
      resolutionX: 11,
      resolutionY: null,
    },
  };

  const save = await invoke("workspace_save_as", { path: workspacePath, authoring });
  const portable = await invoke("portable_logic_export", { path: logicPath });
  const markdown = await invoke("export_markdown_report", { path: markdownPath, authoring });
  const truthCsv = await invoke("export_truth_table_csv", {
    path: truthCsvPath,
    source: "p ∧ q",
    logicId: "classical",
    rowLimit: 4,
  });
  const fuzzyCsv = await invoke("export_fuzzy_sample_csv", {
    path: fuzzyCsvPath,
    source: "p ∧ q",
    fuzzy: authoring.fuzzy,
  });

  await invoke("workspace_new");
  const reopened = await invoke("workspace_open", { path: workspacePath });
  const restoredDraftCell = reopened.editor.matrices.and.find(
    (cell) => cell.row === falseKey && cell.column === falseKey,
  );
  assert(reopened.editor.applyState === "unappliedChanges", "Open lost the newer draft boundary");
  assert(reopened.editor.activeRevision < reopened.editor.draftRevision, "Open lost the revision ordering");
  assert(restoredDraftCell?.output === falseKey, "Open did not restore the newer draft cell");
  assert(reopened.authoring.primaryFormula === authoring.primaryFormula, "Open lost the formula authoring state");
  assert(
    reopened.authoring.fuzzy.sample.fixedAssignments[0]?.value === 0.8,
    "Open lost the Fuzzy Lab fixed assignment",
  );

  const activeAfterOpen = await invoke("evaluate_formula", {
    source: "p ∧ q",
    logicId: "custom",
    assignment: [falseKey, falseKey],
  });
  assert(activeAfterOpen.result.id === trueKey, "Open did not restore the distinct active custom logic");

  await invoke("workspace_new");
  const imported = await invoke("portable_logic_import", { path: logicPath });
  assert(imported.applyState === "neverApplied", "Portable import applied the draft implicitly");
  assert(imported.id === reopened.editor.id, "Portable import changed the stable logic identity");

  const workspaceJson = JSON.parse(readFileSync(workspacePath, "utf8"));
  const logicJson = JSON.parse(readFileSync(logicPath, "utf8"));
  const markdownText = readFileSync(markdownPath, "utf8");
  const truthLines = readFileSync(truthCsvPath, "utf8").trimEnd().split(/\r?\n/);
  const fuzzyLines = readFileSync(fuzzyCsvPath, "utf8").trimEnd().split(/\r?\n/);

  assert(workspaceJson.format === "tinylogic-workspace", "Unexpected workspace format marker");
  assert(logicJson.format === "tinylogic-logic", "Unexpected portable format marker");
  assert(markdownText.startsWith("# TinyLogic"), "Markdown report has no TinyLogic heading");
  assert(truthLines.length === 5 && truthCsv.exportedRows === 4, "Truth CSV row count is wrong");
  assert(fuzzyLines.length === 12 && fuzzyCsv.exportedRows === 11, "Fuzzy CSV row count is wrong");

  const files = [save, portable, markdown, truthCsv, fuzzyCsv].map((entry) => ({
    path: entry.path,
    bytes: statSync(entry.path).size,
    reportedBytes: entry.bytesWritten,
  }));
  for (const file of files) {
    assert(file.bytes === file.reportedBytes && file.bytes > 0, `File size mismatch for ${file.path}`);
  }

  cdp.socket.close();
  activeSocket = undefined;
  return {
    schemaVersion: 1,
    status: "passed",
    endpoint,
    target: { title: cdp.target.title, url: cdp.target.url },
    workspaceRoundTrip: {
      activeRevision: reopened.editor.activeRevision,
      draftRevision: reopened.editor.draftRevision,
      applyState: reopened.editor.applyState,
      activeFalseAndFalse: activeAfterOpen.result.name,
      draftFalseAndFalse: restoredDraftCell.output,
      primaryFormula: reopened.authoring.primaryFormula,
      fuzzyFixedAssignment: reopened.authoring.fuzzy.sample.fixedAssignments[0],
    },
    portableImport: {
      id: imported.id,
      applyState: imported.applyState,
      valueKeys: imported.values.map((value) => value.key),
      nextValueKey: imported.nextValueKey,
    },
    exports: {
      files,
      truthRows: truthCsv.exportedRows,
      fuzzyRows: fuzzyCsv.exportedRows,
      fuzzyDimensions: fuzzyCsv.dimensions,
    },
  };
}

let report;
try {
  report = await main();
} catch (error) {
  report = {
    schemaVersion: 1,
    status: "failed",
    endpoint,
    error: error instanceof Error ? error.message : String(error),
  };
  process.exitCode = 1;
} finally {
  activeSocket?.close();
}

mkdirSync(dirname(reportPath), { recursive: true });
writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
console.log(JSON.stringify(report, null, 2));
