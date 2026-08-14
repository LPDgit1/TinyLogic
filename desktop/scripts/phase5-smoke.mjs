import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const reportPath = resolve(process.argv[2] ?? "work/phase5-gui-smoke.json");
const screenshotPath = resolve(process.argv[3] ?? "work/tinylogic-phase5-smoke.png");
const timeoutMs = 15_000;

const delay = (milliseconds) => new Promise((resolveDelay) => setTimeout(resolveDelay, milliseconds));

async function connect() {
  const targets = await fetch(endpoint).then((response) => {
    if (!response.ok) throw new Error(`CDP endpoint returned HTTP ${response.status}`);
    return response.json();
  });
  const target = targets.find((candidate) => candidate.type === "page" && candidate.title.includes("TinyLogic"));
  if (target === undefined) throw new Error("TinyLogic CDP page target was not found");

  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolveOpen, rejectOpen) => {
    socket.addEventListener("open", resolveOpen, { once: true });
    socket.addEventListener("error", () => rejectOpen(new Error("Could not open the CDP WebSocket")), { once: true });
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

const checkpoints = [];
let cdp;

async function evaluate(expression) {
  const response = await cdp.call("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  if (response.exceptionDetails !== undefined) {
    const detail = response.exceptionDetails.exception?.description ?? response.exceptionDetails.text;
    throw new Error(`Remote evaluation failed: ${detail}`);
  }
  return response.result.value;
}

async function waitFor(expression, description, waitMs = timeoutMs, pollMs = 25) {
  const started = Date.now();
  let lastValue;
  while (Date.now() - started < waitMs) {
    lastValue = await evaluate(expression);
    if (lastValue) return lastValue;
    await delay(pollMs);
  }
  throw new Error(`Timed out waiting for ${description}; last value: ${JSON.stringify(lastValue)}`);
}

function record(name, details = {}) {
  checkpoints.push({ name, ...details });
}

async function bodyIncludes(text, description = text, waitMs = timeoutMs) {
  return waitFor(`window.__phase5Smoke.text().includes(${JSON.stringify(text)})`, description, waitMs);
}

async function click(text, { exact = true } = {}) {
  const result = await evaluate(`window.__phase5Smoke.click(${JSON.stringify(text)}, ${exact})`);
  if (!result) throw new Error(`Visible enabled button not found: ${text}`);
}

async function clickTab(text) {
  const result = await evaluate(`window.__phase5Smoke.clickTab(${JSON.stringify(text)})`);
  if (!result) throw new Error(`Main tab not found: ${text}`);
}

async function openExample(title) {
  await click("Examples");
  await bodyIncludes("Examples Gallery");
  await click(title, { exact: false });
}

async function screenshot() {
  const capture = await cdp.call("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
  mkdirSync(dirname(screenshotPath), { recursive: true });
  writeFileSync(screenshotPath, Buffer.from(capture.data, "base64"));
}

async function installHelpers() {
  await evaluate(`(() => {
    const normalized = (value) => String(value ?? "").replace(/\\s+/g, " ").trim();
    const visible = (element) => element instanceof HTMLElement && element.getClientRects().length > 0;
    const buttons = () => [...document.querySelectorAll("button")].filter(visible);
    const nativeValue = (element, value) => {
      const prototype = element instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : element instanceof HTMLSelectElement
          ? HTMLSelectElement.prototype
          : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(prototype, "value").set.call(element, value);
    };
    const dispatchValue = (element, value, eventName) => {
      nativeValue(element, value);
      element.dispatchEvent(new Event(eventName, { bubbles: true }));
    };
    window.__phase5Smoke = {
      text: () => normalized(document.body.innerText),
      visible,
      click: (text, exact = true) => {
        const expected = normalized(text);
        const button = buttons().find((candidate) => {
          const actual = normalized(candidate.textContent);
          return !candidate.disabled && (exact ? actual === expected : actual.includes(expected));
        });
        if (button === undefined) return false;
        button.scrollIntoView({ block: "center" });
        button.click();
        return true;
      },
      clickTab: (text) => {
        const expected = normalized(text);
        const button = [...document.querySelectorAll(".main-tabs > button")]
          .find((candidate) => normalized(candidate.textContent) === expected);
        if (button === undefined) return false;
        button.click();
        return true;
      },
      setText: (selector, value) => {
        const element = document.querySelector(selector);
        if (!(element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement)) return false;
        dispatchValue(element, value, "input");
        return true;
      },
      setSelect: (selector, option) => {
        const element = document.querySelector(selector);
        if (!(element instanceof HTMLSelectElement)) return false;
        const requested = normalized(option);
        const match = [...element.options].find((candidate) =>
          candidate.value === option || normalized(candidate.textContent) === requested || normalized(candidate.textContent).startsWith(requested),
        );
        if (match === undefined) return false;
        dispatchValue(element, match.value, "change");
        return true;
      },
      setSelectByLabel: (labelText, option) => {
        const expected = normalized(labelText);
        const label = [...document.querySelectorAll("label")]
          .filter(visible)
          .find((candidate) => normalized(candidate.childNodes[0]?.textContent).startsWith(expected)
            || normalized(candidate.textContent).startsWith(expected));
        const element = label?.querySelector("select");
        if (!(element instanceof HTMLSelectElement)) return false;
        const requested = normalized(option);
        const match = [...element.options].find((candidate) =>
          candidate.value === option || normalized(candidate.textContent) === requested || normalized(candidate.textContent).startsWith(requested),
        );
        if (match === undefined) return false;
        dispatchValue(element, match.value, "change");
        return true;
      },
      setCheckbox: (labelText, checked) => {
        const expected = normalized(labelText);
        const label = [...document.querySelectorAll("label")]
          .filter(visible)
          .find((candidate) => normalized(candidate.textContent).includes(expected));
        const element = label?.querySelector('input[type="checkbox"]');
        if (!(element instanceof HTMLInputElement)) return false;
        if (element.checked !== checked) element.click();
        return true;
      },
      press: (selector, key, modifiers = {}) => {
        const element = selector === "window" ? window : document.querySelector(selector);
        if (element === null) return false;
        element.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...modifiers }));
        return true;
      },
      activeTab: () => document.querySelector(".main-tabs > button.active")?.textContent.trim() ?? null,
      mainTabCount: () => document.querySelectorAll(".main-tabs > button").length,
      selectedSemantics: () => document.querySelector(".logic-picker select")?.selectedOptions[0]?.textContent.trim() ?? null,
      selectedSemanticsValue: () => document.querySelector(".logic-picker select")?.value ?? null,
      selectValue: (selector) => document.querySelector(selector)?.value ?? null,
      count: (selector) => document.querySelectorAll(selector).length,
      buttonExists: (text) => buttons().some((button) => !button.disabled && normalized(button.textContent) === normalized(text)),
      clickFirstPrefix: (prefix) => {
        const button = buttons().find((candidate) => !candidate.disabled && normalized(candidate.textContent).startsWith(normalized(prefix)));
        if (button === undefined) return false;
        button.click();
        return true;
      },
      snapshot: () => ({
        title: document.title,
        activeTab: document.querySelector(".main-tabs > button.active")?.textContent.trim() ?? null,
        semantics: document.querySelector(".logic-picker select")?.selectedOptions[0]?.textContent.trim() ?? null,
        body: normalized(document.body.innerText).slice(0, 4000),
      }),
    };
    return true;
  })()`);
}

async function run() {
  cdp = await connect();
  await cdp.call("Runtime.enable");
  await cdp.call("Page.enable");
  await installHelpers();

  await bodyIncludes("TinyLogic Laboratory", "application initialization");
  const tabCount = await evaluate("window.__phase5Smoke.mainTabCount()");
  if (tabCount !== 7) throw new Error(`Expected seven main tabs, got ${tabCount}`);
  record("production-shell", { tabCount, title: cdp.target.title });

  for (const [kind, source] of [
    ["unicode", "(p → q) ∧ ¬q"],
    ["latex", "(p \\to q) \\land \\neg q"],
    ["ascii", "(p -> q) & !q"],
  ]) {
    const changed = await evaluate(`window.__phase5Smoke.setText("#formula-source", ${JSON.stringify(source)})`);
    if (!changed) throw new Error("Formula textarea is unavailable");
    await bodyIncludes("Interpreted as: ((p -> q) & (!q))", `${kind} canonical interpretation`);
    record(`${kind}-formula-canonicalization`, { source, canonical: "((p -> q) & (!q))" });
  }

  await evaluate(`(() => {
    const input = document.querySelector("#formula-source");
    input.focus();
    input.setSelectionRange(input.value.length, input.value.length);
    return true;
  })()`);
  await click("NAND");
  await bodyIncludes("Derived expansion: NAND = !(a & b)", "visible NAND expansion");
  record("derived-macro", { expansion: "NAND = !(a & b)" });

  await openExample("Evaluation Trace example");
  await bodyIncludes("Evaluation Trace", "example-generated evaluation trace");
  const traceSteps = await evaluate("window.__phase5Smoke.count('.trace-view li')");
  if (traceSteps < 3) throw new Error(`Expected a nontrivial trace, got ${traceSteps} steps`);
  const traceSemantics = await evaluate("window.__phase5Smoke.selectedSemantics()");
  if (!traceSemantics?.includes("K3")) throw new Error(`Trace example did not select K3: ${traceSemantics}`);
  record("evaluation-trace-example", { traceSteps, semantics: traceSemantics });

  const traceCellClicked = await evaluate("window.__phase5Smoke.clickFirstPrefix('Inspect ')");
  if (!traceCellClicked) throw new Error("No finite trace matrix-cell action was available");
  await waitFor("window.__phase5Smoke.activeTab() === 'Logic Lab' && window.__phase5Smoke.count('.trace-cell') > 0", "trace-to-matrix navigation");
  record("trace-to-matrix", { destination: "Logic Lab", highlightedCells: await evaluate("window.__phase5Smoke.count('.trace-cell')") });

  await openExample("K3 excluded-middle failure");
  await bodyIncludes("NOT VALID", "K3 validity counterexample");
  await click("Explore counterexample");
  await waitFor("window.__phase5Smoke.activeTab() === 'Workbench' && window.__phase5Smoke.text().includes('Evaluation Trace')", "witness-to-workbench trace");
  const showRowClicked = await evaluate("window.__phase5Smoke.clickFirstPrefix('Show highlighted truth-table row')");
  if (!showRowClicked) throw new Error("Highlighted witness-row navigation was unavailable");
  await waitFor("window.__phase5Smoke.activeTab() === 'Truth Table' && window.__phase5Smoke.count('.highlighted-witness-row') === 1", "highlighted witness truth-table row");
  await click("Load + trace");
  await waitFor("window.__phase5Smoke.activeTab() === 'Workbench' && window.__phase5Smoke.text().includes('Evaluation Trace')", "truth-table-row-to-trace navigation");
  record("counterexample-navigation", { highlightedRowCount: 1, returnedTrace: true });

  await clickTab("Compare");
  await click("Compare structures");
  await waitFor("window.__phase5Smoke.count('.logic-diff') === 1 && window.__phase5Smoke.text().includes('DIFFERS')", "K3 vs LP structured Logic Diff");
  const diffSummary = await evaluate(`(() => ({
    designationRows: document.querySelectorAll('.logic-diff tr.difference').length,
    operatorSections: document.querySelectorAll('.logic-diff .operator-diffs details').length,
    heading: document.querySelector('.logic-diff h3')?.textContent.trim(),
  }))()`);
  if (diffSummary.operatorSections !== 5) throw new Error(`Expected five operator diff sections, got ${diffSummary.operatorSections}`);
  record("logic-diff", diffSummary);

  if (await evaluate("window.__phase5Smoke.buttonExists('Advanced mode')")) {
    await click("Advanced mode");
    await waitFor("!window.__phase5Smoke.text().includes('Diagnostics:')", "normal mode disclosure");
  }
  await click("Normal mode");
  await bodyIncludes("Diagnostics:", "advanced diagnostics");
  record("advanced-mode", { diagnosticsVisible: true });
  await evaluate("window.__phase5Smoke.press('window', 'k', { ctrlKey: true })");
  await bodyIncludes("Command Palette");
  await evaluate("window.__phase5Smoke.setText('input[aria-label=\"Search commands\"]', 'Analyze current logic')");
  await evaluate("window.__phase5Smoke.press('input[aria-label=\"Search commands\"]', 'Enter')");
  await waitFor("window.__phase5Smoke.activeTab() === 'Logic Lab' && window.__phase5Smoke.text().includes('Binary operations')", "Ctrl+K Analyze current logic");
  record("command-palette", { invoked: "Analyze current logic" });

  const inspectCellsClicked = await evaluate("window.__phase5Smoke.clickFirstPrefix('Inspect cells')");
  if (!inspectCellsClicked) throw new Error("No failed-property matrix navigation action was available");
  await waitFor("window.__phase5Smoke.activeTab() === 'Logic Lab' && window.__phase5Smoke.count('.trace-cell') > 0", "property witness cell highlighting");
  record("property-to-matrix", { highlightedCells: await evaluate("window.__phase5Smoke.count('.trace-cell')") });

  await openExample("Clone and modify K3");
  await waitFor("window.__phase5Smoke.activeTab() === 'Matrix Editor' && window.__phase5Smoke.text().includes('Definition valid')", "K3 editor clone");
  await click("Apply custom logic");
  await waitFor("window.__phase5Smoke.activeTab() === 'Workbench' && window.__phase5Smoke.selectedSemanticsValue().startsWith('custom')", "custom activation");
  const activeCustomSelection = await evaluate("window.__phase5Smoke.selectedSemanticsValue()");
  await clickTab("Matrix Editor");
  await click("AND");
  const changedDraftCell = await evaluate(`(() => {
    const select = document.querySelector('#and-2-1');
    if (!(select instanceof HTMLSelectElement)) return false;
    const replacement = [...select.options].find((option) => option.value !== '' && option.value !== select.value);
    if (replacement === undefined) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(select, replacement.value);
    select.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  if (!changedDraftCell) throw new Error("Could not modify a K3 AND draft cell");
  await bodyIncludes("Unapplied changes", "draft/active revision separation");
  const stillSelected = await evaluate("window.__phase5Smoke.selectedSemanticsValue()");
  if (stillSelected !== activeCustomSelection) throw new Error("Editing the draft changed the active custom selection");
  record("draft-active-separation", { activeSelection: stillSelected, unapplied: true });

  await openExample("Clone and modify K3");
  await waitFor("window.__phase5Smoke.activeTab() === 'Matrix Editor' && window.__phase5Smoke.text().includes('Definition valid')", "K3 cancellation draft");
  const expandedCancellationDraft = await evaluate(`(async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    for (const name of ['A', 'B']) await invoke('editor_add_value', { name });
    let snapshot = await invoke('editor_snapshot');
    const falseKey = snapshot.values[0].key;
    let filled = 0;
    for (const operator of ['not', 'and', 'or', 'implies']) {
      for (const cell of snapshot.matrices[operator]) {
        if (cell.output === falseKey) continue;
        await invoke('editor_set_cell', {
          operator,
          row: cell.row,
          column: cell.column ?? null,
          output: falseKey,
        });
        filled += 1;
      }
    }
    snapshot = await invoke('editor_snapshot');
    let cleared = 0;
    for (const cell of snapshot.matrices.iff) {
      const output = cell.row === cell.column ? cell.row : null;
      if (cell.output === output) continue;
      await invoke('editor_set_cell', {
        operator: 'iff',
        row: cell.row,
        column: cell.column,
        output,
      });
      if (output === null) cleared += 1;
    }
    snapshot = await invoke('editor_snapshot');
    return { valueCount: snapshot.values.length, filled, cleared };
  })()`);
  if (expandedCancellationDraft.valueCount !== 5) throw new Error("Could not prepare a five-valued cancellable draft");
  await cdp.call("Page.reload", { ignoreCache: true });
  await delay(1_000);
  await installHelpers();
  await bodyIncludes("TinyLogic Laboratory", "application reload after cancellation setup");
  await clickTab("Matrix Editor");
  await waitFor("window.__phase5Smoke.text().includes('5 values')", "five-valued editor snapshot");
  const iffTabClicked = await evaluate(`(() => {
    const button = document.querySelectorAll('.editor-shell .subtabs button')[4];
    if (!(button instanceof HTMLButtonElement)) return false;
    button.click();
    return true;
  })()`);
  if (!iffTabClicked) throw new Error("Could not select the Matrix Editor IFF table");
  await waitFor(`(() => {
    const editor = document.querySelector('.editor-shell');
    const cells = [...document.querySelectorAll('.matrix-scroll select')];
    return editor?.getAttribute('aria-busy') === 'false' && cells.length === 25 && cells.filter((cell) => cell.value === '').length === 20;
  })()`, "20 missing five-valued IFF cells");
  await click("Synthesize missing cells");
  await waitFor("window.__phase5Smoke.activeTab() === 'Synthesis'", "five-valued IFF synthesis panel");
  await click("Normal mode");
  await bodyIncludes("Effective-space safety limit", "advanced synthesis budgets");
  if (!await evaluate("window.__phase5Smoke.setSelectByLabel('Operator', 'IFF')")) throw new Error("Could not select IFF synthesis");
  if (!await evaluate("window.__phase5Smoke.setSelectByLabel('Two-sided identity', 'None')")) throw new Error("Could not clear IFF identity");
  if (!await evaluate("window.__phase5Smoke.setSelectByLabel('Two-sided absorber', 'None')")) throw new Error("Could not clear IFF absorber");
  await evaluate("window.__phase5Smoke.setCheckbox('Associative', true)");
  await evaluate("window.__phase5Smoke.setCheckbox('Idempotent', true)");
  await evaluate("window.__phase5Smoke.setText('.budget-grid label:nth-child(3) input', '128')");
  await evaluate("window.__phase5Smoke.setText('.budget-grid label:nth-child(4) input', '100000000')");
  await click("Estimate");
  await bodyIncludes("9.765.625", "bounded five-valued cancellation estimate");
  await click(await evaluate("window.__phase5Smoke.buttonExists('Synthesize missing cells') ? 'Synthesize missing cells' : 'Restart synthesis'"));
  await waitFor("window.__phase5Smoke.buttonExists('Cancel')", "visible synthesis cancellation control", 5_000, 1);
  await click("Cancel");
  await bodyIncludes("Search cancelled locally", "cancelled synthesis job");
  const cancelledJobLabel = await evaluate("document.querySelector('#progress-heading')?.parentElement?.querySelector('.eyebrow')?.textContent.trim() ?? null");
  await click("Restart synthesis");
  await waitFor(`document.querySelector('#progress-heading')?.parentElement?.querySelector('.eyebrow')?.textContent.trim() !== ${JSON.stringify(cancelledJobLabel)}`, "deterministic synthesis restart", 5_000, 1);
  if (await evaluate("window.__phase5Smoke.buttonExists('Cancel')")) {
    await click("Cancel");
    await bodyIncludes("Search cancelled locally", "restarted job terminal cancellation");
  } else {
    await waitFor("!window.__phase5Smoke.text().includes('running')", "restarted synthesis terminal state", 30_000);
  }
  record("synthesis-cancel-restart", { cancelled: true, restarted: true, target: "five-valued K3-derived IFF", ...expandedCancellationDraft });

  await openExample("Synthesize classical AND");
  await waitFor(`window.__phase5Smoke.activeTab() === 'Synthesis'
    && window.__phase5Smoke.text().includes('Source draft: Classical propositional logic')
    && document.querySelector('.configuration-grid select')?.value === 'and'
    && window.__phase5Smoke.buttonExists('Estimate')`, "classical AND synthesis example");
  await click("Estimate");
  await waitFor("window.__phase5Smoke.count('#estimate-heading + .metric-grid > div') === 6", "synthesis estimate");
  const estimateValues = await evaluate(`(() => Object.fromEntries([...document.querySelectorAll('#estimate-heading + .metric-grid > div')].map((row) => [row.querySelector('dt')?.textContent.trim(), row.querySelector('dd')?.textContent.trim()])))()`);
  if (estimateValues["Missing cells"] !== "4") throw new Error(`Expected four missing classical AND cells, got ${estimateValues["Missing cells"]}`);
  record("synthesis-estimate", estimateValues);

  await click("Synthesize missing cells");
  await waitFor("window.__phase5Smoke.text().toLocaleLowerCase().includes('unique class 1') && window.__phase5Smoke.buttonExists('Open in Matrix Editor')", "classical AND candidate", 30_000);
  const synthesisProgress = await evaluate(`(() => Object.fromEntries([...document.querySelectorAll('#progress-heading + span, #progress-heading')].map((node, index) => [String(index), node.textContent.trim()])))()`);
  record("synthesis-candidate", { candidateVisible: true, progress: synthesisProgress });

  await click("Open in Matrix Editor");
  await waitFor("window.__phase5Smoke.activeTab() === 'Matrix Editor' && window.__phase5Smoke.count('.synthesized-cell') === 4", "candidate import and synthesized-cell marking");
  const reorderClicked = await evaluate(`(() => {
    const button = document.querySelector('button[aria-label="Move F down"]');
    if (!(button instanceof HTMLButtonElement) || button.disabled) return false;
    button.click();
    return true;
  })()`);
  if (!reorderClicked) throw new Error("Could not reorder candidate truth values");
  await bodyIncludes("Unapplied changes", "reordered candidate remains unapplied");
  const synthesizedAfterReorder = await evaluate("window.__phase5Smoke.count('.synthesized-cell')");
  if (synthesizedAfterReorder !== 4) throw new Error(`Synthesized coordinates were not stable after reorder: ${synthesizedAfterReorder}`);
  record("candidate-stable-identity", { synthesizedCellsAfterReorder: synthesizedAfterReorder });

  await click("Apply custom logic");
  await waitFor("window.__phase5Smoke.activeTab() === 'Workbench' && window.__phase5Smoke.selectedSemanticsValue().startsWith('custom')", "candidate application through normal custom path");
  await evaluate("window.__phase5Smoke.press('window', 'k', { ctrlKey: true })");
  await evaluate("window.__phase5Smoke.setText('input[aria-label=\"Search commands\"]', 'Analyze current logic')");
  await evaluate("window.__phase5Smoke.press('input[aria-label=\"Search commands\"]', 'Enter')");
  await waitFor("window.__phase5Smoke.activeTab() === 'Logic Lab' && window.__phase5Smoke.text().includes('Binary operations')", "candidate algebra analysis");
  record("candidate-activation-analysis", { normalActivationPath: true, analysisVisible: true });

  await screenshot();
  const finalSnapshot = await evaluate("window.__phase5Smoke.snapshot()");
  return { status: "passed", endpoint, target: cdp.target, checkpoints, finalSnapshot, screenshotPath };
}

let report;
try {
  report = await run();
} catch (error) {
  if (cdp !== undefined) {
    try {
      await screenshot();
    } catch {
      // Preserve the original smoke failure.
    }
  }
  report = {
    status: "failed",
    endpoint,
    checkpoints,
    error: error instanceof Error ? error.stack : String(error),
    screenshotPath,
  };
}

mkdirSync(dirname(reportPath), { recursive: true });
writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
if (cdp !== undefined) cdp.socket.close();
console.log(JSON.stringify(report, null, 2));
if (report.status !== "passed") process.exitCode = 1;
