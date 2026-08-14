import { readFileSync } from "node:fs";

const argument = process.argv[2];
if (argument === undefined) throw new Error("Usage: node cdp-eval.mjs <expression-or-@file>");
const expression = argument.startsWith("@")
  ? readFileSync(argument.slice(1), "utf8")
  : argument;

const targets = await fetch(process.env.TINYLOGIC_CDP_ENDPOINT ?? "http://127.0.0.1:9333/json")
  .then((response) => response.json());
const target = targets.find((candidate) => candidate.type === "page" && candidate.title.includes("TinyLogic"));
if (target === undefined) throw new Error("TinyLogic CDP page target was not found");

const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", reject, { once: true });
});
const response = await new Promise((resolve) => {
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id === 1) resolve(message.result);
  });
  socket.send(JSON.stringify({
    id: 1,
    method: "Runtime.evaluate",
    params: { expression, awaitPromise: true, returnByValue: true },
  }));
});
socket.close();
console.log(JSON.stringify(response, null, 2));
