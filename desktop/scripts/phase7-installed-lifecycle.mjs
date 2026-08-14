import { spawn, spawnSync } from "node:child_process";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import process from "node:process";

const executable = resolve(process.argv[2] ?? "");
const reportPath = resolve(process.argv[3] ?? "work/evidence/phase7/lifecycle/installed-process.json");
const basePort = Number(process.env.TINYLOGIC_CDP_PORT ?? 9340);
const delay = (ms) => new Promise((done) => setTimeout(done, ms));
const scenarios = [];

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

function isAlive(pid) {
  try { process.kill(pid, 0); return true; } catch { return false; }
}

async function waitForExit(child, timeoutMs = 10_000) {
  if (child.exitCode !== null) return true;
  return Promise.race([
    new Promise((resolveExit) => child.once("exit", () => resolveExit(true))),
    delay(timeoutMs).then(() => false),
  ]);
}

function closeMainWindow(pid) {
  const command = `$process = Get-Process -Id ${pid} -ErrorAction Stop; if (-not $process.CloseMainWindow()) { exit 2 }`;
  const result = spawnSync("powershell.exe", ["-NoProfile", "-Command", command], {
    encoding: "utf8",
    windowsHide: true,
  });
  if (result.status !== 0) throw new Error(`CloseMainWindow failed for PID ${pid}: ${result.stderr}`);
}

function forceCleanup(pid) {
  if (!isAlive(pid)) return;
  spawnSync("taskkill.exe", ["/PID", String(pid), "/T", "/F"], {
    encoding: "utf8",
    windowsHide: true,
  });
}

async function connect(port) {
  const endpoint = `http://127.0.0.1:${port}/json`;
  let targets;
  for (let attempt = 0; attempt < 200; attempt += 1) {
    try {
      targets = await fetch(endpoint).then((response) => response.json());
      if (targets.some((item) => item.type === "page" && item.title.includes("TinyLogic"))) break;
    } catch { /* app is still starting */ }
    await delay(50);
  }
  const target = targets?.find((item) => item.type === "page" && item.title.includes("TinyLogic"));
  if (!target) throw new Error(`TinyLogic CDP target not found on port ${port}`);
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
    const result = await call("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
      userGesture: true,
    });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  };
  return { socket, evaluate };
}

async function waitFor(evaluate, expression, message, timeoutMs = 10_000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try { if (await evaluate(expression)) return; } catch { /* retry while rendering */ }
    await delay(40);
  }
  throw new Error(`Timed out waiting for ${message}`);
}

async function click(evaluate, label) {
  const clicked = await evaluate(`(() => {
    const normalized = (value) => String(value ?? "").replace(/\\s+/g, " ").trim();
    const button = [...document.querySelectorAll("button")].find((item) =>
      item.getClientRects().length > 0 && !item.disabled && normalized(item.textContent) === ${JSON.stringify(label)});
    button?.click();
    return button !== undefined;
  })()`);
  assert(clicked, `enabled visible button not found: ${label}`);
}

async function setDirtyFormula(evaluate) {
  const testedFormula = "(p ∧ q) → ¬r";
  const observedFormula = await evaluate(`(() => {
    const input = document.querySelector("#formula-source");
    const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set;
    setter.call(input, ${JSON.stringify(testedFormula)});
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return input.value;
  })()`);
  assert(observedFormula === testedFormula, "Unicode formula did not round-trip through the production editor");
  await waitFor(evaluate, "document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null", "dirty indicator");
  return {
    testedFormula,
    observedFormula,
    formulaUtf8Hex: Buffer.from(testedFormula, "utf8").toString("hex"),
  };
}

async function invoke(evaluate, command, args) {
  const result = await evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})
    .then((value) => ({ ok: true, value }), (error) => ({ ok: false, error }))`);
  if (!result.ok) throw new Error(`${command} failed: ${JSON.stringify(result.error)}`);
  return result.value;
}

async function startLongSynthesis(evaluate) {
  await invoke(evaluate, "editor_new", { id: "phase7-running", name: "Phase 7 Running Job" });
  for (const name of ["V1", "V2", "V3", "V4"]) await invoke(evaluate, "editor_add_value", { name });
  const snapshot = await invoke(evaluate, "editor_snapshot", {});
  const keys = snapshot.values.map((value) => value.key);
  const first = keys[0];
  const last = keys.at(-1);
  await invoke(evaluate, "editor_set_constant", { constant: "false", valueKey: first });
  await invoke(evaluate, "editor_set_constant", { constant: "true", valueKey: last });
  await invoke(evaluate, "editor_set_designated", { key: last, designated: true });
  for (const row of keys) {
    await invoke(evaluate, "editor_set_cell", { operator: "not", row, column: null, output: first });
  }
  for (const operator of ["or", "implies", "iff"]) {
    for (const row of keys) {
      for (const column of keys) {
        await invoke(evaluate, "editor_set_cell", { operator, row, column, output: first });
      }
    }
  }
  let fixedAndCells = 0;
  for (const row of keys) {
    for (const column of keys) {
      if (fixedAndCells >= 14) break;
      await invoke(evaluate, "editor_set_cell", { operator: "and", row, column, output: first });
      fixedAndCells += 1;
    }
  }
  const request = {
    operator: "and", commutative: false, associative: true, idempotent: false, involutive: false,
    twoSidedIdentity: null, twoSidedAbsorber: null, requiredFixedPoints: [], forbiddenFixedPoints: [],
    andDistributesOverOr: false, orDistributesOverAnd: false, absorption: false,
    deMorganAnd: false, deMorganOr: false, excludedMiddle: false, nonContradiction: false,
    modusPonens: false, contraposition: false, explosion: false,
    maxSearchNodes: 1000000, maxSemanticRows: 2000000,
    maxStoredCandidates: 1, maxNaivePossibilities: 100000000,
  };
  const started = await invoke(evaluate, "synthesis_start", { request });
  return {
    jobId: started.jobId,
    startAccepted: true,
    statusAtStart: "running",
    statusBasis: "synthesis_start creates the job in Running state before spawning its worker",
  };
}

async function runScenario(name, index, body) {
  const port = basePort + index;
  const child = spawn(executable, [], {
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` },
    stdio: "ignore",
    windowsHide: false,
  });
  const evidence = { name, pid: child.pid, startedAt: new Date().toISOString() };
  let cdp;
  try {
    assert(Number.isInteger(child.pid), "production PID was not captured");
    cdp = await connect(port);
    await waitFor(cdp.evaluate, "document.querySelector('.app-shell') !== null", "application shell");
    await waitFor(
      cdp.evaluate,
      "document.querySelector('#formula-source') !== null && document.querySelectorAll('select option').length > 1",
      "initialized workspace controls",
    );
    const skip = await cdp.evaluate(`(() => {
      const button = [...document.querySelectorAll("button")].find((item) => item.textContent.trim() === "Skip");
      button?.click(); return button !== undefined;
    })()`);
    if (skip) await delay(100);
    await delay(500);
    Object.assign(evidence, await body({ child, evaluate: cdp.evaluate }));
    evidence.status = "passed";
  } catch (error) {
    evidence.status = "failed";
    evidence.error = error instanceof Error ? error.message : String(error);
    throw error;
  } finally {
    cdp?.socket.close();
    evidence.aliveBeforeCleanup = isAlive(child.pid);
    if (evidence.aliveBeforeCleanup) forceCleanup(child.pid);
    evidence.aliveAfterCleanup = isAlive(child.pid);
    evidence.finishedAt = new Date().toISOString();
    scenarios.push(evidence);
  }
}

let runError = null;
try {
  await runScenario("clean-window-manager-close", 0, async ({ child }) => {
    closeMainWindow(child.pid);
    assert(await waitForExit(child), "clean close left the exact PID running");
    return { expectedExit: true, exactPidTerminated: true };
  });

  await runScenario("dirty-cancel", 1, async ({ child, evaluate }) => {
    const formula = await setDirtyFormula(evaluate);
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "unsaved dialog");
    await click(evaluate, "Cancel");
    await delay(200);
    assert(isAlive(child.pid), "Cancel unexpectedly terminated TinyLogic");
    assert(await evaluate("document.querySelector('[aria-label=\"Workspace has unsaved changes\"]') !== null"), "Cancel cleared dirty state");
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "second unsaved dialog");
    await click(evaluate, "Discard");
    assert(await waitForExit(child), "cleanup Discard did not terminate the exact PID");
    return { ...formula, cancelledProcessAlive: true, cleanupExitVerified: true };
  });

  await runScenario("dirty-discard", 2, async ({ child, evaluate }) => {
    const formula = await setDirtyFormula(evaluate);
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "unsaved dialog");
    await click(evaluate, "Discard");
    assert(await waitForExit(child), "Discard close left the exact PID running");
    return { ...formula, expectedExit: true, exactPidTerminated: true };
  });

  await runScenario("repeated-close", 3, async ({ child, evaluate }) => {
    await setDirtyFormula(evaluate);
    closeMainWindow(child.pid);
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelectorAll('#unsaved-workspace-heading').length === 1", "single unsaved dialog");
    assert(isAlive(child.pid), "repeated close bypassed confirmation");
    await click(evaluate, "Discard");
    assert(await waitForExit(child), "repeated-close Discard left the PID running");
    return { dialogCount: 1, reentrantExit: false, exactPidTerminated: true };
  });

  await runScenario("close-with-help-modal", 4, async ({ child, evaluate }) => {
    await setDirtyFormula(evaluate);
    await click(evaluate, "Help F1");
    await waitFor(evaluate, "document.querySelector('[role=dialog]') !== null", "Help dialog");
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "unsaved dialog replacing Help");
    assert(await evaluate("document.querySelectorAll('[role=dialog]').length === 1"), "close stacked multiple modal traps");
    await click(evaluate, "Cancel");
    assert(isAlive(child.pid), "Cancel after modal close terminated process");
    closeMainWindow(child.pid);
    await waitFor(evaluate, "document.querySelector('#unsaved-workspace-heading') !== null", "cleanup dialog");
    await click(evaluate, "Discard");
    assert(await waitForExit(child), "modal scenario cleanup left PID running");
    return { accessibleDialogCount: 1, cancelKeptAlive: true, exactPidTerminated: true };
  });

  await runScenario("close-with-synthesis-running", 5, async ({ child, evaluate }) => {
    const synthesis = await startLongSynthesis(evaluate);
    closeMainWindow(child.pid);
    assert(await waitForExit(child), "running synthesis left the exact TinyLogic PID orphaned");
    return { ...synthesis, expectedExit: true, exactPidTerminated: true };
  });
} catch (error) {
  runError = error;
} finally {
  await mkdir(dirname(reportPath), { recursive: true });
  await writeFile(reportPath, `${JSON.stringify({
    executable,
    architecture: process.arch,
    scenarios,
    passed: runError === null && scenarios.every((item) => item.status === "passed" && !item.aliveAfterCleanup),
  }, null, 2)}\n`, "utf8");
}

if (runError) throw runError;
process.stdout.write(`${JSON.stringify({ reportPath, scenarios: scenarios.length, passed: true })}\n`);
