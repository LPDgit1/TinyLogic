import { mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import process from "node:process";

const UTF8_BOM = Buffer.from([0xef, 0xbb, 0xbf]);
const MOJIBAKE_SIGNATURES = [
  "Ã¢",
  "Ã‚",
  "â€",
  "âˆ",
  "â†",
  "Â¬",
  "Ã—",
];

export async function verifyEvidenceTargets(targets) {
  const files = (await Promise.all(targets.map(collectJsonFiles))).flat().sort();
  if (files.length === 0) throw new Error("no JSON evidence files were found");
  const results = [];
  for (const file of files) results.push(await verifyJsonEvidence(file));
  return results;
}

export async function verifyJsonEvidence(file) {
  const bytes = await readFile(file);
  if (bytes.subarray(0, 3).equals(UTF8_BOM)) throw new Error(`${file}: UTF-8 BOM is forbidden`);

  let text;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch (error) {
    throw new Error(`${file}: invalid strict UTF-8 (${error.message})`);
  }
  for (const signature of MOJIBAKE_SIGNATURES) {
    if (text.includes(signature)) throw new Error(`${file}: mojibake signature ${JSON.stringify(signature)}`);
  }

  let value;
  try {
    value = JSON.parse(text);
  } catch (error) {
    throw new Error(`${file}: invalid JSON (${error.message})`);
  }
  verifyFormulaRecords(value, file, "$", []);
  return { file: resolve(file), bytes: bytes.length, strictUtf8: true, bom: false };
}

function verifyFormulaRecords(value, file, location, seen) {
  if (Array.isArray(value)) {
    value.forEach((item, index) => verifyFormulaRecords(item, file, `${location}[${index}]`, seen));
    return;
  }
  if (value === null || typeof value !== "object") return;

  if (typeof value.testedFormula === "string" || typeof value.observedFormula === "string") {
    if (value.testedFormula !== value.observedFormula) {
      throw new Error(`${file}: ${location} testedFormula differs from observedFormula`);
    }
    const expectedHex = Buffer.from(value.testedFormula, "utf8").toString("hex");
    if (value.formulaUtf8Hex !== expectedHex) {
      throw new Error(`${file}: ${location} formulaUtf8Hex does not match the tested formula bytes`);
    }
    seen.push(location);
  }
  for (const [key, child] of Object.entries(value)) {
    verifyFormulaRecords(child, file, `${location}.${key}`, seen);
  }
}

async function collectJsonFiles(target) {
  const absolute = resolve(target);
  const entries = await readdir(absolute, { withFileTypes: true }).catch(() => null);
  if (entries === null) return extname(absolute).toLowerCase() === ".json" ? [absolute] : [];
  const nested = await Promise.all(
    entries.map((entry) => {
      const path = join(absolute, entry.name);
      return entry.isDirectory() ? collectJsonFiles(path) : Promise.resolve(
        extname(entry.name).toLowerCase() === ".json" ? [path] : [],
      );
    }),
  );
  return nested.flat();
}

async function selfTest() {
  const directory = await mkdtemp(join(tmpdir(), "tinylogic-evidence-"));
  try {
    const formula = "(p ∧ q) → ¬r";
    const good = join(directory, "good.json");
    await writeFile(good, JSON.stringify({
      testedFormula: formula,
      observedFormula: formula,
      formulaUtf8Hex: Buffer.from(formula, "utf8").toString("hex"),
    }), "utf8");
    await verifyJsonEvidence(good);

    const badBom = join(directory, "bom.json");
    await writeFile(badBom, Buffer.concat([UTF8_BOM, Buffer.from("{}", "utf8")]));
    await expectFailure(badBom, "BOM");

    const badMojibake = join(directory, "mojibake.json");
    await writeFile(badMojibake, JSON.stringify({ formula: "p Ã¢â€ â€™ q" }), "utf8");
    await expectFailure(badMojibake, "mojibake");

    const badUtf8 = join(directory, "invalid-utf8.json");
    await writeFile(badUtf8, Buffer.from([0x7b, 0x22, 0x78, 0x22, 0x3a, 0xff, 0x7d]));
    await expectFailure(badUtf8, "strict UTF-8");
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

async function expectFailure(file, label) {
  try {
    await verifyJsonEvidence(file);
  } catch {
    return;
  }
  throw new Error(`self-test expected ${label} rejection for ${file}`);
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length === 1 && args[0] === "--self-test") {
    await selfTest();
    process.stdout.write("Evidence integrity self-test passed.\n");
    return;
  }
  if (args.length === 0) {
    throw new Error("usage: node scripts/verify-evidence-integrity.mjs <file-or-directory> [...]");
  }
  const results = await verifyEvidenceTargets(args);
  process.stdout.write(`${JSON.stringify({ checked: results.length, files: results }, null, 2)}\n`);
}

if (import.meta.url === new URL(`file:///${process.argv[1].replaceAll("\\", "/")}`).href) {
  main().catch((error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
