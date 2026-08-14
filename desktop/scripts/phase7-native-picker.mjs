import { spawn, spawnSync } from "node:child_process";
import { chmod, copyFile, mkdir, readFile, unlink, writeFile } from "node:fs/promises";
import { unlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { createHash, randomUUID } from "node:crypto";
import { constants as fsConstants } from "node:fs";
import { dirname, join, resolve } from "node:path";
import process from "node:process";

const executable = resolve(process.argv[2] ?? "");
const reportPath = resolve(process.argv[3] ?? "work/evidence/phase7/native-picker/installed-picker.json");
const fixtureRoot = resolve(process.argv[4] ?? "work/evidence/phase7/native-picker/files with spaces Ł3");
const dialogScript = resolve("scripts/windows-file-dialog.ps1");
const port = Number(process.env.TINYLOGIC_CDP_PORT ?? 9360);
const delay = (ms) => new Promise((done) => setTimeout(done, ms));
const testedFormula = "(p ∧ q) → ¬r";
const replacementFormula = "p → q";
const testRunId = randomUUID();
const testOwnedPaths = new Set();

function assert(condition, message) { if (!condition) throw new Error(message); }
function isAlive(pid) { try { process.kill(pid, 0); return true; } catch { return false; } }
function sha256(bytes) { return createHash("sha256").update(bytes).digest("hex").toUpperCase(); }

async function connect() {
  let targets;
  for (let attempt = 0; attempt < 240; attempt += 1) {
    try {
      targets = await fetch(`http://127.0.0.1:${port}/json`).then((response) => response.json());
      if (targets.some((item) => item.type === "page" && item.title.includes("TinyLogic"))) break;
    } catch { /* starting */ }
    await delay(50);
  }
  const target = targets?.find((item) => item.type === "page" && item.title.includes("TinyLogic"));
  if (!target) throw new Error("installed TinyLogic CDP target was not found");
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((open, reject) => {
    socket.addEventListener("open", open, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let id = 0;
  const pending = new Map();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    const request = pending.get(message.id);
    if (!request) return;
    pending.delete(message.id);
    if (message.error) request.reject(new Error(message.error.message));
    else request.resolve(message.result);
  });
  const call = (method, params = {}) => new Promise((resolveCall, rejectCall) => {
    const requestId = ++id;
    pending.set(requestId, { resolve: resolveCall, reject: rejectCall });
    socket.send(JSON.stringify({ id: requestId, method, params }));
  });
  const evaluate = async (expression) => {
    const result = await call("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  };
  return { socket, evaluate };
}

async function waitFor(evaluate, expression, description, timeoutMs = 15_000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try { if (await evaluate(expression)) return; } catch { /* rendering */ }
    await delay(40);
  }
  throw new Error(`Timed out waiting for ${description}`);
}

async function clickButton(evaluate, label, prefix = false) {
  const result = await evaluate(`(() => {
    const normalized = (value) => String(value ?? "").replace(/\\s+/g, " ").trim();
    const expected = ${JSON.stringify(label)};
    const button = [...document.querySelectorAll("button")].find((item) => {
      const text = normalized(item.textContent);
      return item.getClientRects().length > 0 && !item.disabled && (${prefix ? "text.startsWith(expected)" : "text === expected"});
    });
    button?.click(); return button !== undefined;
  })()`);
  assert(result, `button not found: ${label}`);
}

async function openMore(evaluate) {
  const result = await evaluate(`(() => {
    const summary = document.querySelector('summary[aria-label="More file actions"]');
    summary?.click(); return summary !== null;
  })()`);
  assert(result, "More file actions was not found");
}

async function setFormula(evaluate, formula) {
  const observed = await evaluate(`(() => {
    const input = document.querySelector("#formula-source");
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(input, ${JSON.stringify(formula)});
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return input.value;
  })()`);
  assert(observed === formula, "formula input did not round-trip");
  await waitFor(evaluate, "document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null", "dirty indicator");
  return observed;
}

function chooseNative(pid, action, path = "") {
  const args = ["-NoProfile", "-File", dialogScript, "-ProcessId", String(pid), "-Action", action];
  let pathFile = null;
  if (path) {
    pathFile = join(tmpdir(), `tinylogic-dialog-path-${pid}.txt`);
    writeFileSync(pathFile, path, "utf8");
    args.push("-PathFile", pathFile, "-FileNameOnly");
  }
  const result = spawnSync("powershell.exe", args, { encoding: "utf8", windowsHide: true, timeout: 25_000 });
  if (pathFile) unlinkSync(pathFile);
  if (result.status !== 0) throw new Error(`native dialog automation failed: ${result.stderr || result.stdout}`);
  return JSON.parse(result.stdout.trim());
}

async function saveAs(evaluate, pid, action, path = "") {
  await openMore(evaluate);
  await clickButton(evaluate, "Save As", true);
  if (process.env.TINYLOGIC_DIALOG_INSPECT === "1") {
    const inspection = chooseNative(pid, "inspect");
    process.stdout.write(`native-dialog-inspection ${JSON.stringify(inspection)}\n`);
    throw new Error("native dialog inspection complete");
  }
  const dialog = chooseNative(pid, action, path);
  process.stdout.write(`native-save-dialog ${JSON.stringify(dialog)}\n`);
  await waitFor(evaluate, "!document.querySelector('.file-actions button.primary').disabled", "file operation completion");
  return dialog;
}

async function openWorkspace(evaluate, pid, action, path = "") {
  await clickButton(evaluate, "Open");
  const dialog = chooseNative(pid, action, path);
  process.stdout.write(`native-open-dialog ${JSON.stringify(dialog)}\n`);
  await waitFor(evaluate, "!document.querySelector('.file-actions button.primary').disabled", "Open completion");
  return dialog;
}

async function waitForExit(child, timeoutMs = 10_000) {
  if (child.exitCode !== null) return true;
  return Promise.race([
    new Promise((done) => child.once("exit", () => done(true))),
    delay(timeoutMs).then(() => false),
  ]);
}

await mkdir(fixtureRoot, { recursive: true });
const nativeDirectory = join(homedir(), "Documents");
const workspacePath = join(nativeDirectory, `TinyLogic Phase7 Ł3 ${testRunId}.tinylogic`);
const malformedPath = join(nativeDirectory, `TinyLogic Phase7 malformed ${testRunId}.tinylogic`);
const futurePath = join(nativeDirectory, `TinyLogic Phase7 future ${testRunId}.tinylogic`);
const readOnlyPath = join(nativeDirectory, `TinyLogic Phase7 readonly ${testRunId}.tinylogic`);
await writeFile(malformedPath, "{not-json", { encoding: "utf8", flag: "wx" });
testOwnedPaths.add(malformedPath);
await writeFile(futurePath, JSON.stringify({ format: "tinylogic-workspace", schemaVersion: 999 }), { encoding: "utf8", flag: "wx" });
testOwnedPaths.add(futurePath);

const child = spawn(executable, [], {
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
  stdio: "ignore",
  windowsHide: false,
});
const evidence = {
  executable,
  pid: child.pid,
  testedFormula,
  observedFormula: null,
  formulaUtf8Hex: Buffer.from(testedFormula, "utf8").toString("hex"),
  checkpoints: [],
};
let cdp;
let runError = null;
try {
  cdp = await connect();
  const { evaluate } = cdp;
  await waitFor(evaluate, "document.querySelector('#formula-source') !== null && document.querySelectorAll('select option').length > 1", "initialized workspace");
  await delay(500);
  const skip = await evaluate(`(() => { const button = [...document.querySelectorAll("button")].find((item) => item.textContent.trim() === "Skip"); button?.click(); return button !== undefined; })()`);
  if (skip) await delay(100);

  evidence.observedFormula = await setFormula(evaluate, testedFormula);
  const firstSaveDialog = await saveAs(evaluate, child.pid, "save", workspacePath);
  await waitFor(evaluate, "document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') === null", "clean state after Save As");
  testOwnedPaths.add(workspacePath);
  let saved = JSON.parse(await readFile(workspacePath, "utf8"));
  assert(saved.workspace.authoring.primaryFormula === testedFormula, "Save As file did not contain tested formula");
  evidence.checkpoints.push({ name: "save-as-success", dialog: firstSaveDialog, path: workspacePath, bytes: (await readFile(workspacePath)).length });

  await setFormula(evaluate, replacementFormula);
  const overwriteDialog = await saveAs(evaluate, child.pid, "save", workspacePath);
  await waitFor(evaluate, "document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') === null", "clean state after overwrite");
  saved = JSON.parse(await readFile(workspacePath, "utf8"));
  assert(saved.workspace.authoring.primaryFormula === replacementFormula, "overwrite did not replace authoring state");
  evidence.checkpoints.push({ name: "overwrite-existing", dialog: overwriteDialog, formula: replacementFormula });
  await copyFile(workspacePath, join(fixtureRoot, "Ricerca Ł3 salvata.tinylogic"));

  await clickButton(evaluate, "New");
  await waitFor(evaluate, "document.querySelector('#formula-source').value === ''", "new workspace");
  const openDialog = await openWorkspace(evaluate, child.pid, "open", workspacePath);
  await waitFor(evaluate, `document.querySelector('#formula-source').value === ${JSON.stringify(replacementFormula)}`, "restored formula");
  evidence.checkpoints.push({ name: "open-success", dialog: openDialog, restoredFormula: replacementFormula });

  const cancelDialog = await openWorkspace(evaluate, child.pid, "cancel");
  assert(await evaluate(`document.querySelector('#formula-source').value === ${JSON.stringify(replacementFormula)}`), "Open cancellation changed the document");
  evidence.checkpoints.push({ name: "open-picker-cancel", dialog: cancelDialog, documentPreserved: true });

  await setFormula(evaluate, testedFormula);
  const saveCancelDialog = await saveAs(evaluate, child.pid, "cancel");
  assert(await evaluate("document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null"), "Save-As cancellation cleared dirty state");
  evidence.checkpoints.push({ name: "save-as-picker-cancel", dialog: saveCancelDialog, dirtyPreserved: true });

  await clickButton(evaluate, "Open");
  await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "Discard confirmation before malformed Open");
  await clickButton(evaluate, "Discard");
  const malformedDialog = chooseNative(child.pid, "open", malformedPath);
  await waitFor(evaluate, "!document.querySelector('.file-actions button.primary').disabled", "malformed Open completion");
  assert(await evaluate(`document.querySelector('#formula-source').value === ${JSON.stringify(testedFormula)}`), "malformed Open changed current document");
  assert(await evaluate("document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null"), "malformed Open cleared dirty state");
  evidence.checkpoints.push({ name: "malformed-open-transaction", dialog: malformedDialog, dirtyPreserved: true });

  await clickButton(evaluate, "Open");
  await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "Discard confirmation before future Open");
  await clickButton(evaluate, "Discard");
  const futureDialog = chooseNative(child.pid, "open", futurePath);
  await waitFor(evaluate, "!document.querySelector('.file-actions button.primary').disabled", "future Open completion");
  assert(await evaluate(`document.querySelector('#formula-source').value === ${JSON.stringify(testedFormula)}`), "future-schema Open changed current document");
  assert(await evaluate("document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null"), "future-schema Open cleared dirty state");
  evidence.checkpoints.push({ name: "future-schema-open-transaction", dialog: futureDialog, dirtyPreserved: true });

  await copyFile(workspacePath, readOnlyPath, fsConstants.COPYFILE_EXCL);
  testOwnedPaths.add(readOnlyPath);
  await chmod(readOnlyPath, 0o444);
  const oldReadOnlyHash = sha256(await readFile(readOnlyPath));
  const readOnlyDialog = await saveAs(evaluate, child.pid, "save", readOnlyPath);
  await delay(300);
  const readOnlyHashAfter = sha256(await readFile(readOnlyPath));
  assert(oldReadOnlyHash === readOnlyHashAfter, "failed destination changed the old file");
  assert(await evaluate("document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null"), "failed destination cleared dirty state");
  evidence.checkpoints.push({ name: "read-only-destination", dialog: readOnlyDialog, oldFilePreserved: true, dirtyPreserved: true });

  spawnSync("powershell.exe", ["-NoProfile", "-Command", `$p=Get-Process -Id ${child.pid}; [void]$p.CloseMainWindow()`], { windowsHide: true });
  await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "final unsaved dialog");
  await clickButton(evaluate, "Discard");
  assert(await waitForExit(child), "native picker harness left TinyLogic running");
  evidence.checkpoints.push({ name: "final-exit", exactPidTerminated: true });
} catch (error) {
  runError = error;
  evidence.error = error instanceof Error ? error.message : String(error);
} finally {
  try { await chmod(readOnlyPath, 0o666); } catch { /* fixture may not exist */ }
  for (const path of testOwnedPaths) {
    try { await unlink(path); } catch { /* exact test-owned file may already be absent */ }
  }
  cdp?.socket.close();
  evidence.aliveBeforeCleanup = isAlive(child.pid);
  if (evidence.aliveBeforeCleanup) spawnSync("taskkill.exe", ["/PID", String(child.pid), "/T", "/F"], { windowsHide: true });
  evidence.aliveAfterCleanup = isAlive(child.pid);
  evidence.passed = runError === null && !evidence.aliveAfterCleanup;
  await mkdir(dirname(reportPath), { recursive: true });
  await writeFile(reportPath, `${JSON.stringify(evidence, null, 2)}\n`, "utf8");
}

if (runError) throw runError;
process.stdout.write(`${JSON.stringify({ reportPath, checkpoints: evidence.checkpoints.length, passed: true })}\n`);
