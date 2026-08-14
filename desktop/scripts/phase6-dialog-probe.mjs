const endpoint = process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json";
const mode = process.argv[2] ?? "poll";

async function connect() {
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
  return { socket, call };
}

const cdp = await connect();
await cdp.call("Runtime.enable");

async function evaluate(expression) {
  const response = await cdp.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: false,
  });
  if (response.exceptionDetails !== undefined) {
    throw new Error(response.exceptionDetails.exception?.description ?? response.exceptionDetails.text);
  }
  return response.result.value;
}

if (mode === "start-save" || mode === "start-open") {
  const command = mode === "start-save" ? "pick_save_path" : "pick_open_path";
  const kind = "workspace";
  const args = mode === "start-save"
    ? { kind, suggestedName: "phase6-native-dialog-test.tinylogic" }
    : { kind };
  const expression = `(() => {
    window.__phase6DialogProbe = { mode: ${JSON.stringify(mode)}, status: "pending" };
    window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})
      .then((value) => { window.__phase6DialogProbe = { mode: ${JSON.stringify(mode)}, status: "resolved", value }; })
      .catch((error) => { window.__phase6DialogProbe = { mode: ${JSON.stringify(mode)}, status: "rejected", error: String(error) }; });
    return window.__phase6DialogProbe;
  })()`;
  console.log(JSON.stringify(await evaluate(expression)));
} else if (mode === "poll") {
  let result;
  for (let attempt = 0; attempt < 50; attempt += 1) {
    result = await evaluate("window.__phase6DialogProbe ?? null");
    if (result !== null && result.status !== "pending") break;
    await new Promise((resolveDelay) => setTimeout(resolveDelay, 100));
  }
  console.log(JSON.stringify(result));
  if (result === null || result.status !== "resolved" || result.value !== null) {
    process.exitCode = 1;
  }
} else {
  throw new Error(`Unknown mode '${mode}'`);
}

cdp.socket.close();
