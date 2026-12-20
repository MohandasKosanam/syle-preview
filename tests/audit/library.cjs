// Run after both Cargo test configurations. Write stdout as raw LF bytes.
// node tests/audit/library.cjs DIRECTORY > SYL-020-conformance-results.tsv
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const directory = path.resolve(process.argv[2]);
const previous = execFileSync(process.execPath, [path.join(__dirname, "modules.cjs"), directory],
  { maxBuffer: 8 * 1024 * 1024 });
assert.deepEqual(previous, fs.readFileSync(path.join(__dirname, "../../docs/reviews/SYL-019-conformance-results.tsv")),
  "SYL-019 ledger differs from the stored record");

function matched(suite) {
  const read = prefix => fs.readFileSync(path.join(directory, `${prefix}-${suite}_.tsv`));
  const debug = read("test");
  assert.deepEqual(debug, read("testrel"), `${suite} differs across configurations`);
  const bytes = debug.toString("utf8");
  assert.ok(bytes.endsWith("\n") && !bytes.includes("\r"), suite);
  return bytes.slice(0, -1).split("\n").slice(1).map(row => row.split("\t"));
}

function hex(value) {
  assert.match(value, /^(?:-|(?:[0-9a-f]{2})+)$/);
}

const traces = new Map();
for (const row of matched("LIBRARY_ACCOUNT")) {
  assert.equal(row.length, 28);
  const [id, allocations, moves, views, starts, forwards, ends, attempts, frees, live, fail,
    exit, out, err, pass, text, sizes, reserves, lengths, reads, writes, initialized,
    exclusive, reborrows, suspends, restores, active, traversals] = row;
  assert.ok(!traces.has(id), id);
  for (const field of [...row.slice(1, 12), text, ...row.slice(17)]) {
    assert.match(field, /^(?:0|[1-9][0-9]*)$/, id);
  }
  assert.equal(pass, "PASS", id);
  assert.equal(allocations, frees, id);
  assert.equal(attempts, frees, id);
  assert.equal(live, "0", id);
  assert.equal(active, "0", id);
  assert.equal(+starts + +forwards + +exclusive + +reborrows + +reserves, +ends, id);
  assert.ok(+traversals <= +starts + +forwards, id);
  assert.equal(sizes ? sizes.split(",").length : 0, +allocations, id);
  assert.ok(exit === "0" || exit === "1", id);
  if (exit === "0") {
    assert.equal(err, "-", id);
    assert.equal(suspends, restores, id);
  } else {
    assert.match(Buffer.from(err, "hex").toString("utf8"), /^R00[1-8]\n$/);
    assert.ok(+restores <= +suspends, id);
  }
  hex(out);
  hex(err);

  const triple = `exit=${exit} stdout=${out} stderr=${err}`;
  const expectations = {
    "lib-sum-max-size": [sizes, "i32800"],
    "lib-count-true-max-size": [sizes, "b4128"],
    "lib-index-first": [reads, "1"],
    "lib-index-interior-first": [reads, "2"],
    "lib-text-first-equals": [text, "2"],
    "lib-text-second-equals": [text, "4"],
    "lib-text-repeated-shared": [text, "3"],
    "lib-join-empty-tail": [allocations, "4"],
    "lib-join-nonempty-tail": [allocations, "5"],
    "lib-join-text-max": [sizes, "t65567,t32,t33,t65567,t65568"],
    "lib-join-first-allocation-fault": [fail, "4"],
    "lib-join-last-allocation-fault": [fail, "5"],
    "lib-native-fault-during-exclusive-reborrow": [String(+suspends - +restores), "1"],
  };
  if (Object.hasOwn(expectations, id)) assert.equal(...expectations[id], id);
  traces.set(id, {
    fail,
    triple,
    values: [allocations, moves, views, starts, forwards, ends, attempts, frees, live, fail,
      text, sizes || "-", reserves, lengths, reads, writes, initialized, exclusive, reborrows,
      suspends, restores, active, traversals],
  });
}

const ledger = [previous.toString().split("\n", 1)[0]];
const covered = new Map();
for (const row of matched("LIBRARY")) {
  assert.equal(row.length, 8);
  const [id, edition, profile, stage, input, expected, actual, result] = row;
  assert.match(id, /^lib-[a-z0-9-]+$/);
  assert.equal(edition, "evolution", id);
  assert.equal(expected, actual, id);
  assert.equal(result, "PASS", id);
  hex(input);
  const profiles = covered.get(id) || new Set();
  assert.ok(!profiles.has(profile), id);
  profiles.add(profile);
  covered.set(id, profiles);
  ledger.push([...row.slice(0, 7), ...Array(23).fill("-"), result].join("\t"));

  if (stage === "compile rejection") {
    assert.match(expected, /^[a-z.-]+\.syl [A-Z][0-9]{3}$/, id);
    continue;
  }
  const injected = stage === "injected allocation failure observer";
  const triple = /^exit=[01] stdout=(\S+) stderr=(\S+)$/.exec(expected);
  assert.ok(triple, id);
  hex(triple[1]);
  hex(triple[2]);
  if (!injected) assert.equal(stage, profile === "P32" ? "target IR observer" : "native PE", id);
  if (profile !== "P64") continue;
  const trace = traces.get(id);
  assert.ok(trace, id);
  assert.equal(trace.triple, expected, id);
  assert.equal(+trace.fail > 0, injected, id);
  ledger.push([id, edition, profile, "instrumented native PE", input, expected,
    trace.triple, ...trace.values, result].join("\t"));
  traces.delete(id);
}
assert.equal(traces.size, 0);
for (const [id, profiles] of covered) assert.deepEqual(profiles, new Set(["P32", "P64"]), id);
const seedIds = [...covered.keys()].filter(id => id.startsWith("lib-seed-"));
assert.deepEqual(seedIds, Array.from({ length: 64 }, (_, i) => `lib-seed-${String(i).padStart(2, "0")}`));
assert.ok(covered.size - seedIds.length >= 80);

const authorityProfiles = new Map();
for (const row of matched("LIBRARY_AUTHORITY")) {
  assert.equal(row.length, 8);
  const [id, edition, profile, stage, input, expected, observed, status] = row;
  assert.match(id, /^authority-(candidate|application|control)-[a-z/-]+\.syl::[A-Za-z][A-Za-z0-9]*$/);
  assert.equal(edition, "evolution", id);
  assert.equal(stage, "typed IR authority", id);
  assert.equal(input, "-", id);
  assert.equal(expected, observed, id);
  assert.equal(status, "PASS", id);
  const profiles = authorityProfiles.get(id) || new Set();
  assert.ok(!profiles.has(profile), id);
  profiles.add(profile);
  authorityProfiles.set(id, profiles);
  ledger.push([...row.slice(0, 7), ...Array(23).fill("-"), status].join("\t"));
}
for (const [id, profiles] of authorityProfiles) assert.deepEqual(profiles, new Set(["P32", "P64"]), id);
const authorityIds = [...authorityProfiles.keys()];
for (const [scope, count] of [["candidate", 22], ["application", 20], ["control", 5]]) {
  assert.equal(authorityIds.filter(id => id.startsWith(`authority-${scope}-`)).length, count, scope);
}
process.stdout.write(ledger.join("\n") + "\n");
