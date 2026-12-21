// Exact source/diagnostic/definition witnesses through the native editor process.
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { mkdtempSync, readFileSync, writeFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const path = require("node:path");

const [compiler] = process.argv.slice(2);
assert(compiler && process.platform === "win32", "supply the Windows editor-enabled syle.exe");
const scratch = mkdtempSync(path.join(tmpdir(), "syle-editor-engine-"));
const entry = path.join(scratch, "main.syl");
const library = path.join(scratch, "library.syl");
const original = "Export Function twice(n: Int) returns Int Return n+n End function\n";

function word(number) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32LE(number);
  return bytes;
}
function frame(value) {
  const bytes = Buffer.from(value);
  return [word(bytes.length), bytes];
}
function inspect(source, { edition = "evolution", target = "p64", format = false, overlays = [], file = entry } = {}) {
  const contents = [...frame(source), word(overlays.length)];
  for (const [name, bytes] of overlays) contents.push(...frame(name), ...frame(bytes));
  const observation = spawnSync(compiler, [
    "editor", file, "--edition", edition, "--target", target, ...(format ? ["--format"] : [])
  ], { input: Buffer.concat(contents), encoding: "utf8", timeout: 15_000, maxBuffer: 17 * 1024 * 1024 });
  assert.equal(observation.status, 0, observation.stderr || observation.error);
  assert.equal(observation.stderr, "");
  return JSON.parse(observation.stdout);
}
function link(out, start, end, file, targetStart, targetEnd) {
  assert(out.definitions.some((reference) => {
    const expected = { start, end, file, targetStart, targetEnd };
    return Object.keys(expected).every((key) =>
      JSON.stringify(key === "file" ? path.normalize(reference[key]) : reference[key]) === JSON.stringify(expected[key]));
  }), JSON.stringify(out.definitions));
}
function parity(source, edition, target, expected) {
  writeFileSync(entry, source);
  const result = spawnSync(compiler, ["check", "--edition", edition, entry, "--target", target], {
    encoding: "utf8", timeout: 15_000
  });
  const observed = inspect(source, { edition, target });
  assert.equal(observed.diagnostic?.code ?? null, expected);
  if (expected === null) assert.equal(result.status, 0, result.stderr);
  else {
    assert.equal(result.status, 1);
    assert(result.stderr.includes("error " + expected + " "), result.stderr);
  }
  return observed;
}

try {
  const imported = 'Import "library.syl" as math\nYield math::twice(4)';
  const vocabulary = [
    'Define expression doubled version 1 "the double of {value}" using twice(value) End expression',
    'Use expression doubled version 1',
    'Function twice(n: Int) returns Int Return n+n End function',
    'Let operand be 4 Yield the double of operand'
  ].join("\n");
  writeFileSync(library, original);
  for (const target of ["p32", "p64"]) {
    const genesis = parity("Let x be 1 Yield x", "genesis", target, null);
    link(genesis, [0, 17], [0, 18], entry, [0, 4], [0, 5]);
    assert.equal(inspect("Let x be 1 Yield x", { edition: "genesis", target, format: true }).formatted,
      "Let x be 1\nYield x\n");
    parity(imported, "genesis", target, "G006");
    const crossFile = parity(imported, "evolution", target, null);
    link(crossFile, [0, 7], [0, 20], library, [0, 0], [0, 0]);
    link(crossFile, [1, 6], [1, 10], entry, [0, 24], [0, 28]);
    link(crossFile, [1, 12], [1, 17], library, [0, 16], [0, 21]);

    const hidden = inspect(imported, { target, overlays: [["library.syl", original.slice(7)]], format: true });
    assert.equal(hidden.diagnostic.code, "G001");
    assert.deepEqual(hidden.diagnostic.related[0].start, [0, 9]);
    assert.deepEqual(hidden.definitions, []);
    assert.equal(hidden.formatted, null);
    assert.equal(readFileSync(library, "utf8"), original);

    const phrase = parity(vocabulary, "evolution", target, null);
    link(phrase, [1, 15], [1, 22], entry, [0, 18], [0, 25]);
    link(phrase, [3, 23], [3, 26], entry, [0, 18], [0, 25]);
    link(phrase, [3, 37], [3, 44], entry, [3, 4], [3, 11]);
    assert(phrase.tokens.some(token => token.type === 10 && token.start.join() === "3,23"));
    const wrongVersion = parity(vocabulary.replace("Use expression doubled version 1",
      "Use expression doubled version 2"), "evolution", target, "G019");
    assert.deepEqual(wrongVersion.definitions, []);
    const missing = parity('Display "😀"\r\nDisplay "😀" Yield missing', "evolution", target, "G001");
    assert.deepEqual(missing.diagnostic.start, [1, 19]);
    assert.deepEqual(missing.diagnostic.end, [1, 26]);
    const scope = parity("If true then inside=1 End if Yield inside", "evolution", target, "G001");
    assert.equal(scope.diagnostic.related.length, 1);
    assert.deepEqual(scope.definitions, []);
    const invalid = inspect("Yield 0 // unsupported comment", { target, format: true });
    assert(invalid.diagnostic);
    assert.equal(invalid.formatted, null);
  }

  writeFileSync(entry, imported);
  writeFileSync(library, Buffer.concat([
    Buffer.from('Export Function bad() returns Text\r\nReturn "😀'),
    Buffer.from([0xff]),
    Buffer.from('"\r\nEnd function')
  ]));
  const invalidImport = inspect(imported);
  assert.equal(invalidImport.diagnostic.code, "G007");
  assert.equal(path.normalize(invalidImport.diagnostic.file), library);
  assert.deepEqual(invalidImport.diagnostic.start, [1, 10]);
  assert.deepEqual(invalidImport.diagnostic.end, [1, 11]);
  const checked = inspect(original, { file: library, format: true });
  assert.equal(checked.diagnostic, null, JSON.stringify(checked.diagnostic));
  assert(checked.formatted.includes("    Return n + n\n"));
  assert.equal(inspect(checked.formatted, { file: library, format: true }).formatted, checked.formatted);

  console.log(JSON.stringify({
    status: "PASS",
    profiles: ["P32", "P64"],
    editionDiagnosticParity: true,
    localAndImportDefinitions: true,
    privateScopeAndVocabulary: true,
    utf16InvalidDependency: true,
    formatterAndReadOnlySnapshots: true
  }));
} finally {
  rmSync(scratch, { recursive: true });
}
