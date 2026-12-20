import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { examples } from "./examples.mjs";
import { englishExample, symbolicExample, mixedExample, factorialExample } from "./content.mjs";

const [compilerPath] = process.argv.slice(2);
assert(compilerPath && process.platform === "win32", "Usage on Windows: node website/verify-examples.mjs <compiler executable>");
const compiler = resolve(compilerPath);
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = await mkdtemp(join(tmpdir(), "syle-preview-examples-"));
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const compilerSha256 = hash(await readFile(compiler));
const normalize = (source) => source.replace(/\r\n/g, "\n").trimEnd();
const programs = [
  ...examples,
  { id: "language-english", edition: "genesis", source: englishExample, output: "12\n" },
  { id: "language-symbolic", edition: "genesis", source: symbolicExample, output: "12\n" },
  { id: "setup-mixed", edition: "genesis", source: mixedExample, output: "12\n" },
  { id: "language-factorial", edition: "evolution", source: factorialExample, output: "120\n" },
  { id: "architecture-pipeline", edition: "genesis", source: "Yield 7 plus 5", output: "12\n" },
];
const readme = await readFile(join(root, "README.md"), "utf8");
const snippet = /~~~syle\r?\n([\s\S]+?)~~~/.exec(readme);
assert(snippet, "README example missing");
programs.push({ id: "readme", edition: "genesis", source: snippet[1], output: "12\n" });
const results = [];
function check(command, args, id, expected, stdin = "") {
  const outcome = spawnSync(command, args, { cwd: out, input: Buffer.from(stdin), timeout: 30000, windowsHide: true });
  assert(!outcome.error, id + ": " + outcome.error?.message);
  assert.equal(outcome.status, 0, id + ": " + outcome.stderr.toString("utf8"));
  assert.deepEqual(outcome.stderr, Buffer.alloc(0), id + ": stderr");
  assert.deepEqual(outcome.stdout, Buffer.from(expected), id + ": stdout");
}
for (const { id, edition, source, stdin, output } of programs) {
  const bytes = Buffer.from(normalize(source) + "\n");
  const input = join(out, id + ".syl");
  const executable = join(out, id + ".exe");
  await writeFile(input, bytes, { flag: "wx" });
  for (const profile of ["p32", "p64"]) {
    check(compiler, ["check", "--edition", edition, input, "--target", profile], id + " " + profile, "");
  }
  check(compiler, ["build", "--edition", edition, input, "-o", executable, "--target", "p64"], id + " build", "");
  check(executable, [], id + " run", output, stdin);
  results.push({ id, edition, sourceSha256: hash(bytes), executableSha256: hash(await readFile(executable)),
    check: ["p32", "p64"], native: { stdoutHex: Buffer.from(output).toString("hex"), stderrHex: "", exit: 0 } });
}
assert.equal(hash(await readFile(compiler)), compilerSha256);
await writeFile(join(out, "receipt.json"), JSON.stringify({ compilerSha256, results }, null, 2) + "\n");
console.log("Verified " + results.length + " website and README examples. Local receipt: " + join(out, "receipt.json"));
