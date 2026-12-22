"use strict";

// SYL-051 / SYL-STD-003 / SYL-SEC-001 / SYL-GRAM-003 / V33.
// Windows local-source qualification; the compiler and ordinary linker are
// supplied by the caller. All fixtures are generated in a private scratch root.
const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { CompilationSession, modes, invoke } = require("./adaptive-compilation.cjs");

const success = { status: 0, stdout: "", stderr: "" };
const version = "1.0.0";
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hashFile = (file) => digest(fs.readFileSync(file));
const lines = (...records) => records.join("\n") + "\n";
const pkgFile = (name) => `packages/${name}/Syle.package`;
const sourceFile = (name, source) => `packages/${name}/src/${source}`;
const byName = (names) => [...names].sort();
const mainSource = lines(
  'Import "packages/a/lib.syl" as a',
  'Import "packages/b/lib.syl" as b',
  'Import "local.syl" as local',
  "values = [2, 3, 4]",
  "Display a::score(values)",
  "Display b::score(values)",
  "Yield local::finish(length(values))",
);
const localSource = "Export Function finish(n: Int) returns Int Return n + 42 End function\n";
const aSource = lines(
  'Import "packages/c/lib.syl" as c',
  "Export Function score(values: borrow Array<Int>) returns Int",
  "    Return c::announce(c::total(values)) + 2",
  "End function",
);
const bSource = lines(
  'Import "packages/c/lib.syl" as shared',
  "Export Function score(values: borrow Array<Int>) returns Int",
  "    Return shared::total(values) times 2",
  "End function",
);
const cSource = lines(
  'Import "helper.syl" as helper',
  "Export Function total(values: borrow Array<Int>) returns Int",
  "    Return helper::adjust(Sum of value for value in values End sum)",
  "End function",
  "Export Function announce(n: Int) returns Int",
  "    Return helper::announce(n)",
  "End function",
  "Function hidden(n: Int) returns Int Return n End function",
);
const helperSource = lines("Export Function adjust(n: Int) returns Int Return n + 1 End function",
  "Export Function announce(n: Int) returns Int", '    Display "c"', "    Return n + 1", "End function");
const unusedSource = "Export Function unused(n: Int) returns Int Return n times 3 End function\n";
const expectedNative = { status: 0, stdout: "c\n13\n20\n45\n", stderr: "" };

function write(root, relative, bytes) {
  const file = path.join(root, relative);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, bytes);
}

function makeFixture(root, options = {}) {
  const files = new Map([["main.syl", options.main ?? mainSource], ["local.syl", localSource]]);
  const packages = new Map();
  const make = (name, ceiling, sources, requires = []) => {
    const inventory = Object.entries(sources).sort(([x], [y]) => x < y ? -1 : x > y ? 1 : 0);
    for (const [source, bytes] of inventory) files.set(sourceFile(name, source), bytes);
    const manifest = lines("syle-package 1", "kind library", `name ${name}`, `version ${version}`,
      "edition evolution", "entry lib.syl", `authority ${ceiling}`,
      ...requires.map(([dep, pin]) => `requires ${dep} ${pin}`),
      ...inventory.map(([source, bytes]) => `source ${source} ${digest(bytes)}`));
    files.set(pkgFile(name), manifest);
    packages.set(name, { inventory, requires, pin: `${version} ${digest(manifest)}` });
  };
  make("c", options.cCeiling ?? "stdout", {
    "helper.syl": helperSource, "lib.syl": cSource, "unused.syl": unusedSource, ...options.cSources,
  }, options.cRequires);
  const pinC = packages.get("c").pin;
  make("a", options.aCeiling ?? "stdout", { "lib.syl": options.aSource ?? aSource }, [["c", pinC]]);
  make("b", "none", { "lib.syl": options.bSource ?? bSource }, [["c", options.bPin ?? pinC]]);
  const rootRequires = ["a", "b"].map((name) => [name, packages.get(name).pin]);
  const grants = (options.grants ?? [["a", "stdout"], ["c", "stdout"]]).map(([name, channel, pin]) =>
    `grant ${name} ${pin ?? packages.get(name)?.pin ?? `${version} ${"0".repeat(64)}`} ${channel}`);
  const rootManifest = lines("syle-package 1", "kind project", "name demo", `version ${version}`,
    "edition evolution", "entry main.syl",
    ...rootRequires.map(([name, pin]) => `requires ${name} ${pin}`), ...grants);
  files.set("Syle.package", rootManifest);

  // Independent lock oracle from the generated manifest bytes and graph.
  const names = byName(packages.keys());
  const edges = [...rootRequires.map(([name]) => `edge project ${name}`),
    ...names.flatMap((name) => packages.get(name).requires.map(([dep]) => `edge ${name} ${dep}`))].sort();
  const lock = lines("syle-lock 1", `root ${digest(rootManifest)}`,
    ...names.map((name) => `package ${name} ${packages.get(name).pin}`), ...edges,
    ...names.flatMap((name) => packages.get(name).inventory.map(([source, bytes]) =>
      `source ${name} ${source} ${digest(bytes)}`)), ...grants);
  for (const [name, bytes] of files) {
    // Invalid inventory spellings exercise metadata rejection without opening
    // an alternate data stream on the host.
    if (!name.includes(":")) write(root, name, bytes);
  }
  return { root, lock, files, hashes: Object.fromEntries([...files].map(([file, bytes]) => [file, digest(bytes)])) };
}

function currentHashes(fixture) {
  return Object.fromEntries([...fixture.files.keys(), "Syle.lock"].map((name) => {
    const file = path.join(fixture.root, name);
    return [name, fs.existsSync(file) ? hashFile(file) : null];
  }));
}

function expectFailure(result, code, context) {
  assert.equal(result.status, 1, `${context}: ${JSON.stringify(result)}`);
  assert.equal(result.stdout, "", context);
  assert.match(result.stderr, new RegExp(`\\b(?:${code})\\b`), context);
  assert(result.stderr.length > 4, context);
}

function concurrent(compiler, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(compiler, args, { cwd, windowsHide: true });
    let stdout = "", stderr = "";
    child.stdout.setEncoding("utf8").on("data", (data) => { stdout += data; });
    child.stderr.setEncoding("utf8").on("data", (data) => { stderr += data; });
    const timer = setTimeout(() => { child.kill(); reject(new Error("lock process timed out")); }, 60_000);
    child.on("error", (error) => { clearTimeout(timer); reject(error); });
    child.on("close", (status, signal) => {
      clearTimeout(timer);
      if (signal) reject(new Error(`lock process terminated by ${signal}`));
      else resolve({ status, stdout, stderr });
    });
  });
}

async function replay(compiler, work, report) {
  const make = (name, options) => makeFixture(path.join(work, name), options);
  function cli(root, action, flags = []) {
    return invoke(compiler, ["package", action, root, ...flags], root);
  }
  const lockPath = (root, name = "Syle.lock") => path.join(root, name);
  function lock(fixture, name) {
    const actual = cli(fixture.root, "lock", name ? ["--lock", name] : []);
    assert.deepEqual(actual, success, `lock ${fixture.root}`);
    const bytes = fs.readFileSync(lockPath(fixture.root, name));
    assert.deepEqual(bytes, Buffer.from(fixture.lock), "lock differs from independent canonical oracle");
    return digest(bytes);
  }
  function validChecks(root, flags = []) {
    const checks = {};
    const before = fs.readdirSync(root).sort();
    for (const target of ["p32", "p64"]) {
      checks[target] = cli(root, "check", ["--target", target, ...flags]);
      assert.deepEqual(checks[target], success, `${root} ${target}`);
    }
    assert.deepEqual(fs.readdirSync(root).sort(), before, "package check produced project output");
    return checks;
  }
  function native(root, filename, expected = expectedNative, flags = []) {
    const output = path.join(root, filename);
    assert(!fs.existsSync(output));
    const build = cli(root, "build", ["--target", "p64", "-o", output, ...flags]);
    assert.deepEqual(build, success, filename);
    const run = invoke(output, [], root);
    assert.deepEqual(run, expected, filename);
    return { build, run, executableSha256: hashFile(output) };
  }
  function denied(root, code, flags = []) {
    const checks = {};
    for (const target of ["p32", "p64"]) {
      const args = ["--target", target, ...flags];
      const first = cli(root, "check", args);
      expectFailure(first, code, `${root} ${target}`);
      assert.deepEqual(cli(root, "check", args), first, "repeated diagnostic changed");
      checks[target] = first;
    }
    const output = path.join(root, "must-not-exist.exe");
    const build = cli(root, "build", ["--target", "p64", "-o", output, ...flags]);
    expectFailure(build, code, root);
    assert(!fs.existsSync(output), "denied build published an executable");
    return { checks, build, imageProduced: false };
  }
  async function test(name, action) {
    try {
      report.cases.push({ name, status: "PASS", observation: await action() });
    } catch (error) {
      report.cases.push({ name, status: "FAIL", error: error.stack });
      console.error(`${name}: ${error.message}`);
    }
  }
  const baseline = make("first");
  const relocated = make("independent-location");
  report.baselineInputSha256 = baseline.hashes;

  await test("diamond, local import, both profiles, relocation and native channels", () => {
    const firstLock = lock(baseline);
    assert.equal(lock(relocated), firstLock);
    const first = native(baseline.root, "first.exe");
    const second = native(relocated.root, "second.exe");
    assert.deepEqual(first.run, second.run);
    assert.equal(first.executableSha256, second.executableSha256, "relocated P64 executable bytes");
    return { lockSha256: firstLock, checks: [validChecks(baseline.root), validChecks(relocated.root)],
      native: [first, second], peBytesEqual: true };
  });

  await test("pure dependencies under default console denial", () => {
    const fixture = make("pure", {
      grants: [], aCeiling: "none", cCeiling: "none",
      aSource: aSource.replace("c::announce(c::total(values))", "c::total(values)"),
      cSources: { "helper.syl": helperSource.replace('    Display "c"\n', "") },
    });
    return { lockSha256: lock(fixture), checks: validChecks(fixture.root),
      native: native(fixture.root, "pure.exe", { ...expectedNative, stdout: "12\n20\n45\n" }) };
  });

  await test("explicit stdin authority and native input", () => {
    const fixture = make("receive", {
      grants: [["a", "stdin"], ["c", "stdin"]], aCeiling: "stdin", cCeiling: "stdin",
      cSources: { "helper.syl": helperSource.replace('    Display "c"\n    Return n + 1',
        "    entered = 0\n    Read entered\n    Return n + entered") },
    });
    const output = path.join(fixture.root, "input.exe");
    const lockSha256 = lock(fixture);
    const checks = validChecks(fixture.root);
    assert.deepEqual(cli(fixture.root, "build", ["--target", "p64", "-o", output]), success);
    const child = spawnSync(output, [], { cwd: fixture.root, input: "5\n", windowsHide: true, timeout: 60_000, encoding: "utf8" });
    assert.ifError(child.error);
    assert.equal(child.signal, null);
    const actual = { status: child.status, stdout: child.stdout, stderr: child.stderr };
    assert.deepEqual(actual, { status: 0, stdout: "17\n20\n45\n", stderr: "" });
    return { lockSha256, checks, input: "5\n", native: actual, executableSha256: hashFile(output) };
  });

  await test("fresh reviewed lock, existing lock preserved", () => {
    const fixture = make("alternate-lock");
    const first = lock(fixture);
    assert.equal(lock(fixture, "Review.lock"), first);
    const result = cli(fixture.root, "lock");
    expectFailure(result, "K005", "existing lock");
    assert.equal(hashFile(lockPath(fixture.root)), first);
    fs.unlinkSync(lockPath(fixture.root));
    return { lockSha256: first, refusal: result, checks: validChecks(fixture.root, ["--lock", "Review.lock"]),
      native: native(fixture.root, "review.exe", expectedNative, ["--lock", "Review.lock"]) };
  });

  await test("concurrent no-replace lock publication", async () => {
    const fixture = make("concurrent");
    const results = await Promise.all(Array.from({ length: 4 }, () =>
      concurrent(compiler, ["package", "lock", fixture.root], fixture.root)));
    assert.equal(results.filter((result) => result.status === 0).length, 1, JSON.stringify(results));
    for (const result of results) {
      if (result.status === 0) assert.deepEqual(result, success);
      else expectFailure(result, "K005", "concurrent refusal");
    }
    assert.deepEqual(fs.readFileSync(lockPath(fixture.root)), Buffer.from(fixture.lock));
    expectFailure(cli(fixture.root, "lock"), "K005", "retry existing");
    assert.deepEqual(fs.readFileSync(lockPath(fixture.root)), Buffer.from(fixture.lock));
    return { results, lockSha256: hashFile(lockPath(fixture.root)) };
  });

  const sourceCases = [
    ["direct pin required after diamond deduplication", "K006", { main: mainSource.replace('Import "local.syl" as local',
      'Import "local.syl" as local\nImport "packages/c/lib.syl" as c') }],
    ["unexported package member", "K006", { aSource: aSource.replace("packages/c/lib.syl", "packages/c/helper.syl") }],
    ["unlisted own source", "K006", { cSources: { "lib.syl": cSource.replace("helper.syl", "omitted.syl") } },
      (fixture) => write(fixture.root, sourceFile("c", "omitted.syl"), helperSource)],
    ["private symbol remains hidden", "G001", {
      main: mainSource.replace("Display b::score(values)", "Display b::score(values)\nDisplay a::hidden(1)"),
      aSource: aSource + "Function hidden(n: Int) returns Int Return n End function\n",
    }],
    ["ordinary type validation in dependency", "G005", {
      aSource: aSource.replace("Return c::announce(c::total(values)) + 2", 'Return "wrong type"'),
    }],
    ["transitive owner grant omitted", "K007", { grants: [["a", "stdout"]] }],
    ["caller grant omitted", "K007", { grants: [["c", "stdout"]] }],
    ["default console denial", "K007", { grants: [] }],
    ["dormant private declaration", "K007", { grants: [["a", "stdout"], ["c", "stdout"]],
      bSource: bSource + 'Function dormant() returns Int Display "dormant" Return 0 End function\n' }],
    ["dormant branch", "K007", { bSource: bSource + lines("Function dormant() returns Int",
      "    If false then", '        Display "dormant"', "    End if", "    Return 0", "End function") }],
    ["unused caller reaches disallowed effect", "K007", { bSource: bSource +
      "Function dormant(n: Int) returns Int Return shared::announce(n) End function\n" }],
    ["file capability denied in package project", "K007", { main: "Require input file source\nYield 0\n" }],
    ["foreign declaration denied in dependency", "K007", { aSource: lines(
      'Import "packages/c/lib.syl" as c',
      "Export External Function square(value: Int) returns Int",
      '    From "math" symbol "syle_ext_square" ABI "windows-x64-c-v1"', "End external",
      aSource.slice(aSource.indexOf("\n") + 1).trimEnd()) }],
  ];
  for (const [name, code, options, alter] of sourceCases) {
    await test(name, () => {
      const fixture = make(`source-${report.cases.length}`, options);
      if (alter) alter(fixture);
      const lockSha256 = lock(fixture);
      const observations = denied(fixture.root, code);
      for (const result of Object.values(observations.checks)) {
        assert.match(result.stderr, /\.syl:\d+:\d+-\d+:\d+ bytes \[\d+,\d+\): error /, "missing source span");
      }
      return { lockSha256, inputSha256: currentHashes(fixture), ...observations };
    });
  }

  await test("ordinary P32 width validation in package project", () => {
    const fixture = make("wide-int", { main: "Yield 2147483648\n" });
    const lockSha256 = lock(fixture);
    const p32 = cli(fixture.root, "check", ["--target", "p32"]);
    expectFailure(p32, "G008", "p32 literal width");
    const p64 = cli(fixture.root, "check", ["--target", "p64"]);
    assert.deepEqual(p64, success);
    return { lockSha256, p32, p64, native: native(fixture.root, "wide.exe", { status: 0, stdout: "2147483648\n", stderr: "" }) };
  });

  const graphCases = [
    ["conflicting digest pin", "K004", { bPin: `${version} ${"0".repeat(64)}` }],
    ["conflicting version pin", "K004", { bPin: `2.0.0 ${"0".repeat(64)}` }],
    ["declaration self cycle", "K004", { cRequires: [["c", `${version} ${"0".repeat(64)}`]] }],
    ["grant beyond ceiling", "K007", { grants: [["a", "stdout"], ["c", "stdin+stdout"]] }],
    ["grant names unknown package", "K007", { grants: [["a", "stdout"], ["d", "stdout"]] }],
    ["grant names wrong pin", "K007", { grants: [["a", "stdout"], ["c", "stdout", `${version} ${"0".repeat(64)}`]] }],
    ["altered unused inventory member", "K003", {}, (f) => write(f.root, sourceFile("c", "unused.syl"), unusedSource + "\n")],
    ["missing unused inventory member", "K002", {}, (f) => fs.unlinkSync(path.join(f.root, sourceFile("c", "unused.syl")))],
    ["missing declared dependency", "K002", { aSource: "Export Function score(values: borrow Array<Int>) returns Int Return 0 End function\n",
      bSource: "Export Function score(values: borrow Array<Int>) returns Int Return 0 End function\n" },
      (f) => fs.unlinkSync(path.join(f.root, pkgFile("c")))],
    ["altered selected manifest", "K003", {}, (f) => write(f.root, pkgFile("c"), f.files.get(pkgFile("c")).replace("authority stdout", "authority none"))],
    ["wrong root pin", "K003", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package").replace(/(requires a 1\.0\.0 )[a-f0-9]{64}/, (_, prefix) => prefix + "0".repeat(64)))],
    ["unknown manifest record", "K001", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package") + "unknown x\n")],
    ["duplicate manifest pin", "K001", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package").replace(/(requires a .*\n)/, "$1$1"))],
    ["unordered manifest pins", "K001", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package").replace(/(requires a .*\n)(requires b .*\n)/, "$2$1"))],
    ["CRLF manifest", "K001", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package").replace(/\n/g, "\r\n"))],
    ["unsupported manifest header", "K001", {}, (f) => write(f.root, "Syle.package", f.files.get("Syle.package").replace("syle-package 1", "syle-package 2"))],
    ["invalid member path", "K001", { cSources: { "unused.syl:payload": unusedSource } }],
  ];
  for (const [name, code, options, alter] of graphCases) {
    await test(name, () => {
      const fixture = make(`graph-${report.cases.length}`, options);
      if (alter) alter(fixture);
      const resolution = cli(fixture.root, "lock");
      expectFailure(resolution, code, name);
      assert(!fs.existsSync(lockPath(fixture.root)), "failed resolution produced a lock");
      // A lock exists to exercise check/build without masking resolution failure.
      write(fixture.root, "Syle.lock", fixture.lock);
      return { resolution, inputSha256: currentHashes(fixture), ...denied(fixture.root, code) };
    });
  }

  for (const [name, corrupt] of [
    ["noncanonical lock order", (bytes) => bytes.replace(/(package a .*\n)(package b .*\n)/, "$2$1")],
    ["incomplete lock", (bytes) => bytes.replace(/source c unused\.syl .*\n/, "")],
    ["additional lock record", (bytes) => bytes + "unknown x\n"],
    ["wrong lock digest", (bytes) => bytes.replace(/(root )[a-f0-9]{64}/, (_, prefix) => prefix + "0".repeat(64))],
    ["CRLF lock", (bytes) => bytes.replace(/\n/g, "\r\n")],
  ]) {
    await test(name, () => {
      const fixture = make(`lock-${report.cases.length}`);
      lock(fixture);
      const corrupted = corrupt(fixture.lock);
      assert.notEqual(corrupted, fixture.lock);
      write(fixture.root, "Syle.lock", corrupted);
      const result = denied(fixture.root, "K005");
      assert.equal(fs.readFileSync(lockPath(fixture.root), "utf8"), corrupted, "check/build changed lock");
      return { lockSha256: digest(corrupted), ...result };
    });
  }
  await test("missing selected lock", () => {
    const fixture = make("missing-lock");
    const result = denied(fixture.root, "K005");
    assert(!fs.existsSync(lockPath(fixture.root)), "check or build regenerated missing lock");
    return result;
  });

  await test("hard-linked package member", () => {
    const fixture = make("hard-link");
    lock(fixture);
    const member = path.join(fixture.root, sourceFile("c", "unused.syl"));
    const alias = path.join(fixture.root, "hard-link.syl");
    fs.linkSync(member, alias);
    return { links: fs.statSync(member).nlink, ...denied(fixture.root, "K002") };
  });
  await test("reparse package directory", () => {
    const fixture = make("reparse");
    lock(fixture);
    const original = path.join(fixture.root, "packages", "c");
    const moved = path.join(fixture.root, "relocated-c");
    fs.renameSync(original, moved);
    fs.symlinkSync(moved, original, "junction");
    return denied(fixture.root, "K002");
  });
  await test("incorrect physical member spelling", () => {
    const fixture = make("spelling");
    lock(fixture);
    const original = path.join(fixture.root, sourceFile("c", "unused.syl"));
    const temporary = path.join(fixture.root, sourceFile("c", "temp.syl"));
    fs.renameSync(original, temporary);
    fs.renameSync(temporary, path.join(fixture.root, sourceFile("c", "Unused.syl")));
    return denied(fixture.root, "K002");
  });
  await test("package member count limit", () => {
    const entries = Object.fromEntries(Array.from({ length: 129 }, (_, i) => [
      `extra-${String(i).padStart(3, "0")}.syl`, unusedSource,
    ]));
    const fixture = make("member-limit", { cSources: entries });
    const result = cli(fixture.root, "lock");
    expectFailure(result, "K008", "source inventory bound");
    assert(!fs.existsSync(lockPath(fixture.root)));
    return result;
  });
  await test("individual package member byte limit", () => {
    const fixture = make("source-limit", { cSources: { "unused.syl": " ".repeat(2 * 1024 * 1024 + 1) } });
    const result = cli(fixture.root, "lock");
    expectFailure(result, "K008", "individual package member bound");
    assert(!fs.existsSync(lockPath(fixture.root)));
    write(fixture.root, "Syle.lock", fixture.lock);
    return { resolution: result, inputSha256: currentHashes(fixture), ...denied(fixture.root, "K008") };
  });
  await test("package manifest byte limit", () => {
    const fixture = make("metadata-limit");
    write(fixture.root, "Syle.package", " ".repeat(1024 * 1024 + 1));
    const result = cli(fixture.root, "lock");
    expectFailure(result, "K008", "metadata bound");
    assert(!fs.existsSync(lockPath(fixture.root)));
    write(fixture.root, "Syle.lock", fixture.lock);
    return { resolution: result, inputSha256: currentHashes(fixture), ...denied(fixture.root, "K008") };
  });
  await test("package-free packages directory retains ordinary imports", () => {
    const root = path.join(work, "ordinary");
    write(root, "main.syl", 'Import "packages/local.syl" as local\nYield local::finish(3)\n');
    write(root, "packages/local.syl", localSource);
    const args = ["--edition", "evolution", path.join(root, "main.syl"), "--target"];
    assert.deepEqual(invoke(compiler, ["check", ...args, "p32"], root), success);
    const output = path.join(root, "ordinary.exe");
    const build = invoke(compiler, ["build", ...args, "p64", "-o", output], root);
    assert.deepEqual(build, success);
    const run = invoke(output, [], root);
    assert.deepEqual(run, { status: 0, stdout: "45\n", stderr: "" });
    return { build, run };
  });

  await test("adaptive revalidation and current root source graph", async () => {
    const fixture = make("adaptive");
    lock(fixture);
    const sessions = modes.map((mode) => new CompilationSession(compiler, mode, fixture.root));
    const observations = [];
    const step = async (name, { target = "p64", code, nativeExpected, buildDenied = false } = {}) => {
      const ordinary = cli(fixture.root, "check", ["--target", target]);
      if (code) expectFailure(ordinary, code, name);
      else assert.deepEqual(ordinary, success, name);
      const checked = {};
      for (const session of sessions) {
        const reply = await session.request("package-check", "evolution", target, fixture.root);
        checked[session.mode] = reply;
        assert.deepEqual({ status: reply.status, stdout: "", stderr: reply.diagnostic }, ordinary, `${name}: ${session.mode}`);
      }
      const observation = { name, inputSha256: currentHashes(fixture), checked };
      observations.push(observation);
      if (nativeExpected || buildDenied) {
        observation.builds = {};
        const referenceOutput = path.join(fixture.root, `${observations.length}-reference.exe`);
        const reference = cli(fixture.root, "build", ["--target", "p64", "-o", referenceOutput]);
        if (buildDenied) {
          expectFailure(reference, code, name);
          assert(!fs.existsSync(referenceOutput), name);
          observation.referenceBuild = { result: reference, imageProduced: false };
        } else {
          assert.deepEqual(reference, success, name);
          const run = invoke(referenceOutput, [], fixture.root);
          assert.deepEqual(run, nativeExpected, name);
          observation.referenceBuild = { result: reference, run, executableSha256: hashFile(referenceOutput) };
        }
        for (const session of sessions) {
          const output = path.join(fixture.root, `${observations.length}-${session.mode}.exe`);
          const reply = await session.request("package-build", "evolution", "p64", fixture.root, output);
          assert.deepEqual({ status: reply.status, stdout: "", stderr: reply.diagnostic }, reference,
            `${name}: ${session.mode} build`);
          if (buildDenied) {
            assert.equal(reply.status, 1, name);
            assert.match(reply.diagnostic, new RegExp(`\\b(?:${code})\\b`));
            assert(!fs.existsSync(output), name);
            observation.builds[session.mode] = { reply, imageProduced: false };
          } else {
            assert.equal(reply.status, 0, `${name}: ${reply.diagnostic}`);
            assert.equal(reply.diagnostic, "", name);
            const run = invoke(output, [], fixture.root);
            assert.deepEqual(run, nativeExpected, name);
            observation.builds[session.mode] = { reply, run, executableSha256: hashFile(output) };
          }
        }
      }
      return checked;
    };
    try {
      const initial = await step("initial", { nativeExpected: expectedNative });
      for (const mode of modes) assert.equal(initial[mode].parsed + initial[mode].reused, 6, `${mode} diamond deduplication`);
      const warm = await step("unchanged");
      for (const mode of ["incremental", "cached"]) assert.deepEqual([warm[mode].parsed, warm[mode].reused], [0, 6], `${mode} warm cache`);
      await step("p32 profile", { target: "p32" });
      write(fixture.root, "main.syl", mainSource.replace("length(values)", "length(values) + 2"));
      await step("root source edited", { nativeExpected: { ...expectedNative, stdout: "c\n13\n20\n47\n" } });
      write(fixture.root, "main.syl", mainSource.replace('Import "local.syl" as local\n', "").replace("local::finish(length(values))", "length(values)"));
      await step("local dependency removed from graph", { nativeExpected: { ...expectedNative, stdout: "c\n13\n20\n3\n" } });
      fs.unlinkSync(path.join(fixture.root, "local.syl"));
      write(fixture.root, "main.syl", mainSource);
      await step("missing reintroduced local import", { code: "M002", buildDenied: true });
      write(fixture.root, "local.syl", localSource);
      await step("local dependency restored");
      write(fixture.root, sourceFile("c", "lib.syl"), cSource.replace("Return helper::announce(n)", "Return helper::announce(n) + 7"));
      await step("changed reachable member after cache", { code: "K003", buildDenied: true });
      write(fixture.root, sourceFile("c", "lib.syl"), cSource);
      await step("reachable member restored");
      write(fixture.root, sourceFile("c", "unused.syl"), unusedSource + "\n");
      await step("changed unused member after cache", { code: "K003", buildDenied: true });
      write(fixture.root, sourceFile("c", "unused.syl"), unusedSource);
      write(fixture.root, pkgFile("c"), fixture.files.get(pkgFile("c")).replace("authority stdout", "authority none"));
      await step("changed manifest after cache", { code: "K003", buildDenied: true });
      write(fixture.root, pkgFile("c"), fixture.files.get(pkgFile("c")));
      write(fixture.root, "Syle.lock", fixture.lock + "unknown x\n");
      await step("changed lock after cache", { code: "K005", buildDenied: true });
      write(fixture.root, "Syle.lock", fixture.lock);
      await step("all pinned inputs restored", { nativeExpected: expectedNative });
      const fewerGrants = makeFixture(fixture.root, { grants: [["a", "stdout"]] });
      lock(fewerGrants, "Review.lock");
      write(fixture.root, "Syle.lock", fewerGrants.lock);
      await step("fresh valid lock revokes transitive grant", { code: "K007", buildDenied: true });
      write(fixture.root, "Syle.package", fixture.files.get("Syle.package"));
      write(fixture.root, "Syle.lock", fixture.lock);
      write(fixture.root, "main.syl", mainSource.replace('Import "local.syl" as local',
        'Import "local.syl" as local\nImport "packages/c/lib.syl" as c'));
      await step("warm cache does not authorize direct transitive import", { code: "K006", buildDenied: true });
      write(fixture.root, "main.syl", mainSource);
      await step("source and grant restored", { nativeExpected: expectedNative });
      await Promise.all(sessions.map((session) => session.finish()));
      return observations;
    } finally {
      await Promise.all(sessions.map((session) => session.abort()));
    }
  });
}

async function main() {
  const [binary, linker, kernel32, ...extra] = process.argv.slice(2);
  assert(binary && process.platform === "win32" && process.arch === "x64" && extra.length === 0 &&
    Boolean(linker) === Boolean(kernel32), "usage: node tests/audit/package-qualification.cjs <syle.exe> [<link.exe> <kernel32.lib>]");
  const compiler = fs.realpathSync(binary);
  if (linker) {
    process.env.SYLE_LINK_EXE = fs.realpathSync(linker);
    process.env.SYLE_KERNEL32_LIB = fs.realpathSync(kernel32);
  }
  const tools = Object.fromEntries(["SYLE_LINK_EXE", "SYLE_KERNEL32_LIB"].map((key) => {
    const file = process.env[key];
    return [key, file ? { file, sha256: hashFile(file) } : null];
  }));
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "syle-package-audit-"));
  const report = { status: "RUNNING", compilerSha256: hashFile(compiler), tools,
    host: { platform: process.platform, arch: process.arch, release: os.release(), node: process.version }, cases: [] };
  try {
    await replay(compiler, work, report);
    assert.equal(hashFile(compiler), report.compilerSha256, "compiler changed during audit");
    for (const tool of Object.values(tools)) if (tool) assert.equal(hashFile(tool.file), tool.sha256, "tool changed during audit");
    report.status = report.cases.every((item) => item.status === "PASS") ? "PASS" : "FAIL";
  } catch (error) {
    report.status = "FAIL";
    report.error = error.stack;
  } finally {
    fs.rmSync(work, { recursive: true });
    console.log(JSON.stringify(report, null, 2));
    if (report.status !== "PASS") process.exitCode = 1;
  }
}

if (require.main === module) main().catch((error) => { console.error(error); process.exitCode = 1; });
