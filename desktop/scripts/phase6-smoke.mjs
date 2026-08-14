import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const reportPath = resolve(process.argv[2] ?? "work/phase6-gui-smoke.json");
const screenshotPath = resolve(process.argv[3] ?? "work/tinylogic-phase6-smoke.png");
const timeoutMs = 15_000;
const tutorialPreferenceKey = "tinylogic.quickStart.preference.v1";

const externalSegments = [
  {
    name: "native-file-dialogs",
    status: "external-not-run",
    reason: "Native Windows chooser interaction is intentionally outside the CDP WebView harness.",
    scope: [
      "New/Open/Save/Save As workspace",
      "Import/Export portable logic",
      "Export Markdown report",
      "Export truth-table CSV",
      "Export fuzzy sampled CSV",
    ],
  },
];

const delay = (milliseconds) => new Promise((resolveDelay) => setTimeout(resolveDelay, milliseconds));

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

  return { socket, call, target: { title: target.title, type: target.type } };
}

const checkpoints = [];
let currentCheckpoint = "connect";
let cdp;

function begin(name) {
  currentCheckpoint = name;
}

function record(name, details = {}) {
  checkpoints.push({ name, ...details });
}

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
  let lastError;
  while (Date.now() - started < waitMs) {
    try {
      lastValue = await evaluate(expression);
      lastError = undefined;
      if (lastValue) return lastValue;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    await delay(pollMs);
  }
  const suffix = lastError === undefined
    ? `last value: ${JSON.stringify(lastValue)}`
    : `last error: ${lastError}`;
  throw new Error(`Timed out waiting for ${description}; ${suffix}`);
}

async function bodyIncludes(text, description = text, waitMs = timeoutMs) {
  return waitFor(
    `window.__phase6Smoke.text().includes(${JSON.stringify(text)})`,
    description,
    waitMs,
  );
}

async function click(text, { exact = true } = {}) {
  const mode = exact ? "exact" : "contains";
  const result = await evaluate(
    `window.__phase6Smoke.clickButton(${JSON.stringify(text)}, ${JSON.stringify(mode)})`,
  );
  if (!result) throw new Error(`Visible enabled button not found: ${text}`);
}

async function clickPrefix(text) {
  const result = await evaluate(
    `window.__phase6Smoke.clickButton(${JSON.stringify(text)}, "prefix")`,
  );
  if (!result) throw new Error(`Visible enabled button prefix not found: ${text}`);
}

async function clickArea(label) {
  const result = await evaluate(`window.__phase6Smoke.clickArea(${JSON.stringify(label)})`);
  if (!result) throw new Error(`Navigation area not found: ${label}`);
}

async function openExample(title) {
  await click("Examples");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Examples Gallery'",
    "Examples Gallery modal",
  );
  const result = await evaluate(`window.__phase6Smoke.clickExample(${JSON.stringify(title)})`);
  if (!result) throw new Error(`Bundled example not found: ${title}`);
}

async function screenshot() {
  const capture = await cdp.call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  mkdirSync(dirname(screenshotPath), { recursive: true });
  writeFileSync(screenshotPath, Buffer.from(capture.data, "base64"));
}

async function installHelpers() {
  await evaluate(`(() => {
    const normalized = (value) => String(value ?? "").replace(/\\s+/g, " ").trim();
    const visible = (element) =>
      element instanceof HTMLElement && element.getClientRects().length > 0;
    const visibleButtons = () => [...document.querySelectorAll("button")].filter(visible);
    const matches = (actual, expected, mode) => {
      const left = normalized(actual);
      const right = normalized(expected);
      if (mode === "prefix") return left.startsWith(right);
      if (mode === "contains") return left.includes(right);
      return left === right;
    };
    const nativeValue = (element, value) => {
      const prototype = element instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : element instanceof HTMLSelectElement
          ? HTMLSelectElement.prototype
          : HTMLInputElement.prototype;
      const setter = Object.getOwnPropertyDescriptor(prototype, "value")?.set;
      if (setter === undefined) return false;
      setter.call(element, value);
      return true;
    };
    const dispatchValue = (element, value, eventName) => {
      if (!nativeValue(element, value)) return false;
      element.dispatchEvent(new Event(eventName, { bubbles: true }));
      return true;
    };
    const labelCaption = (label) => {
      const clone = label.cloneNode(true);
      clone.querySelectorAll("input, select, textarea, button, small, code").forEach((node) => node.remove());
      return normalized(clone.textContent);
    };
    const labeledControl = (labelText, selector) => {
      const expected = normalized(labelText);
      const labels = [...document.querySelectorAll("label")].filter(visible);
      const label = labels.find((candidate) => {
        const caption = labelCaption(candidate);
        return caption === expected || caption.startsWith(expected);
      });
      return label?.querySelector(selector) ?? null;
    };
    const selectOption = (element, requestedOption) => {
      const requested = normalized(requestedOption);
      return [...element.options].find((option) =>
        option.value === requestedOption ||
        normalized(option.textContent) === requested ||
        normalized(option.textContent).startsWith(requested)
      );
    };
    const activeSemanticsSelect = () =>
      [...document.querySelectorAll(".formula-heading-row select, .formula-context select")]
        .find(visible) ?? null;

    window.__phase6Smoke = {
      normalized,
      visible,
      text: () => normalized(document.body.innerText),
      count: (selector) => document.querySelectorAll(selector).length,
      visibleCount: (selector) => [...document.querySelectorAll(selector)].filter(visible).length,
      clickButton: (text, mode = "exact") => {
        const button = visibleButtons().find(
          (candidate) => !candidate.disabled && matches(candidate.textContent, text, mode),
        );
        if (button === undefined) return false;
        button.scrollIntoView({ block: "center", inline: "nearest" });
        button.click();
        return true;
      },
      focusAndClickButton: (text, mode = "exact") => {
        const button = visibleButtons().find(
          (candidate) => !candidate.disabled && matches(candidate.textContent, text, mode),
        );
        if (button === undefined) return false;
        button.scrollIntoView({ block: "center", inline: "nearest" });
        button.focus();
        button.click();
        return true;
      },
      buttonExists: (text, mode = "exact") => visibleButtons().some(
        (button) => !button.disabled && matches(button.textContent, text, mode),
      ),
      clickArea: (label) => {
        const expected = normalized(label);
        const button = [...document.querySelectorAll(".navigation .rail button")]
          .filter(visible)
          .find((candidate) => normalized(candidate.querySelector("span")?.textContent) === expected);
        if (button instanceof HTMLButtonElement) {
          button.click();
          return true;
        }
        const compact = [...document.querySelectorAll(".navigation .compact select")].find(visible);
        if (!(compact instanceof HTMLSelectElement)) return false;
        const option = [...compact.options].find(
          (candidate) => normalized(candidate.textContent) === expected,
        );
        return option === undefined ? false : dispatchValue(compact, option.value, "change");
      },
      activeSection: () => document.querySelector(".workspace")?.id.replace(/^panel-/, "") ?? null,
      navGroups: () => [...document.querySelectorAll(".navigation .rail > section > h2")]
        .map((heading) => normalized(heading.textContent)),
      compactNavGroups: () => [...document.querySelectorAll(".navigation .compact optgroup")]
        .map((group) => group.label),
      setText: (selector, value, eventName = "input") => {
        const element = document.querySelector(selector);
        if (!(element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement)) {
          return false;
        }
        return dispatchValue(element, value, eventName);
      },
      setInputByLabel: (labelText, value, eventName = "change") => {
        const element = labeledControl(labelText, "input");
        if (!(element instanceof HTMLInputElement)) return false;
        return dispatchValue(element, value, eventName);
      },
      setSelectByLabel: (labelText, option) => {
        const element = labeledControl(labelText, "select");
        if (!(element instanceof HTMLSelectElement)) return false;
        const match = selectOption(element, option);
        return match === undefined ? false : dispatchValue(element, match.value, "change");
      },
      selectedSemanticsValue: () => activeSemanticsSelect()?.value ?? null,
      selectedSemanticsText: () => normalized(activeSemanticsSelect()?.selectedOptions[0]?.textContent),
      formulaValue: () => document.querySelector("#formula-source")?.value ?? null,
      dialogTitle: () => {
        const dialog = [...document.querySelectorAll('[role="dialog"]')].find(visible);
        if (!(dialog instanceof HTMLElement)) return null;
        const labelledBy = dialog.getAttribute("aria-labelledby");
        return labelledBy === null
          ? normalized(dialog.querySelector("h2")?.textContent)
          : normalized(document.getElementById(labelledBy)?.textContent);
      },
      dialogFocusInside: () => {
        const dialog = [...document.querySelectorAll('[role="dialog"]')].find(visible);
        return dialog instanceof HTMLElement && dialog.contains(document.activeElement);
      },
      activeText: () => normalized(document.activeElement?.textContent),
      pressWindow: (key, modifiers = {}) => {
        window.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...modifiers }));
        return true;
      },
      pressActive: (key, modifiers = {}) => {
        const target = document.activeElement ?? window;
        target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, ...modifiers }));
        return true;
      },
      clickExample: (title) => {
        const expected = normalized(title);
        const button = [...document.querySelectorAll(".example-grid button")]
          .filter(visible)
          .find((candidate) => normalized(candidate.textContent).includes(expected));
        if (!(button instanceof HTMLButtonElement) || button.disabled) return false;
        button.click();
        return true;
      },
      changeFirstMatrixCell: (excludedId = null) => {
        const select = [...document.querySelectorAll(".matrix-scroll select")]
          .filter(visible)
          .find((candidate) => !candidate.disabled && candidate.id !== excludedId);
        if (!(select instanceof HTMLSelectElement)) return null;
        const replacement = [...select.options].find(
          (option) => option.value !== "" && option.value !== select.value,
        );
        if (replacement === undefined) return null;
        const before = select.value;
        if (!dispatchValue(select, replacement.value, "change")) return null;
        return { id: select.id, before, after: replacement.value };
      },
      matrixCellValue: (id) => document.getElementById(id)?.value ?? null,
      metrics: (selector) => Object.fromEntries(
        [...document.querySelectorAll(selector)].map((row) => [
          normalized(row.querySelector("dt")?.textContent),
          normalized(row.querySelector("dd")?.textContent),
        ]),
      ),
      noHorizontalOverflow: () => {
        const viewport = window.innerWidth;
        const rootWidth = document.documentElement.scrollWidth;
        const bodyWidth = document.body.scrollWidth;
        return {
          viewport,
          rootWidth,
          bodyWidth,
          ok: Math.max(rootWidth, bodyWidth) <= viewport + 1,
        };
      },
      snapshot: () => ({
        title: document.title,
        activeSection: document.querySelector(".workspace")?.id.replace(/^panel-/, "") ?? null,
        semantics: activeSemanticsSelect()?.value ?? null,
        workspaceUnsaved: normalized(document.body.innerText).includes("Workspace has unsaved changes"),
        draftUnapplied: normalized(document.body.innerText).includes("Draft has unapplied changes"),
      }),
    };
    return true;
  })()`);
}

async function reloadAfterClearingFirstRun(description) {
  await evaluate(`localStorage.removeItem(${JSON.stringify(tutorialPreferenceKey)}); window.__phase6BeforeReload = true; true`);
  await cdp.call("Page.reload", { ignoreCache: true });
  await waitFor(
    "window.__phase6BeforeReload !== true && document.readyState === 'complete' && document.title.includes('TinyLogic')",
    `${description} reload`,
  );
  await installHelpers();
  await bodyIncludes("TinyLogic", `${description} initialization`);
}

async function run() {
  cdp = await connect();
  await cdp.call("Runtime.enable");
  await cdp.call("Page.enable");
  await waitFor(
    "document.readyState === 'complete' && typeof window.__TAURI_INTERNALS__?.invoke === 'function'",
    "Tauri application initialization",
  );
  await installHelpers();

  begin("first-run-reset");
  const workspaceReset = await evaluate(`window.__TAURI_INTERNALS__.invoke("workspace_new").then(() => true)`);
  assert(workspaceReset === true, "Could not reset the in-memory workspace for deterministic smoke setup");
  await reloadAfterClearingFirstRun("first-run offer");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Welcome to TinyLogic'",
    "first-run Welcome dialog",
  );
  const offerButtons = await evaluate(`({
    start: window.__phase6Smoke.buttonExists("Start Quick Start"),
    skip: window.__phase6Smoke.buttonExists("Skip for now"),
    focusInside: window.__phase6Smoke.dialogFocusInside(),
  })`);
  assert(offerButtons.start && offerButtons.skip, "First-run offer did not expose Start and Skip");
  assert(offerButtons.focusInside, "First-run modal did not take focus");
  await click("Skip for now");
  await waitFor(
    "document.querySelector('[role=\"dialog\"]') === null",
    "first-run Skip dismissal",
  );
  record("first-run-skip", { startVisible: true, skipVisible: true, modalFocused: true });

  begin("first-run-start");
  await reloadAfterClearingFirstRun("first-run Start path");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Welcome to TinyLogic'",
    "re-presented first-run Welcome dialog",
  );
  await click("Start Quick Start");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Quick Start Tutorial' && document.querySelector('[aria-label=\"Tutorial step 1 of 4\"]') !== null",
    "Quick Start step 1",
  );
  await bodyIncludes("Rust interpreted it as", "Quick Start backend evidence");
  await click("Next");
  await waitFor(
    "document.querySelector('[aria-label=\"Tutorial step 2 of 4\"]') !== null && window.__phase6Smoke.text().includes('NOT VALID')",
    "Quick Start intermediate K3 step",
  );
  await click("Skip tutorial");
  await waitFor(
    "document.querySelector('[role=\"dialog\"]') === null",
    "intermediate tutorial Skip",
  );
  record("first-run-start", { backendEvidence: true, reachedStep: 2, skippedAtIntermediateStep: true });

  begin("shared-modal-and-help-reopen");
  const preservedFormula = "(p → q) ∧ ¬q";
  assert(
    await evaluate(`window.__phase6Smoke.setText("#formula-source", ${JSON.stringify(preservedFormula)})`),
    "Formula editor was unavailable before Help/Tutorial preservation check",
  );
  await bodyIncludes("Interpreted as: ((p -> q) & (!q))", "Unicode formula parse before Help");
  assert(
    await evaluate("window.__phase6Smoke.focusAndClickButton('Help', 'prefix')"),
    "Help opener was unavailable",
  );
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Workbench help' && window.__phase6Smoke.dialogFocusInside()",
    "Help modal focus",
  );
  await evaluate("window.__phase6Smoke.pressActive('Escape')");
  await waitFor(
    "document.querySelector('[role=\"dialog\"]') === null && window.__phase6Smoke.activeText().startsWith('Help')",
    "Help Escape dismissal and focus return",
  );
  await evaluate("window.__phase6Smoke.pressWindow('F1')");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Workbench help' && window.__phase6Smoke.dialogFocusInside()",
    "F1 Help open",
  );
  await click("Open Quick Start Tutorial");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Quick Start Tutorial' && document.querySelector('[aria-label=\"Tutorial step 1 of 4\"]') !== null",
    "Help-triggered Quick Start",
  );
  await click("Next");
  await waitFor(
    "document.querySelector('[aria-label=\"Tutorial step 2 of 4\"]') !== null",
    "Help-triggered intermediate tutorial step",
  );
  await click("Skip tutorial");
  await waitFor(
    `document.querySelector('[role="dialog"]') === null && window.__phase6Smoke.formulaValue() === ${JSON.stringify(preservedFormula)}`,
    "tutorial Skip preserving the preexisting formula",
  );
  record("shared-modal-help-tutorial", {
    escapeReturnedFocus: true,
    f1OpenedHelp: true,
    helpReopenedTutorial: true,
    preservedFormula,
  });

  begin("navigation-and-keyboard");
  const navigation = await evaluate(`({
    groups: window.__phase6Smoke.navGroups(),
    compactGroups: window.__phase6Smoke.compactNavGroups(),
    overflow: window.__phase6Smoke.noHorizontalOverflow(),
  })`);
  const expectedGroups = ["EXPLORE", "ANALYZE", "BUILD", "FUZZY"];
  assert(
    JSON.stringify(navigation.groups) === JSON.stringify(expectedGroups),
    `Unexpected grouped navigation: ${JSON.stringify(navigation.groups)}`,
  );
  assert(
    JSON.stringify(navigation.compactGroups) === JSON.stringify(expectedGroups),
    `Unexpected compact grouped navigation: ${JSON.stringify(navigation.compactGroups)}`,
  );
  assert(navigation.overflow.ok, `Initial horizontal overflow: ${JSON.stringify(navigation.overflow)}`);
  await evaluate("window.__phase6Smoke.pressWindow('k', { ctrlKey: true })");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() === 'Command Palette' && document.activeElement?.getAttribute('aria-label') === 'Search commands'",
    "Ctrl+K command palette",
  );
  await evaluate("window.__phase6Smoke.pressActive('Escape')");
  await waitFor(
    "window.__phase6Smoke.dialogTitle() !== 'Command Palette'",
    "Command Palette Escape dismissal",
  );
  record("navigation-keyboard", {
    groups: expectedGroups,
    noHorizontalOverflow: true,
    ctrlK: true,
    f1: true,
  });

  begin("unicode-k3-trace");
  assert(
    await evaluate(`window.__phase6Smoke.setText("#formula-source", ${JSON.stringify(preservedFormula)})`),
    "Formula textarea was unavailable for the K3 path",
  );
  await bodyIncludes("Interpreted as: ((p -> q) & (!q))", "Unicode canonical interpretation");
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('Semantics', 'k3')"),
    "K3 was unavailable in the grouped semantics selector",
  );
  await waitFor(
    "window.__phase6Smoke.selectedSemanticsValue() === 'k3' && window.__phase6Smoke.visibleCount('.assignment-grid select') === 2",
    "K3 assignment controls",
  );
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('p', 'U')"),
    "Could not assign p = U in K3",
  );
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('q', 'F')"),
    "Could not assign q = F in K3",
  );
  await waitFor(
    "document.querySelector('.result-card > strong')?.textContent.trim() === 'U' && window.__phase6Smoke.text().includes('Not designated')",
    "K3 direct evaluation",
  );
  await click("Explain Result");
  await waitFor(
    "document.querySelector('#trace-heading') !== null && document.querySelectorAll('.trace-view ol > li').length >= 3",
    "K3 evaluation trace",
  );
  const traceSteps = await evaluate("document.querySelectorAll('.trace-view ol > li').length");
  await clickPrefix("Inspect ");
  await waitFor(
    "window.__phase6Smoke.activeSection() === 'logic' && document.querySelectorAll('.inspection-table .trace-cell').length > 0",
    "trace-to-matrix navigation",
  );
  const highlightedCells = await evaluate(
    "document.querySelectorAll('.inspection-table .trace-cell').length",
  );
  record("unicode-k3-trace-matrix", {
    source: preservedFormula,
    canonical: "((p -> q) & (!q))",
    assignment: { p: "U", q: "F" },
    result: "U",
    traceSteps,
    highlightedCells,
  });

  begin("matrix-history-apply");
  await openExample("Clone and modify K3");
  await waitFor(
    "window.__phase6Smoke.activeSection() === 'editor' && window.__phase6Smoke.text().includes('Definition valid')",
    "K3 Matrix Editor clone",
  );
  await click("AND");
  const firstEdit = await evaluate("window.__phase6Smoke.changeFirstMatrixCell()");
  assert(firstEdit !== null, "Could not edit a visible K3 AND matrix cell");
  await waitFor(
    `document.querySelector('.editor-shell')?.getAttribute('aria-busy') === 'false' && window.__phase6Smoke.matrixCellValue(${JSON.stringify(firstEdit.id)}) === ${JSON.stringify(firstEdit.after)} && window.__phase6Smoke.buttonExists('Undo')`,
    "first matrix edit and enabled Undo",
  );
  await click("Undo");
  await waitFor(
    `document.querySelector('.editor-shell')?.getAttribute('aria-busy') === 'false' && window.__phase6Smoke.matrixCellValue(${JSON.stringify(firstEdit.id)}) === ${JSON.stringify(firstEdit.before)} && window.__phase6Smoke.buttonExists('Redo')`,
    "Matrix Editor Undo",
  );
  await click("Redo");
  await waitFor(
    `document.querySelector('.editor-shell')?.getAttribute('aria-busy') === 'false' && window.__phase6Smoke.matrixCellValue(${JSON.stringify(firstEdit.id)}) === ${JSON.stringify(firstEdit.after)}`,
    "Matrix Editor Redo",
  );
  await waitFor(
    "window.__phase6Smoke.buttonExists('Apply custom logic')",
    "valid draft Apply action",
  );
  await click("Apply custom logic");
  await waitFor(
    "window.__phase6Smoke.activeSection() === 'workbench' && window.__phase6Smoke.selectedSemanticsValue()?.startsWith('custom')",
    "custom logic application",
  );
  const activeCustomSelection = await evaluate("window.__phase6Smoke.selectedSemanticsValue()");
  await clickArea("Matrix Editor");
  await waitFor("window.__phase6Smoke.activeSection() === 'editor'", "return to Matrix Editor");
  await click("AND");
  const newerEdit = await evaluate("window.__phase6Smoke.changeFirstMatrixCell()");
  assert(newerEdit !== null, "Could not create a newer unapplied Matrix Editor draft");
  await waitFor(
    "window.__phase6Smoke.text().includes('Draft has unapplied changes') && window.__phase6Smoke.text().includes('Workspace has unsaved changes')",
    "separate draft and workspace change states",
  );
  const activeAfterNewerDraft = await evaluate("window.__phase6Smoke.selectedSemanticsValue()");
  assert(
    activeAfterNewerDraft === activeCustomSelection,
    "Editing the newer draft changed the active custom runtime selection",
  );
  const editorSnapshot = await evaluate(`window.__TAURI_INTERNALS__.invoke("editor_snapshot").then((snapshot) => ({
    applyState: snapshot.applyState,
    draftRevision: snapshot.draftRevision,
    activeRevision: snapshot.activeRevision,
  }))`);
  assert(
    editorSnapshot.applyState === "unappliedChanges",
    `Backend editor snapshot did not expose unapplied changes: ${JSON.stringify(editorSnapshot)}`,
  );
  record("matrix-undo-redo-apply", {
    editedCell: firstEdit.id,
    undoRestored: firstEdit.before,
    redoRestored: firstEdit.after,
    activeCustomSelection,
    newerDraftCell: newerEdit.id,
    backendApplyState: editorSnapshot.applyState,
    workspaceUnsaved: true,
  });

  begin("guided-synthesis");
  await openExample("Synthesize classical AND");
  await waitFor(
    "window.__phase6Smoke.activeSection() === 'synthesis' && window.__phase6Smoke.text().includes('Source draft: Classical propositional logic')",
    "guided classical AND synthesis example",
  );
  await click("Use preset");
  await click("Estimate search size");
  await waitFor(
    "document.querySelectorAll('.metric-grid[aria-label=\"Current checked search estimate\"] > div').length === 6 && window.__phase6Smoke.buttonExists('Synthesize missing cells')",
    "checked synthesis estimate",
  );
  const estimate = await evaluate(
    "window.__phase6Smoke.metrics('.metric-grid[aria-label=\"Current checked search estimate\"] > div')",
  );
  assert(estimate["Missing cells"] === "4", `Expected four missing AND cells: ${JSON.stringify(estimate)}`);
  await click("Synthesize missing cells");
  await waitFor(
    "document.querySelector('#candidate-heading') !== null && window.__phase6Smoke.buttonExists('Add candidate to workspace')",
    "bounded synthesis candidate",
    30_000,
  );
  const synthesis = await evaluate(`({
    headline: document.querySelector('#progress-heading')?.textContent.trim() ?? null,
    candidate: document.querySelector('#candidate-heading')?.textContent.trim() ?? null,
    addAction: window.__phase6Smoke.buttonExists('Add candidate to workspace'),
  })`);
  record("guided-synthesis-estimate-search", { estimate, ...synthesis });

  begin("fuzzy-direct-trace");
  await clickArea("Workbench");
  await waitFor("window.__phase6Smoke.activeSection() === 'workbench'", "Workbench for fuzzy path");
  const fuzzyFormula = "p ∧ q";
  assert(
    await evaluate(`window.__phase6Smoke.setText("#formula-source", ${JSON.stringify(fuzzyFormula)})`),
    "Formula editor was unavailable for fuzzy evaluation",
  );
  await bodyIncludes("Interpreted as: (p & q)", "fuzzy Unicode formula parse");
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('Semantics', 'fuzzy:zadeh-kd')"),
    "Zadeh/Kleene-Dienes semantics were unavailable",
  );
  await waitFor(
    "window.__phase6Smoke.selectedSemanticsValue() === 'fuzzy:zadeh-kd' && window.__phase6Smoke.visibleCount('.fuzzy-assignment-grid input[type=\"number\"]') === 2",
    "fuzzy direct-assignment controls",
  );
  assert(
    await evaluate("window.__phase6Smoke.setText('input[aria-label=\"p fuzzy degree number\"]', '0.25', 'change')"),
    "Could not set p fuzzy degree",
  );
  assert(
    await evaluate("window.__phase6Smoke.setText('input[aria-label=\"q fuzzy degree number\"]', '0.8', 'change')"),
    "Could not set q fuzzy degree",
  );
  await waitFor(
    "document.querySelector('.fuzzy-result > strong')?.textContent.trim() === '0.25'",
    "fuzzy direct result",
  );
  await click("Explain Result");
  await waitFor(
    "document.querySelector('#fuzzy-trace-title') !== null && document.querySelectorAll('.fuzzy-trace .trace-steps > li').length >= 3",
    "fuzzy equation trace",
  );
  const fuzzyTraceSteps = await evaluate(
    "document.querySelectorAll('.fuzzy-trace .trace-steps > li').length",
  );
  record("fuzzy-direct-trace", {
    source: fuzzyFormula,
    family: "zadeh-kd",
    assignment: { p: 0.25, q: 0.8 },
    result: 0.25,
    traceSteps: fuzzyTraceSteps,
  });

  begin("fuzzy-sampled-plots");
  await click("Open Fuzzy Lab");
  await waitFor(
    "window.__phase6Smoke.activeSection() === 'fuzzy' && document.querySelector('#fuzzy-lab-heading') !== null",
    "Fuzzy Lab",
  );
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('X variable', 'p')"),
    "Could not select p as the fuzzy X variable",
  );
  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('Y variable (optional)', '')"),
    "Could not select one-dimensional fuzzy sampling",
  );
  assert(
    await evaluate("window.__phase6Smoke.setInputByLabel('Resolution', '11', 'change')"),
    "Could not set the 1D fuzzy resolution",
  );
  await click("Analyze sampled range");
  await waitFor(
    "document.querySelector('.fuzzy-chart svg.curve[role=\"slider\"]') !== null && document.querySelector('.fuzzy-lab .results')?.getAttribute('aria-busy') === 'false'",
    "1D sampled fuzzy curve",
    30_000,
  );
  const curveKeyboard = await evaluate(`(async () => {
    const chart = document.querySelector('.fuzzy-chart svg.curve[role="slider"]');
    if (!(chart instanceof SVGElement)) return null;
    chart.focus();
    const before = Number(chart.getAttribute('aria-valuenow'));
    chart.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    await new Promise((resolveFrame) => requestAnimationFrame(() => resolveFrame()));
    return {
      before,
      after: Number(chart.getAttribute('aria-valuenow')),
      maximum: Number(chart.getAttribute('aria-valuemax')),
      focused: document.activeElement === chart,
    };
  })()`);
  assert(curveKeyboard !== null, "The 1D sampled chart was unavailable for keyboard inspection");
  assert(
    curveKeyboard.focused && curveKeyboard.after === curveKeyboard.before + 1,
    `1D chart keyboard navigation failed: ${JSON.stringify(curveKeyboard)}`,
  );
  assert(curveKeyboard.maximum === 10, `Unexpected 1D sample size: ${JSON.stringify(curveKeyboard)}`);

  assert(
    await evaluate("window.__phase6Smoke.setSelectByLabel('Y variable (optional)', 'q')"),
    "Could not select q as the fuzzy Y variable",
  );
  assert(
    await evaluate("window.__phase6Smoke.setInputByLabel('Resolution', '9', 'change')"),
    "Could not set the 2D fuzzy resolution",
  );
  await click("Analyze sampled range");
  await waitFor(
    "document.querySelector('.fuzzy-chart canvas.heatmap[role=\"slider\"]') !== null && document.querySelector('.fuzzy-lab .results')?.getAttribute('aria-busy') === 'false'",
    "2D sampled fuzzy heatmap",
    30_000,
  );
  const heatmapKeyboard = await evaluate(`(async () => {
    const chart = document.querySelector('.fuzzy-chart canvas.heatmap[role="slider"]');
    if (!(chart instanceof HTMLCanvasElement)) return null;
    chart.focus();
    const before = Number(chart.getAttribute('aria-valuenow'));
    chart.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
    await new Promise((resolveFrame) => requestAnimationFrame(() => resolveFrame()));
    return {
      before,
      after: Number(chart.getAttribute('aria-valuenow')),
      maximum: Number(chart.getAttribute('aria-valuemax')),
      focused: document.activeElement === chart,
    };
  })()`);
  assert(heatmapKeyboard !== null, "The 2D sampled chart was unavailable for keyboard inspection");
  assert(
    heatmapKeyboard.focused && heatmapKeyboard.after > heatmapKeyboard.before,
    `2D chart keyboard navigation failed: ${JSON.stringify(heatmapKeyboard)}`,
  );
  assert(heatmapKeyboard.maximum === 80, `Unexpected 2D sample size: ${JSON.stringify(heatmapKeyboard)}`);
  const finalOverflow = await evaluate("window.__phase6Smoke.noHorizontalOverflow()");
  assert(finalOverflow.ok, `Final horizontal overflow: ${JSON.stringify(finalOverflow)}`);
  record("fuzzy-sampled-plots", {
    oneDimensional: { resolution: 11, keyboard: curveKeyboard },
    twoDimensional: { resolution: "9 x 9", keyboard: heatmapKeyboard },
    sampledWarningVisible: await evaluate(
      "window.__phase6Smoke.text().includes('Sampling is not mathematical proof over the continuum')",
    ),
    noHorizontalOverflow: true,
  });

  begin("capture");
  await screenshot();
  const finalSnapshot = await evaluate("window.__phase6Smoke.snapshot()");
  return {
    schemaVersion: 1,
    status: "passed",
    endpoint,
    target: cdp.target,
    checkpoints,
    externalSegments,
    finalSnapshot,
    screenshotPath,
  };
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
    schemaVersion: 1,
    status: "failed",
    endpoint,
    failedCheckpoint: currentCheckpoint,
    checkpoints,
    externalSegments,
    error: error instanceof Error ? error.message : String(error),
    screenshotPath,
  };
}

mkdirSync(dirname(reportPath), { recursive: true });
writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
if (cdp !== undefined) cdp.socket.close();
console.log(JSON.stringify(report, null, 2));
if (report.status !== "passed") process.exitCode = 1;
