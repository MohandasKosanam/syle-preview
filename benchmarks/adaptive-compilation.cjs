"use strict";

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { performance } = require("node:perf_hooks");
const readline = require("node:readline");
const { CompilationSession, compilerEnvironment, invoke, modes, writeUpdates } =
  require("../tests/audit/adaptive-compilation.cjs");

const timeout = 60_000;
const modules = 8;
const functionsPerModule = 48;

// A retained handle lets GetProcessMemoryInfo return the OS-recorded peak
// after exit, even for children too short-lived for interval sampling.
const probeSource = String.raw`
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

public static class SyleMeasurements {
  [StructLayout(LayoutKind.Sequential)]
  private struct MemoryCounters {
    public uint size, pageFaults;
    public UIntPtr peakWorkingSet, workingSet, peakPaged, paged, peakNonPaged, nonPaged, pagefile, peakPagefile;
  }

  [DllImport("psapi.dll", SetLastError = true)]
  private static extern bool GetProcessMemoryInfo(IntPtr handle, out MemoryCounters counters, uint size);

  public static ulong PeakWorkingSet(IntPtr handle) {
    MemoryCounters counters;
    if (!GetProcessMemoryInfo(handle, out counters, (uint)Marshal.SizeOf(typeof(MemoryCounters))))
      throw new Win32Exception(Marshal.GetLastWin32Error());
    return counters.peakWorkingSet.ToUInt64();
  }

  private static string QuoteArgument(string argument) {
    string escaped = Regex.Replace(argument, @"(\\*)""", match => match.Groups[1].Value + "\\" + match.Value);
    escaped = Regex.Replace(escaped, @"\\+$", match => match.Value + match.Value);
    return "\"" + escaped + "\"";
  }

  public static object Run(string file, string[] arguments, string directory, bool timings, int timeout) {
    using (var child = new Process()) {
      child.StartInfo = new ProcessStartInfo {
        FileName = file,
        Arguments = string.Join(" ", arguments.Select(QuoteArgument)),
        WorkingDirectory = directory,
        UseShellExecute = false,
        CreateNoWindow = true,
        RedirectStandardOutput = true,
        RedirectStandardError = true
      };
      if (timings) child.StartInfo.EnvironmentVariables["SYLE_TIMINGS"] = "1";
      Stopwatch watch = Stopwatch.StartNew();
      child.Start();
      IntPtr handle = child.Handle;
      var stdout = child.StandardOutput.ReadToEndAsync();
      var stderr = child.StandardError.ReadToEndAsync();
      if (!child.WaitForExit(timeout)) {
        child.Kill();
        throw new TimeoutException(file);
      }
      watch.Stop();
      return new {
        status = child.ExitCode, wallMs = watch.Elapsed.TotalMilliseconds,
        peakWorkingSetBytes = PeakWorkingSet(handle), stdout = stdout.Result, stderr = stderr.Result
      };
    }
  }
}
'@
while ($line = [Console]::ReadLine()) {
  $request = ConvertFrom-Json $line
  try {
    if ($request.operation -eq 'watch') {
      $child = [Diagnostics.Process]::GetProcessById($request.pid)
      try {
        $handle = $child.Handle
        [Console]::WriteLine('{"ready":true}')
        if (-not $child.WaitForExit($request.timeout)) { throw 'session exit timed out' }
        $response = @{peakWorkingSetBytes = [SyleMeasurements]::PeakWorkingSet($handle)}
      } finally {
        $child.Dispose()
      }
    } elseif ($request.operation -eq 'run') {
      $response = [SyleMeasurements]::Run($request.file, [string[]]$request.arguments,
        $request.directory, $request.timings, $request.timeout)
    } else {
      throw 'unknown measurement operation'
    }
  } catch {
    $response = @{error = $_.Exception.Message}
  }
  [Console]::WriteLine((ConvertTo-Json -InputObject $response -Compress))
}
`;

class WindowsProcessProbe {
  constructor(root) {
    const script = path.join(root, "process-probe.ps1");
    fs.writeFileSync(script, probeSource);
    this.child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script], {
      cwd: root, env: compilerEnvironment(), windowsHide: true,
    });
    this.stderr = "";
    this.child.stderr.setEncoding("utf8");
    this.child.stderr.on("data", (data) => { this.stderr += data; });
    this.child.on("error", (error) => { this.error = error; });
    this.child.stdin.on("error", (error) => { this.error = error; });
    this.exit = new Promise((resolve) => this.child.once("close", resolve));
    this.lines = readline.createInterface({ input: this.child.stdout, crlfDelay: Infinity })[Symbol.asyncIterator]();
  }

  async read() {
    let timer;
    try {
      const { value, done } = await Promise.race([this.lines.next(), new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error("Windows process probe timed out")), timeout + 1000);
      })]);
      assert.ifError(this.error);
      assert(!done, this.stderr || "Windows process probe closed");
      const result = JSON.parse(value);
      assert(!result.error, result.error);
      return result;
    } finally {
      clearTimeout(timer);
    }
  }

  send(request) {
    this.child.stdin.write(`${JSON.stringify({ ...request, timeout })}\n`);
  }

  async run(file, args, directory, timings = false) {
    this.send({ operation: "run", file, arguments: args, directory, timings });
    const result = await this.read();
    assert(result.peakWorkingSetBytes > 0);
    return result;
  }

  async watch(pid) {
    this.send({ operation: "watch", pid });
    assert.deepEqual(await this.read(), { ready: true });
  }

  async close() {
    this.child.stdin.end();
    assert.equal(await this.exit, 0, this.stderr);
    assert.ifError(this.error);
  }
}

function moduleSource(index, version, phrase, offset) {
  const functions = Array.from({ length: functionsPerModule }, (_, number) =>
    `Function part${number}(n: Int) returns Int Return n + ${index + number + offset} End function`);
  return [
    `Define expression shifted version ${version} "${phrase} {n}" using part0(n) End expression`,
    `Use expression shifted version ${version}`,
    `Export Function value(n: Int) returns Int Return (${phrase} n) + part1(n) End function`,
    ...functions, "",
  ].join("\n");
}

function entrySource(count, local, invalid = false) {
  const indices = Array.from({ length: count }, (_, index) => index);
  return [
    ...indices.map((index) => `Import "unit${index}.syl" as unit${index}`),
    'Display "adaptive benchmark"',
    `Yield ${invalid ? "missing" : indices.map((index) => `unit${index}::value(4)`).join(" + ")} + ${local}`,
    "",
  ].join("\n");
}

const originalVocabulary = moduleSource(3, 1, "the raised value of", 0);
const editedVocabulary = moduleSource(3, 2, "the lifted value of", 10);
const project = Object.fromEntries([
  ["main.syl", entrySource(modules, 1)],
  ["small.syl", "Yield 1\n"],
  ...Array.from({ length: modules }, (_, index) => [`unit${index}.syl`, moduleSource(index, 1, "the raised value of", 0)]),
]);
const edits = [
  { name: "cold", count: modules + 1 },
  { name: "unchanged", count: modules + 1 },
  { name: "entryEdit", updates: { "main.syl": entrySource(modules, 3) }, count: modules + 1 },
  { name: "importedVocabularyEdit", updates: { "unit3.syl": editedVocabulary }, count: modules + 1 },
  { name: "dependencyRemoved", updates: { "main.syl": entrySource(modules - 1, 3) }, count: modules },
  { name: "dependencyReadded", updates: { "main.syl": entrySource(modules, 3) }, count: modules + 1 },
  { name: "vocabularyRestored", updates: { "unit3.syl": originalVocabulary }, count: modules + 1 },
  { name: "invalid", updates: { "main.syl": entrySource(modules, 3, true) }, count: modules + 1 },
  { name: "repair", updates: { "main.syl": entrySource(modules, 3) }, count: modules + 1 },
];
const initialOutput = "adaptive benchmark\n129\n";
const editedOutput = "adaptive benchmark\n131\n";

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

function metadata(files = {}) {
  return Object.fromEntries(Object.entries(files).map(([name, source]) =>
    [name, { bytes: Buffer.byteLength(source), sha256: digest(source) }]));
}

function stages(stderr) {
  const values = {};
  for (const line of stderr.trim().split(/\r?\n/)) {
    const match = /^(\w+)_ns=(\d+)$/.exec(line);
    assert(match, `unexpected timing or diagnostic: ${line}`);
    values[match[1]] = (values[match[1]] ?? 0) + Number(match[2]);
  }
  return values;
}

function nativeRun(result, stdout) {
  assert.deepEqual({ status: result.status, stdout: result.stdout, stderr: result.stderr }, { status: 0, stdout, stderr: "" });
  return { wallMs: result.wallMs, peakWorkingSetBytes: result.peakWorkingSetBytes };
}

async function baseline(probe, compiler, root) {
  writeUpdates(root, project);
  const small = path.join(root, "small.syl");
  const input = path.join(root, "main.syl");
  const output = path.join(root, "reference.exe");
  const startup = await probe.run(compiler, ["--version"], root);
  assert.equal(startup.status, 0, startup.stderr);
  const smallCheck = await probe.run(compiler, ["check", "--edition", "genesis", small, "--target", "p64"], root, true);
  const check = await probe.run(compiler, ["check", "--edition", "evolution", input, "--target", "p64"], root, true);
  const build = await probe.run(compiler, ["build", "--edition", "evolution", input, "--target", "p64", "-o", output], root, true);
  const program = nativeRun(await probe.run(output, [], root), initialOutput);
  function compilerStages(result) {
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, "");
    return { wallMs: result.wallMs, peakWorkingSetBytes: result.peakWorkingSetBytes, stagesNs: stages(result.stderr) };
  }
  return {
    startup: { wallMs: startup.wallMs, peakWorkingSetBytes: startup.peakWorkingSetBytes },
    smallCheck: compilerStages(smallCheck), check: compilerStages(check), build: compilerStages(build), program,
  };
}

async function sessionSample(probe, compiler, mode, root) {
  writeUpdates(root, project);
  const input = path.join(root, "main.syl");
  const output = path.join(root, "session.exe");
  const checks = {};
  const session = new CompilationSession(compiler, mode, root);
  try {
    await probe.watch(session.child.pid);
    for (const { name, updates, count } of edits) {
      writeUpdates(root, updates);
      const start = performance.now();
      const result = await session.request("check", "evolution", "p64", input);
      checks[name] = { ...result, wallMs: performance.now() - start };
      assert.equal(result.parsed + result.reused, count, `${mode}: ${name}`);
      if (name === "invalid") {
        assert.equal(result.status, 1, mode);
        assert.match(result.diagnostic, /error G001\b/, mode);
        delete checks[name].diagnostic;
      } else {
        assert.equal(result.status, 0, result.diagnostic);
        assert.equal(result.diagnostic, "");
      }
    }
    const start = performance.now();
    const build = await session.request("build", "evolution", "p64", input, output);
    build.wallMs = performance.now() - start;
    assert.equal(build.status, 0, build.diagnostic);
    assert.equal(build.diagnostic, "");
    await session.finish();
    const { peakWorkingSetBytes } = await probe.read();
    assert(peakWorkingSetBytes > 0);
    const program = nativeRun(await probe.run(output, [], root), editedOutput);
    return { checks, build, program, peakWorkingSetBytes };
  } finally {
    await session.abort();
  }
}

function summary(samples) {
  const values = [...samples].sort((left, right) => left - right);
  const last = values.length - 1;
  return {
    min: values[0], median: (values[Math.floor(last / 2)] + values[Math.ceil(last / 2)]) / 2, max: values[last],
  };
}

function summarize(sessions, reference) {
  const modeSummaries = {};
  for (const mode of modes) {
    const samples = sessions[mode];
    modeSummaries[mode] = {
      checks: Object.fromEntries(edits.map(({ name }) => [name, {
        compilerMs: summary(samples.map((sample) => sample.checks[name].elapsedNs / 1e6)),
        requestMs: summary(samples.map((sample) => sample.checks[name].wallMs)),
      }])),
      buildCompilerMs: summary(samples.map((sample) => sample.build.elapsedNs / 1e6)),
      buildRequestMs: summary(samples.map((sample) => sample.build.wallMs)),
      peakWorkingSetBytes: summary(samples.map((sample) => sample.peakWorkingSetBytes)),
      programMs: summary(samples.map((sample) => sample.program.wallMs)),
      programPeakWorkingSetBytes: summary(samples.map((sample) => sample.program.peakWorkingSetBytes)),
    };
  }
  return {
    sessions: modeSummaries,
    oneShot: Object.fromEntries(Object.keys(reference[0]).map((name) => [name, {
      wallMs: summary(reference.map((sample) => sample[name].wallMs)),
      peakWorkingSetBytes: summary(reference.map((sample) => sample[name].peakWorkingSetBytes)),
      ...(reference[0][name].stagesNs ? { stagesMs: Object.fromEntries(Object.keys(reference[0][name].stagesNs)
        .map((stage) => [stage, summary(reference.map((sample) => sample[name].stagesNs[stage] / 1e6))])) } : {}),
    }])),
  };
}

async function main() {
  const [binary, repeat = "7", buildLabel = "unspecified"] = process.argv.slice(2);
  assert(binary && process.platform === "win32",
    "usage: node benchmarks/adaptive-compilation.cjs <syle.exe> [repetitions] [compiler-build-label]");
  const repetitions = Number(repeat);
  assert(Number.isSafeInteger(repetitions) && repetitions >= 1 && repetitions <= 100, "repetitions must be 1 through 100");
  const compiler = fs.realpathSync(binary);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "syle-adaptive-bench-"));
  const probe = new WindowsProcessProbe(root);
  const reference = [];
  const sessions = Object.fromEntries(modes.map((mode) => [mode, []]));
  try {
    const version = invoke(compiler, ["--version"], root);
    assert.equal(version.status, 0, version.stderr);
    for (let trial = 0; trial < repetitions; trial += 1) {
      reference.push(await baseline(probe, compiler, fs.mkdtempSync(path.join(root, "reference-"))));
      for (let index = 0; index < modes.length; index += 1) {
        const mode = modes[(trial + index) % modes.length];
        sessions[mode].push(await sessionSample(probe, compiler, mode, fs.mkdtempSync(path.join(root, `${mode}-`))));
      }
    }
    console.log(JSON.stringify({
      requirements: ["SYL-COMP-006", "SYL-PERF-001", "SYL-PERF-002"], repetitions,
      compiler: { version: version.stdout.trim(), sha256: digest(fs.readFileSync(compiler)), buildLabel },
      host: {
        platform: process.platform, arch: process.arch, version: os.version(), node: process.version,
        processor: os.cpus()[0].model, availableParallelism: os.availableParallelism(), memoryBytes: os.totalmem(),
      },
      fixture: {
        edition: "evolution", target: "p64", modules, functionsPerModule: functionsPerModule + 1,
        sources: metadata(project), edits: edits.map(({ name, updates, count }) => ({ name, count, updates: metadata(updates) })),
        initialOutput, editedOutput,
      },
      method: {
        cold: "Empty compiler session state. The OS file cache is unmanaged. A retained memory handle is registered before the first request.",
        request: "Before sending a request line to receipt validation. Source edits, process startup and shutdown are excluded.",
        compiler: "Compiler elapsedNs from each receipt. In one-shot stage timings, repeated stages are summed within each invocation.",
        startup: "Process creation through exit of syle --version. Native program timing covers process creation, execution and exit together.",
        memory: "Windows kernel peak working set for the measured process, read after exit; sessions cover every request and child linker processes are excluded.",
        order: "One-shot reference first in each trial; session mode order rotates by trial. Each mode starts a fresh process and fixture copy.",
        unavailable: "Session stages are only available as a total. Native startup and computation are not isolated from each other.",
        linker: process.env.SYLE_LINK_EXE ?? "default discovery",
      },
      summary: summarize(sessions, reference), samples: { sessions, oneShot: reference },
    }, null, 2));
  } finally {
    await probe.close();
    fs.rmSync(root, { recursive: true });
  }
}

if (require.main === module) main().catch((error) => { console.error(error); process.exitCode = 1; });
