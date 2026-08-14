import { resolve } from "node:path";

const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const section = process.argv[2] ?? "workbench";
const workspacePath = resolve(process.argv[3] ?? "work/phase6-files-smoke/roundtrip.tinylogic");
const sectionLabels = {
  workbench: "Workbench",
  editor: "Matrix Editor",
  fuzzy: "Fuzzy Lab",
};
if (!(section in sectionLabels)) throw new Error(`Unknown visual-review section '${section}'`);

const targets = await fetch(endpoint).then((response) => response.json());
const target = targets.find(
  (candidate) => candidate.type === "page" && candidate.title.includes("TinyLogic"),
);
if (target === undefined) throw new Error("TinyLogic CDP target was not found");

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolveOpen, rejectOpen) => {
  socket.addEventListener("open", resolveOpen, { once: true });
  socket.addEventListener("error", rejectOpen, { once: true });
});
let messageId = 0;
const pending = new Map();
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.id === undefined || !pending.has(message.id)) return;
  const request = pending.get(message.id);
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

async function evaluate(expression, awaitPromise = false) {
  const response = await call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise,
  });
  if (response.exceptionDetails !== undefined) {
    throw new Error(response.exceptionDetails.exception?.description ?? response.exceptionDetails.text);
  }
  return response.result.value;
}

await call("Runtime.enable");
await call("Page.enable");
await evaluate(
  `window.__TAURI_INTERNALS__.invoke("workspace_open", { path: ${JSON.stringify(workspacePath)} })`,
  true,
);
await evaluate(
  `localStorage.setItem("tinylogic.quickStart.preference.v1", JSON.stringify({ automaticallyPresent: false, firstRunOfferSeen: true })); true`,
);
await call("Page.reload", { ignoreCache: true });

for (let attempt = 0; attempt < 100; attempt += 1) {
  const ready = await evaluate(
    "document.readyState === 'complete' && typeof window.__TAURI_INTERNALS__?.invoke === 'function' && document.querySelector('main') !== null",
  ).catch(() => false);
  if (ready) break;
  await new Promise((resolveDelay) => setTimeout(resolveDelay, 100));
}

const selected = await evaluate(`(() => {
  const normalized = (value) => String(value ?? "").replace(/\\s+/g, " ").trim();
  const label = ${JSON.stringify(sectionLabels[section])};
  const button = [...document.querySelectorAll("nav button")]
    .find((candidate) => normalized(candidate.querySelector("span")?.textContent) === label);
  if (button instanceof HTMLButtonElement) {
    button.click();
    return true;
  }
  const select = document.querySelector("nav select");
  if (!(select instanceof HTMLSelectElement)) return false;
  const option = [...select.options].find((candidate) => normalized(candidate.textContent) === label);
  if (option === undefined) return false;
  select.value = option.value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
})()`);
if (!selected) throw new Error(`Could not navigate to ${sectionLabels[section]}`);

if (section === "fuzzy") {
  await new Promise((resolveDelay) => setTimeout(resolveDelay, 250));
  const prepared = await evaluate(`(() => {
    const semantics = [...document.querySelectorAll('label')]
      .find((label) => label.querySelector(':scope > span')?.textContent?.trim() === 'Semantics')
      ?.querySelector('select');
    if (!(semantics instanceof HTMLSelectElement)) return false;
    semantics.value = 'fuzzy:zadeh-kd';
    semantics.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  })()`);
  if (!prepared) throw new Error("Could not select the fuzzy semantics for visual review");
  await new Promise((resolveDelay) => setTimeout(resolveDelay, 300));
  const sampled = await evaluate(`(() => {
    const button = [...document.querySelectorAll('button')]
      .find((candidate) => candidate.textContent?.replace(/\\s+/g, ' ').trim() === 'Analyze sampled range');
    if (!(button instanceof HTMLButtonElement) || button.disabled) return false;
    button.click();
    return true;
  })()`);
  if (!sampled) throw new Error("Could not start the fuzzy sampled analysis for visual review");
}

await new Promise((resolveDelay) => setTimeout(resolveDelay, section === "fuzzy" ? 1200 : 350));
const state = await evaluate(`({
  section: document.querySelector('nav [aria-current="page"] span')?.textContent?.trim()
    ?? document.querySelector('nav select')?.selectedOptions[0]?.textContent?.trim(),
  title: document.title,
  width: window.innerWidth,
  height: window.innerHeight,
  scrollWidth: document.documentElement.scrollWidth,
  semanticsValue: [...document.querySelectorAll('label')]
    .find((label) => label.querySelector(':scope > span')?.textContent?.trim() === 'Semantics')
    ?.querySelector('select')?.value ?? null,
  fuzzyChart: document.querySelector('.fuzzy-chart canvas') !== null,
  matrix: document.querySelector('.matrix-editor, .matrix-shell') !== null,
})`);

socket.close();
console.log(JSON.stringify({ status: "ready", ...state }, null, 2));
