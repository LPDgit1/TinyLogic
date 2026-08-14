import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function run(relativeExecutable, args) {
  const result = spawnSync(
    process.execPath,
    [path.join(root, relativeExecutable), ...args],
    { cwd: root, stdio: "inherit" },
  );
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}

run("node_modules/svelte-check/bin/svelte-check", ["--tsconfig", "./tsconfig.json"]);
run("node_modules/vite/bin/vite.js", ["build", "--configLoader", "runner"]);
