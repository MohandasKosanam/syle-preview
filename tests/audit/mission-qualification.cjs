"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { performance } = require("node:perf_hooks");

const repo = path.resolve(__dirname, "../..");
const manifestFile = path.join(repo, "tests", "data", "mission-qualification.json");
const sourceDirectory = path.join(repo, "examples", "evolution", "declarative", "mission");
const lockFile = path.join(repo, "Cargo.lock");
const manifestSha256 = "1d2ec2eacdad3900d52dd98c92c909d895c06f6a2628ab3b43f374beee0346b7";
const digestPattern = /^[a-f0-9]{64}$/;
const hexPattern = /^(?:[a-f0-9]{2})*$/;
const quiet = { status: 0, stdoutHex: "", stderrHex: "" };

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function readPinned(file, digest) {
  const bytes = fs.readFileSync(file);
  assert.equal(sha256(bytes), digest, `SHA-256 mismatch for ${file}`);
  return bytes;
}

function readInputs() {
  const manifest = JSON.parse(readPinned(manifestFile, manifestSha256));
  readPinned(lockFile, manifest.lockSha256);
  assert.match(manifest.productionCompilerSha256, digestPattern);
  assert.match(manifest.adapterSha256, digestPattern);
  assert.match(manifest.policyHex, hexPattern);
  const policy = Buffer.from(manifest.policyHex, "hex");
  assert.equal(sha256(policy), manifest.transcriptSha256);
  const sources = new Map();
  for (const [name, digest] of Object.entries(manifest.sources)) {
    assert.match(name, /^[a-z-]+\.syl$/);
    sources.set(name, readPinned(path.join(sourceDirectory, name), digest));
  }
  assert.equal(sources.size, 14);
  const entries = new Set();
  for (const fixture of manifest.fixtures) {
    assert(sources.has(fixture.entry), fixture.entry);
    assert(!entries.has(fixture.entry), `duplicate fixture ${fixture.entry}`);
    entries.add(fixture.entry);
    assert.equal(fixture.status, 0);
    for (const channel of ["stdinHex", "stdoutHex", "stderrHex"]) {
      assert.match(fixture[channel], hexPattern);
    }
  }
  assert.equal(entries.size, 10);
  return { manifest, sources, policy };
}

function requirePath(file, basename, directory = false) {
  assert(path.isAbsolute(file), `use an absolute path for ${file}`);
  assert.equal(path.resolve(file).toLowerCase(), fs.realpathSync.native(file).toLowerCase(), file);
  const stat = fs.statSync(file);
  if (directory) {
    assert(stat.isDirectory(), file);
  } else {
    assert(stat.isFile(), file);
    assert.match(path.basename(file), basename);
  }
}

function replay([compiler, compilerDigest, scratch, adapter, linker, kernel32]) {
  assert.equal(process.platform, "win32");
  assert.equal(process.arch, "x64");
  assert.match(compilerDigest, digestPattern);
  requirePath(compiler, /\.exe$/i);
  requirePath(adapter, /\.obj$/i);
  requirePath(linker, /^link\.exe$/i);
  requirePath(kernel32, /^kernel32\.lib$/i);
  requirePath(scratch, null, true);
  const relativeScratch = path.relative(repo, scratch);
  assert(relativeScratch === ".." || relativeScratch.startsWith(`..${path.sep}`)
    || path.isAbsolute(relativeScratch), "use scratch outside the source checkout");

  const { manifest, sources, policy } = readInputs();
  readPinned(compiler, compilerDigest);
  const adapterBytes = readPinned(adapter, manifest.adapterSha256);
  const linkerDigest = sha256(fs.readFileSync(linker));
  const kernel32Digest = sha256(fs.readFileSync(kernel32));
  const work = fs.mkdtempSync(path.join(scratch, "mission-qualification-"));
  const write = (name, bytes) => fs.writeFileSync(path.join(work, name), bytes, { flag: "wx" });
  const env = { ...process.env };
  for (const key of Object.keys(env)) {
    if (/^(?:PATH|LINK|_LINK_|LIB|LIBPATH|SYLE_.*)$/i.test(key)) delete env[key];
  }
  env.PATH = "";
  env.SYLE_LINK_EXE = linker;
  env.SYLE_KERNEL32_LIB = kernel32;

  const cases = [];
  const invocations = [];
  const started = performance.now();
  const receipt = {
    scope: "Mission development fixture replay",
    candidateQualification: "UNASSESSED",
    manifestSha256,
    lockSha256: manifest.lockSha256,
    sourceSha256: manifest.sources,
    compilerSha256: compilerDigest,
    matchesHistoricalCompiler: compilerDigest === manifest.productionCompilerSha256,
    adapterSha256: manifest.adapterSha256,
    linkerSha256: linkerDigest,
    kernel32Sha256: kernel32Digest,
    host: { platform: process.platform, arch: process.arch, release: os.release(), node: process.version },
    cases,
    invocations,
  };

  function invoke(file, args, input = Buffer.alloc(0)) {
    const start = performance.now();
    const child = spawnSync(file, args, {
      cwd: work, env, input, timeout: 70_000, maxBuffer: 2 * 1024 * 1024, windowsHide: true,
    });
    const observation = {
      status: child.status,
      stdoutHex: child.stdout?.toString("hex"),
      stderrHex: child.stderr?.toString("hex"),
    };
    invocations.push({
      file, args, stdinHex: input.toString("hex"), ...observation,
      signal: child.signal, error: child.error?.message, elapsedMs: performance.now() - start,
    });
    if (child.error) throw child.error;
    assert.equal(child.signal, null, file);
    return observation;
  }

  try {
    for (const [name, bytes] of sources) write(name, bytes);
    write("math.obj", adapterBytes);
    write("policy.bin", policy);
    for (const fixture of manifest.fixtures) {
      const { entry, stdinHex, ...expected } = fixture;
      const foreign = entry === "native-interop.syl";
      const directional = entry === "byte-io.syl";
      const exe = entry.replace(/\.syl$/, ".exe");
      const check = invoke(compiler, ["check", "--edition", "evolution", entry, "--target", "p32"]);
      const buildArgs = ["build", "--edition", "evolution", entry, "--target", "p64", "-o", exe];
      if (foreign) {
        assert.equal(check.status, 1);
        assert.equal(check.stdoutHex, "");
        assert.match(Buffer.from(check.stderrHex, "hex").toString("utf8"),
          /: error F003 \(interop\) external functions require P64\r?\n/);
        const missingGrant = invoke(compiler, buildArgs);
        assert.deepEqual(missingGrant, {
          status: 1, stdoutHex: "",
          stderrHex: Buffer.from("F005: missing explicit adapter grant for math\n").toString("hex"),
        });
        assert(!fs.existsSync(path.join(work, exe)), "denied build created an output image");
        buildArgs.push("--adapter", "math=math.obj");
      } else {
        assert.deepEqual(check, quiet, entry);
      }
      const build = invoke(compiler, buildArgs);
      const buildStderr = foreign
        ? `adapter math path=math.obj staged=adapter-00.obj sha256=${manifest.adapterSha256}\n`
        : "";
      assert.deepEqual(build, { ...quiet, stderrHex: Buffer.from(buildStderr).toString("hex") }, entry);

      const image = path.join(work, exe);
      const runArgs = directional
        ? ["run", exe, "--input", "entry::reference=policy.bin", "--output", "entry::transcript=transcript.bin"]
        : [];
      const actual = invoke(directional ? compiler : image, runArgs, Buffer.from(stdinHex, "hex"));
      assert.deepEqual(actual, expected, entry);
      const result = { entry, executableSha256: sha256(fs.readFileSync(image)), observation: actual };
      if (directional) {
        readPinned(path.join(work, "policy.bin"), manifest.transcriptSha256);
        result.transcriptSha256 = sha256(readPinned(path.join(work, "transcript.bin"), manifest.transcriptSha256));
      }
      cases.push(result);
    }
    readInputs();
    readPinned(compiler, compilerDigest);
    readPinned(adapter, manifest.adapterSha256);
    readPinned(linker, linkerDigest);
    readPinned(kernel32, kernel32Digest);
    receipt.status = "PASS";
  } catch (error) {
    receipt.status = "FAIL";
    receipt.error = error.message;
    throw error;
  } finally {
    receipt.elapsedMs = performance.now() - started;
    const receiptFile = "observations.json";
    write(receiptFile, JSON.stringify(receipt, null, 2) + "\n");
    console.log(path.join(work, receiptFile));
  }
}

const [command, ...args] = process.argv.slice(2);
if (command === "verify-inputs" && args.length === 0) {
  const { manifest, sources } = readInputs();
  console.log(`Verified ${manifest.fixtures.length} fixtures, ${sources.size} sources and Cargo.lock (${manifestSha256})`);
} else if (command === "replay" && args.length === 6) {
  replay(args);
} else {
  console.error("Usage: node mission-qualification.cjs verify-inputs");
  console.error("       node mission-qualification.cjs replay <compiler.exe> <compiler-sha256> <scratch> <adapter.obj> <link.exe> <kernel32.lib>");
  process.exitCode = 2;
}
