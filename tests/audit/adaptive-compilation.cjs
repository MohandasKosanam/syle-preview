"use strict";

const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const readline = require("node:readline");

const modes = ["full", "incremental", "cached", "parallel"];
const timeout = 60_000;
const stats = ["parsed", "reused", "invalidated", "rejected", "workers", "elapsedNs"];
const success = { status: 0, stdout: "", stderr: "" };

function compilerEnvironment() {
  return Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^SYLE_TIMINGS$/i.test(key)));
}

function invoke(file, args, cwd, env = compilerEnvironment()) {
  const result = spawnSync(file, args, { cwd, env, timeout, windowsHide: true, encoding: "utf8" });
  assert.ifError(result.error);
  assert.equal(result.signal, null, file);
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

class CompilationSession {
  constructor(compiler, mode, cwd) {
    this.mode = mode;
    this.stderr = "";
    this.child = spawn(compiler, ["compile-session", mode], {
      cwd, env: compilerEnvironment(), windowsHide: true,
    });
    this.child.stderr.setEncoding("utf8");
    this.child.stderr.on("data", (data) => { this.stderr += data; });
    this.child.stdin.on("error", (error) => { this.error = error; });
    this.child.on("error", (error) => { this.error = error; });
    this.exit = new Promise((resolve) => this.child.once("close", (status, signal) => resolve({ status, signal })));
    this.lines = readline.createInterface({ input: this.child.stdout, crlfDelay: Infinity })[Symbol.asyncIterator]();
  }

  async wait(promise, step) {
    let timer;
    try {
      return await Promise.race([promise, new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error(`${this.mode} timed out during ${step}`)), timeout);
      })]);
    } finally {
      clearTimeout(timer);
    }
  }

  async request(operation, edition, target, input, output) {
    const fields = [operation, edition, target, input];
    if (output !== undefined) fields.push(output);
    assert(fields.every((field) => !/[\r\n\t]/.test(field)), "invalid request field");
    const response = this.lines.next();
    this.child.stdin.write(`${fields.join("\t")}\n`);
    const { value, done } = await this.wait(response, operation);
    assert.ifError(this.error);
    assert(!done, `${this.mode} closed during ${operation}: ${this.stderr}`);
    const receipt = JSON.parse(value);
    assert([0, 1, 2].includes(receipt.status), value);
    assert.equal(typeof receipt.diagnostic, "string", value);
    for (const field of stats) {
      assert(Number.isSafeInteger(receipt[field]) && receipt[field] >= 0, value);
    }
    return receipt;
  }

  async finish() {
    const trailing = this.lines.next();
    this.child.stdin.end();
    const result = await this.wait(this.exit, "shutdown");
    assert.ifError(this.error);
    assert.deepEqual(result, { status: 0, signal: null }, this.stderr);
    assert.equal(this.stderr, "", `${this.mode} process stderr`);
    assert((await this.wait(trailing, "stdout shutdown")).done, `${this.mode} sent an extra response`);
  }

  async abort() {
    if (this.child.exitCode === null && this.child.signalCode === null) this.child.kill();
    await this.wait(this.exit, "cleanup");
  }
}

function entrySource(local, withVocabulary = true) {
  if (!withVocabulary) return `Import "right.syl" as right\nDisplay "adaptive"\nYield right::value(3) + ${local}\n`;
  return [
    'Import "vocabulary.syl" as vocabulary',
    'Import "right.syl" as right',
    'Define expression adjusted version 1 "the adjusted value of {n}" using vocabulary::transform(n) End expression',
    'Use expression adjusted version 1',
    'Display "adaptive"',
    `Yield (the adjusted value of 5) + right::value(3) + ${local}`,
    "",
  ].join("\n");
}

function vocabularySource(version, phrase, offset) {
  return [
    'Import "shared.syl" as shared',
    `Define expression lift version ${version} "${phrase} {n}" using shared::augment(n) End expression`,
    `Use expression lift version ${version}`,
    `Export Function transform(n: Int) returns Int Return (${phrase} n) + ${offset} End function`,
    "",
  ].join("\n");
}

function writeUpdates(root, updates = {}) {
  for (const [name, source] of Object.entries(updates)) {
    const file = path.join(root, name);
    if (source === null) fs.unlinkSync(file);
    else fs.writeFileSync(file, source);
  }
}

function reference(compiler, operation, edition, target, input, root, output) {
  const args = [operation, "--edition", edition, input, "--target", target];
  if (output) args.push("-o", output);
  return invoke(compiler, args, root);
}

function checkParity(receipt, ordinary, context) {
  assert.deepEqual({ status: receipt.status, stdout: "", stderr: receipt.diagnostic }, ordinary, context);
}

function checkExpected(result, expectedError, context) {
  if (expectedError === undefined) assert.deepEqual(result, success, context);
  else {
    assert.equal(result.status, 1, context);
    assert.equal(result.stdout, "", context);
    assert.match(result.stderr, expectedError, context);
  }
}

function checkReuse(name, receipts) {
  const expectations = {
    initial: { units: 4, incremental: [4, 0], cached: [4, 0] },
    unchanged: { units: 4, incremental: [0, 4], cached: [0, 4] },
    "entry edit": { units: 4, incremental: [1, 3], cached: [1, 3] },
    "imported vocabulary edit": { units: 4, incremental: [1, 3], cached: [1, 3] },
    "original vocabulary restored": { units: 4, incremental: [1, 3], cached: [0, 4] },
    "dependency removed from graph": { units: 3, incremental: [1, 2], cached: [1, 2] },
    "dependency re-added": { units: 4 },
    "edition change": { units: 1, incremental: [1, 0], cached: [1, 0] },
    "p32 width change": { units: 1, incremental: [1, 0], cached: [1, 0] },
    "p64 width restored": { units: 1, incremental: [1, 0], cached: [0, 1] },
  };
  const expected = expectations[name];
  if (!expected) return;
  for (const mode of modes) {
    const { parsed, reused, rejected } = receipts[mode];
    assert.equal(parsed + reused, expected.units, `${mode}: ${name} reachable units`);
    assert.equal(rejected, 0, `${mode}: ${name} unexpected cache rejection`);
    const counts = expected[mode] ?? (["full", "parallel"].includes(mode) ? [expected.units, 0] : null);
    if (counts) assert.deepEqual([parsed, reused], counts, `${mode}: ${name} parse/reuse`);
  }
  if (name === "entry edit" || name === "imported vocabulary edit") {
    assert.equal(receipts.incremental.invalidated, 1, name);
  }
  if (name === "dependency removed from graph") assert.equal(receipts.incremental.invalidated, 2, name);
  if (name === "initial") assert(receipts.parallel.workers >= 2 && receipts.parallel.workers <= 4,
    "parallel mode must demonstrate bounded concurrent work on this fixture");
}

async function replay(compiler, root) {
  const vocabulary = vocabularySource(1, "the raised value of", 1);
  const editedVocabulary = vocabularySource(2, "the lifted value of", 7);
  const twoErrors = [
    'Function first() returns Int Return "first" End function',
    'Function second() returns Int Return "second" End function',
    "Yield first() + second()\n",
  ].join("\n");
  const steps = [
    { name: "initial", updates: {
      "main.syl": entrySource(1),
      "vocabulary.syl": vocabulary,
      "right.syl": 'Import "shared.syl" as shared\nExport Function value(n: Int) returns Int Return shared::augment(n) + 2 End function\n',
      "shared.syl": "Export Function augment(n: Int) returns Int Return n + 1 End function\n",
    }, stdout: "adaptive\n14\n" },
    { name: "unchanged" },
    { name: "entry edit", updates: { "main.syl": entrySource(3) }, stdout: "adaptive\n16\n" },
    { name: "imported vocabulary edit", updates: { "vocabulary.syl": editedVocabulary }, stdout: "adaptive\n22\n" },
    { name: "original vocabulary restored", updates: { "vocabulary.syl": vocabulary } },
    { name: "dependency removed from graph", updates: { "main.syl": entrySource(3, false) }, stdout: "adaptive\n9\n" },
    { name: "missing dependency", updates: { "main.syl": entrySource(3), "vocabulary.syl": null }, error: /error M002\b/ },
    { name: "dependency re-added", updates: { "vocabulary.syl": editedVocabulary }, stdout: "adaptive\n22\n" },
    { name: "edition change", edition: "genesis", error: /error G006\b/ },
    { name: "edition restored" },
    { name: "p64 wide literal", edition: "genesis", updates: { "main.syl": "Yield 2147483648\n" }, stdout: "2147483648\n" },
    { name: "p32 width change", edition: "genesis", target: "p32", error: /error G008\b/ },
    { name: "p64 width restored", edition: "genesis" },
    { name: "two invalid bodies", updates: { "main.syl": twoErrors }, error: /error G005\b/ },
    { name: "two invalid bodies repeated", error: /error G005\b/ },
    { name: "runtime fault after repair", updates: { "main.syl": 'Display "adaptive"\nYield 1 / 0\n' },
      stdout: "adaptive\n", runStatus: 1, runStderr: "R002\n" },
  ];
  const input = path.join(root, "main.syl");
  const sessions = modes.map((mode) => new CompilationSession(compiler, mode, root));
  const reports = [];
  try {
    for (const [index, step] of steps.entries()) {
      const { name, updates, edition = "evolution", target = "p64", error, stdout,
        runStatus = 0, runStderr = "" } = step;
      writeUpdates(root, updates);
      const ordinary = reference(compiler, "check", edition, target, input, root);
      checkExpected(ordinary, error, name);
      const checks = {};
      for (const session of sessions) {
        const receipt = await session.request("check", edition, target, input);
        checkParity(receipt, ordinary, `${session.mode}: ${name}`);
        checks[session.mode] = receipt;
      }
      const report = { name, checks };
      reports.push(report);
      checkReuse(name, checks);
      if (stdout === undefined && (error === undefined || target === "p32")) continue;

      const referenceOutput = path.join(root, `${index}-reference.exe`);
      const expectedBuild = reference(compiler, "build", edition, target, input, root, referenceOutput);
      checkExpected(expectedBuild, error, name);
      const expectedRun = { status: runStatus, stdout, stderr: runStderr };
      if (error === undefined) assert.deepEqual(invoke(referenceOutput, [], root), expectedRun, name);
      else assert(!fs.existsSync(referenceOutput), name);
      report.builds = {};
      report.native = error === undefined ? expectedRun : { imageProduced: false };
      for (const session of sessions) {
        const output = path.join(root, `${index}-${session.mode}.exe`);
        const build = await session.request("build", edition, target, input, output);
        checkParity(build, expectedBuild, `${session.mode}: ${name} build`);
        if (error === undefined) assert.deepEqual(invoke(output, [], root), expectedRun, `${session.mode}: ${name} run`);
        else assert(!fs.existsSync(output), `${session.mode}: ${name} published an invalid image`);
        report.builds[session.mode] = build;
      }
    }

    const invalid = steps.find((step) => step.name === "two invalid bodies");
    writeUpdates(root, invalid.updates);
    const ordinary = reference(compiler, "check", "evolution", "p64", input, root);
    const parallel = sessions.find((session) => session.mode === "parallel");
    const concurrent = new CompilationSession(compiler, "parallel", root);
    try {
      const outcomes = await Promise.allSettled([parallel, concurrent].map(async (session) => {
        for (let index = 0; index < 8; index += 1) {
          checkParity(await session.request("check", "evolution", "p64", input), ordinary, "concurrent diagnostics");
        }
      }));
      for (const outcome of outcomes) if (outcome.status === "rejected") throw outcome.reason;
      await concurrent.finish();
    } finally {
      await concurrent.abort();
    }
    await Promise.all(sessions.map((session) => session.finish()));
    return reports;
  } finally {
    await Promise.all(sessions.map((session) => session.abort()));
  }
}

async function main() {
  const [binary] = process.argv.slice(2);
  assert(binary && process.platform === "win32", "usage: node tests/audit/adaptive-compilation.cjs <syle.exe>");
  const compiler = fs.realpathSync(binary);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "syle-adaptive-audit-"));
  try {
    const cases = await replay(compiler, root);
    console.log(JSON.stringify({ status: "PASS", modes, concurrentSessions: 2, concurrentRequests: 16, cases }, null, 2));
  } finally {
    fs.rmSync(root, { recursive: true });
  }
}

module.exports = { CompilationSession, compilerEnvironment, invoke, modes, writeUpdates };
if (require.main === module) main().catch((error) => { console.error(error); process.exitCode = 1; });
