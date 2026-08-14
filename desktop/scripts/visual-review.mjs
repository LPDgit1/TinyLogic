import { mkdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const outputDirectory = resolve(process.argv[2] ?? "../work/visual-review");
const prefix = process.argv[3] ?? "tinylogic";
const reportPath = process.argv[4] === undefined ? undefined : resolve(process.argv[4]);
const sizes = [
  { width: 760, height: 600 },
  { width: 900, height: 768 },
  { width: 1024, height: 768 },
  { width: 1366, height: 768 },
  { width: 1728, height: 1000 },
  { width: 1920, height: 1080 },
];
const areas = ["workbench", "table", "structure", "compare", "logic", "editor", "synthesis", "fuzzy"];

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

mkdirSync(outputDirectory, { recursive: true });
const captures = [];
for (const { width, height } of sizes) {
  await call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  const areaAudit = [];
  for (const area of areas) {
    const selected = await call("Runtime.evaluate", {
      expression: `(() => {
        const select = document.querySelector('nav select');
        if (!(select instanceof HTMLSelectElement)) return false;
        select.value = ${JSON.stringify(area)};
        select.dispatchEvent(new Event('change', { bubbles: true }));
        return true;
      })()`,
      returnByValue: true,
    });
    if (selected.result.value !== true) throw new Error(`Could not select area ${area}`);
    await new Promise((resolveDelay) => setTimeout(resolveDelay, 80));
    const audit = await call("Runtime.evaluate", {
      expression: `(() => {
        const visible = (element) => element.getClientRects().length > 0;
        const controls = [...document.querySelectorAll('button,input,select,textarea')].filter(visible);
        const unnamed = controls.filter((element) => {
          const id = element.id;
          const labelled = id && document.querySelector('label[for="' + CSS.escape(id) + '"]');
          const wrappingLabel = element.closest('label');
          const name = element.getAttribute('aria-label')
            ?? element.getAttribute('title')
            ?? element.textContent
            ?? '';
          return !labelled && !wrappingLabel && name.trim() === '';
        });
        return {
          area: ${JSON.stringify(area)},
          innerWidth: window.innerWidth,
          scrollWidth: document.documentElement.scrollWidth,
          bodyHorizontalOverflow: document.documentElement.scrollWidth > window.innerWidth,
          mainCount: document.querySelectorAll('main').length,
          modalCount: document.querySelectorAll('[role="dialog"]').length,
          visibleControls: controls.length,
          unnamedVisibleControls: unnamed.length,
        };
      })()`,
      returnByValue: true,
    });
    areaAudit.push(audit.result.value);
  }
  await call("Runtime.evaluate", {
    expression: `(() => {
      const select = document.querySelector('nav select');
      select.value = 'workbench';
      select.dispatchEvent(new Event('change', { bubbles: true }));
      window.scrollTo(0, 0);
    })()`,
  });
  await new Promise((resolveDelay) => setTimeout(resolveDelay, 120));
  const layout = await call("Runtime.evaluate", {
    expression:
      "({ width: window.innerWidth, height: window.innerHeight, scrollWidth: document.documentElement.scrollWidth, scrollHeight: document.documentElement.scrollHeight })",
    returnByValue: true,
  });
  const capture = await call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  const path = resolve(outputDirectory, `${prefix}-${width}x${height}.png`);
  writeFileSync(path, Buffer.from(capture.data, "base64"));
  captures.push({ path, requested: { width, height }, layout: layout.result.value, areas: areaAudit });
}

await call("Emulation.clearDeviceMetricsOverride");
socket.close();
const passed = captures.every((capture) => capture.areas.every((area) =>
  !area.bodyHorizontalOverflow
  && area.mainCount === 1
  && area.modalCount === 0
  && area.unnamedVisibleControls === 0));
const report = { status: "captured", passed, captures };
if (reportPath !== undefined) {
  mkdirSync(resolve(reportPath, ".."), { recursive: true });
  writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
}
console.log(JSON.stringify(report, null, 2));
if (!passed) process.exitCode = 1;
