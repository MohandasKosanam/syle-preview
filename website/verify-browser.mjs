import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { examples } from "./examples.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const [nativeArgument, ...extra] = process.argv.slice(2);
assert.equal(extra.length, 0, "Usage: node website/verify-browser.mjs [Windows syle.exe]");
const native = nativeArgument ? resolve(nativeArgument) : null;
assert(!native || process.platform === "win32", "Native reference verification uses Windows P64.");
const temp = await mkdtemp(join(tmpdir(), "syle-browser-conformance-"));
const wasmBytes = await readFile(join(root, "website", "dist", "assets", "syle-browser.wasm"));
const hash = (data) => createHash("sha256").update(data).digest("hex");
const module = await WebAssembly.compile(wasmBytes);
assert.deepEqual(WebAssembly.Module.imports(module), []);
const exports = [
  "memory", "syle_abi_version", "syle_alloc", "syle_compile", "syle_execute",
  "syle_format", "syle_response_len", "syle_response_ptr",
];
assert.deepEqual(WebAssembly.Module.exports(module).map((e) => e.name).sort(), exports.sort());

function memoryLimit(bytes) {
  let cursor = 8;
  function number() {
    let value = 0;
    let exponent = 0;
    while (cursor < bytes.length && exponent <= 28) {
      const byte = bytes[cursor++];
      value += (byte & 127) * 2 ** exponent;
      if (byte < 128) return value;
      exponent += 7;
    }
    throw new Error("Invalid WebAssembly section length.");
  }
  while (cursor < bytes.length) {
    const section = bytes[cursor++];
    const length = number();
    const end = cursor + length;
    assert(end <= bytes.length);
    if (section === 5) {
      assert.equal(number(), 1, "single linear memory");
      assert.equal(number(), 1, "unshared memory must declare a maximum");
      const minimum = number();
      const maximum = number();
      assert.equal(cursor, end);
      assert(minimum <= maximum);
      return maximum * 65_536;
    }
    cursor = end;
  }
  throw new Error("Missing WebAssembly memory.");
}

assert.equal(memoryLimit(wasmBytes), 64 * 1024 * 1024);
const { exports: wasm } = await WebAssembly.instantiate(module);
assert.equal(wasm.syle_abi_version(), 2);

function reply() {
  const address = wasm.syle_response_ptr();
  const length = wasm.syle_response_len();
  assert(length > 0 && length <= 512 * 1024);
  assert(address >= 0 && length <= wasm.memory.buffer.byteLength - address);
  return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(
    new Uint8Array(wasm.memory.buffer, address, length),
  ));
}
function observe({ source, stdin = "", edition = "evolution", check = false }) {
  const text = Buffer.from(source);
  const input = Buffer.from(stdin);
  const address = wasm.syle_alloc(text.length + input.length);
  assert(address > 0);
  const memory = new Uint8Array(wasm.memory.buffer, address, text.length + input.length);
  memory.set(text);
  memory.set(input, text.length);
  const ready = wasm.syle_compile(edition === "genesis" ? 0 : 1, text.length);
  const compiled = reply();
  if (ready === 0 || check) {
    assert.equal(ready, Number(compiled.status === "ok"));
    return compiled;
  }
  assert.equal(ready, 1);
  assert.deepEqual(compiled, { status: "ok", stdout: "", stderr: "", exit: null, diagnostic: null, formatted: null });
  wasm.syle_execute();
  return reply();
}

const fixtures = [
  ...examples.map(({ id, edition, source, stdin, output }) => ({ id, edition, source, stdin, stdout: output })),
  { id: "edited", edition: "genesis", source: examples[0].source.replace("7", "9"), stdout: "14\n" },
  { id: "lazy-genesis", edition: "genesis", source: "Yield if 2 > 1 then 17 else (1 / 0)", stdout: "17\n" },
  { id: "p64-precision", edition: "genesis", source: "Yield 9007199254740993 + 2", stdout: "9007199254740995\n" },
  { id: "p64-overflow", edition: "genesis", source: "Yield 9223372036854775807 + 1", status: "runtime-error", stderr: "R001\n" },
  { id: "p64-divide-zero", edition: "genesis", source: "Yield 1 / 0", status: "runtime-error", stderr: "R002\n" },
  { id: "recursive-english", source: await readFile(join(root, "examples/evolution/recursive-factorial-english.syl"), "utf8"), stdout: "120\n" },
  { id: "loop-transfers", source: await readFile(join(root, "examples/evolution/loop-control/acceptance.syl"), "utf8"), stdout: "6\n" },
  { id: "text-input", source: "Read message as Text\nDisplay message\nYield scalarLength(message)", stdin: "café 🖤\r\n", stdout: "café 🖤\n6\n" },
  { id: "bool-input", source: "Read answer as Bool\nIf answer then\n    Display \"yes\"\nelse\n    Display \"no\"\nEnd if\nYield 0", stdin: "false\n", stdout: "no\n0\n" },
  { id: "typed-invalid", source: "Read amount as Int\nYield amount", stdin: "no\n", status: "runtime-error", stderr: "R003\n" },
  { id: "text-equal", source: "message = \"one\"\nother = \"one\"\nDisplay textEquals(message, other)\nYield byteLength(message)", stdout: "true\n3\n" },
  { id: "bounds", source: "values = [7, 9]\nYield values[2]", status: "runtime-error", stderr: "R007\n" },
  { id: "partial-fault", source: "Display \"before\"\nYield 1 / 0", stdout: "before\n", status: "runtime-error", stderr: "R002\n" },
  { id: "recursion-limit", source: "Function descend(n: Int) returns Int\n    Return descend(n)\nEnd function\nYield descend(1)", status: "runtime-error", stderr: "R005\n" },
  { id: "check-without-running", source: "Display \"must not run\"\nYield 1 / 0", check: true },
  { id: "invalid-syntax", edition: "genesis", source: "Yield (9 + )", status: "compile-error" },
  { id: "invalid-type", source: "Yield true + 1", status: "compile-error" },
  { id: "unicode-diagnostic", source: 'Display "é🌱"\r\nYield missing', status: "compile-error",
    span: { code: "G001", start: Buffer.byteLength('Display "é🌱"\r\nYield '), length: 7, line: 2, column: 7 } },
  { id: "import-denied", source: 'Import "unused.syl" as rules\nYield 0', status: "compile-error", native: false },
  {"id":"file-denied","source":"Require input file unused\nYield 0","status":"unsupported","native":false},
  {"id":"foreign-denied","source":"External Function score(n: Int) returns Int From \"math\" symbol \"syle_ext_score\" ABI \"windows-x64-c-v1\" End external\nYield 0","status":"unsupported","native":false},
  { id: "optional-denied", source: "response = Read line as Int End read\nYield 0", status: "unsupported", native: false },
  { id: "fuel", source: "While true do\nEnd while\nYield 0", status: "limit", native: false },
  { id: "output-limit", source: 'Repeat 512 do\n    Display "' + "é".repeat(32) + "x".repeat(63) + '"\nEnd repeat\nYield 0',
    stdout: ("é".repeat(32) + "x".repeat(63) + "\n").repeat(512), status: "limit", native: false },
  { id: "payload-limit", source: 'Function f(n: Int) returns Int\n    value = "' + "x".repeat(17_000) +
    '"\n    Return f(n + byteLength(value))\nEnd function\nYield f(0)', status: "limit", native: false },
  { id: "frame-limit", source: "Function f(n: Int) returns Int\n" +
    Array.from({ length: 192 }, (_, index) => "    slot" + index + " = n\n").join("") +
    "    Return f(n)\nEnd function\nYield f(0)", status: "limit", native: false },
  { id: "source-limit", edition: "genesis", source: " ".repeat(32 * 1024 + 1) + "Yield 0", status: "limit", native: false },
  { id: "stdin-limit", source: "Read value as Int\nYield value", stdin: " ".repeat(64 * 1024 + 1), status: "limit", native: false },
  { id: "recovery", edition: "genesis", source: "Yield 8", stdout: "8\n" },
];

async function reference(test, outcome) {
  const file = join(temp, test.id + ".syl");
  const exe = join(temp, test.id + ".exe");
  await writeFile(file, test.source, { flag: "wx" });
  const invoke = (program, args, input = "") => {
    const result = spawnSync(program, args, { cwd: temp, input: Buffer.from(input), timeout: 30000, windowsHide: true });
    assert(!result.error && result.signal === null, test.id + " native reference launch");
    return result;
  };
  const flags = ["--edition", test.edition ?? "evolution", file, "--target", "p64"];
  const checked = invoke(native, ["check", ...flags]);
  if (outcome.status === "compile-error") {
    assert.notEqual(checked.status, 0, test.id);
    assert(checked.stderr.toString("utf8").includes(outcome.diagnostic.code), test.id + " native diagnostic");
    return;
  }
  assert.equal(checked.status, 0, checked.stderr.toString("utf8"));
  if (test.check) return;
  const built = invoke(native, ["build", ...flags, "-o", exe]);
  assert.equal(built.status, 0, built.stderr.toString("utf8"));
  const actual = invoke(exe, [], test.stdin);
  assert.equal(actual.status, outcome.exit, test.id + " native exit");
  assert.deepEqual(actual.stdout, Buffer.from(outcome.stdout), test.id + " native stdout");
  assert.deepEqual(actual.stderr, Buffer.from(outcome.stderr), test.id + " native stderr");
}

const receipts = [];
const compilerHash = native ? hash(await readFile(native)) : null;
for (const test of fixtures) {
  const expectedStatus = test.status ?? "ok";
  const result = observe(test);
  assert.equal(result.status, expectedStatus, test.id + ": " + result.stderr);
  assert.equal(result.stdout, test.stdout ?? "", test.id + " stdout");
  if (expectedStatus === "runtime-error") {
    assert.equal(result.stderr, test.stderr, test.id + " fault");
    assert.equal(result.exit, 1, test.id);
  } else if (expectedStatus === "ok") {
    assert.equal(result.stderr, "", test.id);
    assert.equal(result.exit, test.check ? null : 0, test.id);
  } else {
    assert.equal(result.exit, null, test.id);
    if (expectedStatus !== "limit") assert(result.diagnostic?.line >= 1, test.id + " source diagnostic");
  }
  if (test.span) {
    const diagnostic = result.diagnostic;
    const { code, start, length, line, column } = test.span;
    assert.deepEqual(
      [diagnostic.code, diagnostic.start, diagnostic.end, diagnostic.line, diagnostic.column],
      [code, start, start + length, line, column],
    );
  }
  const usedNative = Boolean(native && test.native !== false);
  if (usedNative) await reference(test, result);
  receipts.push({
    id: test.id, sourceSha256: hash(test.source), status: result.status, exit: result.exit,
    stdoutBytes: Buffer.byteLength(result.stdout), stdoutSha256: hash(result.stdout),
    stderr: result.stderr, diagnostic: result.diagnostic, native: usedNative,
  });
}
function format({ source, edition = "evolution" }) {
  const text = Buffer.from(source);
  const pointer = wasm.syle_alloc(text.length);
  assert(pointer > 0);
  new Uint8Array(wasm.memory.buffer, pointer, text.length).set(text);
  const ready = wasm.syle_format(edition === "genesis" ? 0 : 1, text.length);
  const result = reply();
  assert.equal(ready, Number(result.status === "ok"));
  assert.equal(result.exit, null);
  assert.equal(result.stdout, "");
  if (ready === 1) {
    assert.equal(typeof result.formatted, "string");
    assert.equal(result.stderr, "");
    assert.equal(result.diagnostic, null);
  } else {
    assert.equal(result.formatted, null);
  }
  return result;
}

const formatFixtures = [
  { id: "format-genesis-english", edition: "genesis", source: " Let   x be 7\r\n   y=5 Yield x plus y ", expected: "Let x be 7\ny = 5\nYield x plus y\n" },
  { id: "format-genesis-symbolic", edition: "genesis", source: "x=7 y=5.Yield x+y.", expected: "x = 7\ny = 5.\nYield x + y.\n" },
  { id: "format-function", source: "Function f(n:Int) returns Int Return n+1 End function Yield f(7)", expected: "Function f(n: Int) returns Int\n    Return n + 1\nEnd function\nYield f(7)\n" },
  { id: "format-blocks", source: "x=0 While x<3 do If x==1 then Set x to x plus 1 else Set x to x+1 End if End while Yield x",
    expected: "x = 0\nWhile x < 3 do\n    If x == 1 then\n        Set x to x plus 1\n    else\n        Set x to x + 1\n    End if\nEnd while\nYield x\n" },
  { id: "format-text", source: 'message="é // # /* \\"quoted\\" \\\\"  Display message Yield 0',
    expected: 'message = "é // # /* \\"quoted\\" \\\\"\nDisplay message\nYield 0\n' },
  { id: "format-sign", source: "x=-9223372036854775808  y=- 7 Yield x", expected: "x = -9223372036854775808\ny = - 7\nYield x\n" },
  { id: "format-fault", edition: "genesis", source: "Yield 1/0", expected: "Yield 1 / 0\n" },
  { id: "format-native-only", source: "Require input file source  Yield 0", expected: "Require input file source\nYield 0\n" },
  { id: "format-invalid", edition: "genesis", source: "Yield (1 + )", status: "compile-error" },
  { id: "format-unknown", edition: "genesis", source: "Yield missing", status: "compile-error", code: "G001" },
  { id: "format-comment", source: "Yield 0 # unsupported comment", status: "compile-error", code: "G006" },
  { id: "format-import", source: 'Import "rules.syl" as rules Yield 0', status: "compile-error", code: "M002", native: false },
  { id: "format-expansion", source: "If true then ".repeat(48) + "Display 0 ".repeat(200) + "End if ".repeat(48) + "Yield 0",
    status: "limit", native: false },
  { id: "format-source-limit", edition: "genesis", source: " ".repeat(32 * 1024) + "Yield 0", status: "limit", native: false },
];
const formatting = [];
for (const test of formatFixtures) {
  const result = format(test);
  assert.equal(result.status, test.status ?? "ok", test.id + ": " + result.stderr);
  if (result.status === "ok") {
    assert.equal(result.formatted, test.expected, test.id + " canonical spelling");
    assert.equal(format({ ...test, source: result.formatted }).formatted, result.formatted, test.id + " idempotence");
    const before = observe(test);
    const after = observe({ ...test, source: result.formatted });
    if (before.status === "unsupported") {
      assert.equal(after.status, before.status);
      assert.equal(after.diagnostic.code, before.diagnostic.code);
    } else {
      assert.deepEqual([after.status, after.stdout, after.stderr, after.exit], [before.status, before.stdout, before.stderr, before.exit], test.id + " execution");
    }
  }
  if (test.code) assert.equal(result.diagnostic?.code, test.code, test.id);
  const usedNative = Boolean(native && test.native !== false);
  if (usedNative) {
    const path = join(temp, test.id + ".syl");
    await writeFile(path, test.source, { flag: "wx" });
    const invoke = (...options) => {
      const r = spawnSync(native, ["fmt", "--edition", test.edition ?? "evolution", path, ...options],
        { cwd: temp, timeout: 30000, windowsHide: true });
      assert(!r.error && r.signal === null, test.id);
      return r;
    };
    const changed = await readFile(path, "utf8");
    const checked = invoke("--check");
    assert.equal(await readFile(path, "utf8"), changed);
    const formatted = invoke();
    if (result.status === "ok") {
      assert.equal(checked.status, Number(changed !== result.formatted), test.id);
      assert.equal(formatted.status, 0, formatted.stderr.toString("utf8"));
      assert.equal(await readFile(path, "utf8"), result.formatted);
      assert.equal(invoke("--check").status, 0);
    } else {
      assert.equal(checked.status, 1, test.id);
      assert.equal(formatted.status, 1, test.id);
      assert.equal(await readFile(path, "utf8"), changed);
      if (result.diagnostic) assert(formatted.stderr.toString("utf8").includes(result.diagnostic.code), test.id);
    }
  }
  formatting.push({ id: test.id, sourceSha256: hash(test.source), status: result.status, diagnostic: result.diagnostic,
    formattedSha256: result.formatted === null ? null : hash(result.formatted), native: usedNative });
}

if (native) assert.equal(hash(await readFile(native)), compilerHash);
const provenance = { wasmSha256: hash(wasmBytes), memoryBytes: memoryLimit(wasmBytes), compilerHash, fixtures: receipts, formatting };
await writeFile(join(temp, "receipt.json"), JSON.stringify(provenance, null, 2) + "\n", { flag: "wx" });
console.log(JSON.stringify({
  browserCases: receipts.length, formatterCases: formatting.length, formatterNativeComparisons: formatting.filter(row => row.native).length, nativeComparisons: receipts.filter(({ native }) => native).length,
  wasmBytes: wasmBytes.length, memoryBytes: provenance.memoryBytes, wasmSha256: provenance.wasmSha256,
  receipt: join(temp, "receipt.json"),
}, null, 2));
