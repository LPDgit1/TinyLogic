import { spawnSync } from "node:child_process";
import { readdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import process from "node:process";

const projectRoot = resolve(new URL("..", import.meta.url).pathname.replace(/^\/(?:([A-Za-z]:))/, "$1"));
const outputPath = resolve(projectRoot, "THIRD_PARTY_NOTICES.md");
const cargo = process.env.CARGO || "cargo";

function cargoPackages(cwd) {
  const result = spawnSync(cargo, [
    "metadata",
    "--format-version", "1",
    "--locked",
    "--offline",
    "--filter-platform", "x86_64-pc-windows-msvc",
  ], {
    cwd,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    windowsHide: true,
  });
  if (result.status !== 0) throw new Error(`cargo metadata failed in ${cwd}: ${result.stderr}`);
  return JSON.parse(result.stdout).packages
    .filter((item) => item.source !== null)
    .map((item) => ({
      ecosystem: "Cargo",
      name: item.name,
      version: item.version,
      license: item.license || "MANUAL REVIEW: license metadata missing",
      reference: item.repository || item.homepage || item.manifest_path,
    }));
}

async function pnpmPackages() {
  const store = join(projectRoot, "desktop", "node_modules", ".pnpm");
  const packages = [];
  for (const entry of await readdir(store, { withFileTypes: true })) {
    if (!entry.isDirectory() || entry.name === "node_modules") continue;
    const nodeModules = join(store, entry.name, "node_modules");
    let children;
    try { children = await readdir(nodeModules, { withFileTypes: true }); } catch { continue; }
    for (const child of children) {
      if (!child.isDirectory()) continue;
      if (child.name.startsWith("@")) {
        for (const scoped of await readdir(join(nodeModules, child.name), { withFileTypes: true })) {
          if (scoped.isDirectory()) await addPackage(join(nodeModules, child.name, scoped.name), packages);
        }
      } else {
        await addPackage(join(nodeModules, child.name), packages);
      }
    }
  }
  return packages;
}

async function addPackage(directory, packages) {
  let metadata;
  try { metadata = JSON.parse(await readFile(join(directory, "package.json"), "utf8")); } catch { return; }
  if (typeof metadata.name !== "string" || typeof metadata.version !== "string") return;
  let license = metadata.license;
  if (license && typeof license === "object") license = license.type;
  if (!license && Array.isArray(metadata.licenses)) {
    license = metadata.licenses.map((item) => typeof item === "string" ? item : item.type).join(" OR ");
  }
  const repository = typeof metadata.repository === "string"
    ? metadata.repository
    : metadata.repository?.url;
  packages.push({
    ecosystem: "pnpm",
    name: metadata.name,
    version: metadata.version,
    license: license || "MANUAL REVIEW: license metadata missing",
    reference: repository || metadata.homepage || "package metadata",
  });
}

function escapeCell(value) {
  return String(value).replaceAll("|", "\\|").replaceAll("\r", " ").replaceAll("\n", " ");
}

async function main() {
  const all = [
    ...cargoPackages(projectRoot),
    ...cargoPackages(join(projectRoot, "desktop", "src-tauri")),
    ...await pnpmPackages(),
  ];
  const unique = new Map();
  for (const item of all) unique.set(`${item.ecosystem}\0${item.name}\0${item.version}`, item);
  const packages = [...unique.values()].sort((a, b) =>
    a.ecosystem.localeCompare(b.ecosystem) || a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
  const manual = packages.filter((item) => item.license.startsWith("MANUAL REVIEW"));

  const lines = [
    "# TinyLogic third-party notices",
    "",
    "Generated from the locked Cargo graphs (`Cargo.lock` and `desktop/src-tauri/Cargo.lock`) and the installed pnpm graph resolved by `desktop/pnpm-lock.yaml`. TinyLogic itself remains dual-licensed under MIT or Apache-2.0 and is excluded from this dependency table.",
    "",
    "License identifiers are dependency metadata, not a legal reinterpretation. The referenced package source/distribution contains the authoritative license text and any package-specific attribution. Entries explicitly marked for manual review must be resolved before redistribution claims exceed the evidence here.",
    "",
    `Locked third-party package identities: **${packages.length}**. Metadata requiring manual review: **${manual.length}**.`,
    "",
    "| Ecosystem | Package | Locked version | License metadata | Attribution / license reference |",
    "|---|---|---:|---|---|",
    ...packages.map((item) => `| ${escapeCell(item.ecosystem)} | ${escapeCell(item.name)} | ${escapeCell(item.version)} | ${escapeCell(item.license)} | ${escapeCell(item.reference)} |`),
    "",
    "## Distribution note",
    "",
    "The Phase 7 Windows complete archive and NSIS installer are unsigned unless a legitimate project certificate is available at release time. This notices file does not replace bundled dependency license files where a license requires their reproduction.",
    "",
  ];
  await writeFile(outputPath, lines.join("\n"), "utf8");
  process.stdout.write(`${JSON.stringify({ output: outputPath, packages: packages.length, manualReview: manual.length })}\n`);
}

main().catch((error) => {
  process.stderr.write(`${error.stack || error.message}\n`);
  process.exitCode = 1;
});
