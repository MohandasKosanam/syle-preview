'use strict';

const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { parseArgs } = require('node:util');

// SYL-035 protects the staged byte lineage under the trusted scratch and
// directional grant assumptions of SYL-SEC-001. The build command only
// receives the trusted stage sources.
const HEADER = 12;
const FOOTER = Buffer.from('DONE');
const MAX_SOURCE = 2048;
const MAX_TOOL = 2 * 1024 * 1024;
const SUCCESS = Buffer.from('0\n');
const NO_RELATED = 65535;
const LINKER_OVERRIDES = new Set(['SYLE_LINK_EXE', 'SYLE_KERNEL32_LIB']);
const IR_FILE = 'program.syei';
const APPLICATION = 'program.exe';
const FILES = {
    source: 'captured-source.syl',
    target: 'target.bin',
    tokens: 'tokens.syet',
    parsed: 'parsed.syep',
    resolved: 'resolved.syer',
    ir: IR_FILE,
};
const STAGES = [
    { name: 'scan', build: 'buildScan', inputs: ['source'], output: 'tokens', magic: 'SYET', size: 5, max: 512, width: 0 },
    { name: 'parse', build: 'buildParse', inputs: ['tokens'], output: 'parsed', magic: 'SYEP', size: 18, max: 224, width: 0 },
    { name: 'analyze', build: 'buildAnalyze', inputs: ['source', 'parsed', 'target'], output: 'resolved', magic: 'SYER', size: 18, max: 224 },
    { name: 'lower', build: 'buildLower', inputs: ['resolved'], output: 'ir', magic: 'SYEI', size: 18, max: 224 },
];
const DIAGNOSTICS = {
    scan: new Set(['G006', 'G007', 'G008', 'G011', 'B108']),
    parse: new Set(['G006', 'G011', 'B108', 'B109']),
    analyze: new Set(['G001', 'G005', 'G008', 'G009', 'B108', 'B109']),
    lower: new Set(['B108', 'B109']),
};

function requireCondition(condition, message) {
    if (!condition) throw new Error(message);
}

function diskPath(supplied) {
    const filename = path.resolve(supplied);
    requireCondition(/^[A-Za-z]:\\[^:]*$/.test(filename), `Expected a local disk path: ${filename}`);
    return filename;
}

function createScratch(supplied, prefix) {
    const root = diskPath(supplied);
    for (let directory = root; ; directory = path.dirname(directory)) {
        requireCondition(fs.lstatSync(directory).isDirectory() &&
            fs.realpathSync.native(directory).toLowerCase() === directory.toLowerCase(),
        `Trusted scratch ancestry must be physical: ${directory}`);
        if (directory === path.dirname(directory)) break;
    }
    return fs.mkdtempSync(path.join(root, prefix));
}

function sameIdentity(first, second) {
    return first.dev === second.dev && first.ino === second.ino;
}

function capture(filename, read) {
    const selected = fs.lstatSync(filename, { bigint: true });
    requireCondition(selected.isFile(), `Expected a regular file: ${filename}`);
    const fd = fs.openSync(filename, 'r');
    try {
        const before = fs.fstatSync(fd, { bigint: true });
        requireCondition(before.isFile() && sameIdentity(selected, before),
            `File identity changed before capture: ${filename}`);
        const observation = read(fd, before.size);
        const after = fs.fstatSync(fd, { bigint: true });
        requireCondition(sameIdentity(before, after) && before.size === after.size &&
            before.mtimeNs === after.mtimeNs && before.ctimeNs === after.ctimeNs,
        `File changed during capture: ${filename}`);
        return { ...observation, identity: before };
    } finally {
        fs.closeSync(fd);
    }
}

function readBounded(filename, limit, { prefix = false } = {}) {
    return capture(filename, (fd, size) => {
        requireCondition(prefix || size <= BigInt(limit), `File exceeds the ${limit}-byte limit: ${filename}`);
        const planned = size > BigInt(limit) ? limit : Number(size);
        const bytes = Buffer.alloc(planned);
        let length = 0;
        while (length < bytes.length) {
            const count = fs.readSync(fd, bytes, length, bytes.length - length, length);
            if (count === 0) break;
            length += count;
        }
        requireCondition(length === planned, `File changed during capture: ${filename}`);
        return { length, bytes };
    });
}

function fingerprint(filename) {
    return capture(filename, (fd, size) => {
        requireCondition(size > 0n && size <= BigInt(Number.MAX_SAFE_INTEGER),
            `Executable size is outside bounds: ${filename}`);
        const hash = createHash('sha256');
        const chunk = Buffer.alloc(64 * 1024);
        const total = Number(size);
        let length = 0;
        while (length < total) {
            const count = fs.readSync(fd, chunk, 0, Math.min(chunk.length, total - length), length);
            if (count === 0) break;
            hash.update(chunk.subarray(0, count));
            length += count;
        }
        requireCondition(length === total, `File changed during capture: ${filename}`);
        return { length, sha256: hash.digest('hex') };
    });
}

function requireSameImage(filename, original) {
    const observed = fingerprint(filename);
    requireCondition(sameIdentity(observed.identity, original.identity) && observed.sha256 === original.sha256,
        `Executable changed: ${filename}`);
}

function sha256(bytes) {
    return createHash('sha256').update(bytes).digest('hex');
}

function stageFile(filename, bytes) {
    fs.writeFileSync(filename, bytes, { flag: 'wx' });
    const observation = readBounded(filename, bytes.length);
    requireCondition(observation.bytes.equals(bytes), `Staged bytes differ: ${filename}`);
    return { filename, ...observation };
}

function requireUnchanged({ filename, bytes, identity }) {
    const observed = readBounded(filename, bytes.length);
    requireCondition(sameIdentity(observed.identity, identity) && observed.bytes.equals(bytes),
        `Staged file changed: ${filename}`);
}

function recordArtifact(context, key, file) {
    context.files[key] = file;
    context.receipt.artifacts[key] = {
        bytes: file.length, sha256: sha256(file.bytes), hex: file.bytes.toString('hex'),
    };
}

function invoke(context, name, args, executable = context.stage0, cwd = context.receipt.scratch) {
    const original = executable === context.stage0 ? context.compiler : context.application;
    requireSameImage(executable, original);
    const child = spawnSync(executable, args, {
        cwd, env: context.env, maxBuffer: 16384, timeout: 60000,
        windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
    });
    const stdout = child.stdout ?? Buffer.alloc(0);
    const stderr = child.stderr ?? Buffer.alloc(0);
    context.receipt.stages[name] = {
        status: child.status, signal: child.signal,
        stdoutHex: stdout.toString('hex'), stderrHex: stderr.toString('hex'),
    };
    requireSameImage(executable, original);
    requireCondition(!child.error, `${name} could not finish: ${child.error?.message}`);
    requireCondition(child.signal === null, `${name} exited on a signal`);
    return { status: child.status, stdout, stderr };
}

function requireCleanExit(name, child) {
    requireCondition(child.status === 0 && child.stderr.length === 0,
        `${name} did not exit cleanly. Check its captured channels`);
}

function decodeDiagnostic(name, stdout, sourceLength) {
    const number = '(0|[1-9][0-9]{0,4})';
    const pattern = new RegExp(`^ERROR ([BG][0-9]{3}) ${number} ${number} ${number} ${number}\\n1\\n$`);
    const text = stdout.toString('latin1');
    const match = pattern.exec(text);
    requireCondition(match?.[0] === text, `${name} emitted unexpected stdout`);
    const [, code, ...spans] = match;
    requireCondition(DIAGNOSTICS[name].has(code), `${name} reported an unknown diagnostic code`);
    const [start, end, relatedStart, relatedEnd] = spans.map(Number);
    const relatedValid = code === 'G009' ? relatedStart < relatedEnd && relatedEnd <= sourceLength :
        relatedStart === NO_RELATED && relatedEnd === NO_RELATED;
    requireCondition(start <= end && end <= sourceLength && relatedValid &&
        (code !== 'B109' || (start === 0 && end === 0)), `${name} reported an invalid diagnostic span`);
    return { stage: name, code, start, end, relatedStart, relatedEnd };
}

function frameCount(stage, bytes, sourceLength, width) {
    const { magic, size, max } = stage;
    requireCondition(bytes.length >= HEADER + FOOTER.length && bytes.toString('latin1', 0, 4) === magic &&
        bytes[4] === 1 && bytes[5] === 1 && bytes[6] === (stage.width ?? width) && bytes[7] === 1 &&
        sourceLength > 0 && sourceLength <= MAX_SOURCE && bytes.readUInt16LE(8) === sourceLength,
    `Invalid ${magic} header`);
    const count = bytes.readUInt16LE(10);
    requireCondition(count >= (magic === 'SYET' ? 1 : 2) && count <= max &&
        bytes.length === HEADER + size * count + FOOTER.length && bytes.subarray(-FOOTER.length).equals(FOOTER),
    `Invalid ${magic} row count or footer`);
    return count;
}

function validateTokens(bytes, count, sourceLength) {
    let previous = 0;
    for (let index = 0; index < count; index++) {
        const offset = HEADER + 5 * index;
        const kind = bytes[offset];
        const start = bytes.readUInt16LE(offset + 1);
        const end = bytes.readUInt16LE(offset + 3);
        const valid = index === count - 1 ? kind === 0 && start === sourceLength && end === sourceLength :
            kind >= 1 && kind <= 42 && previous <= start && start < end && end <= sourceLength;
        requireCondition(valid, `Invalid SYET row ${index + 1}`);
        previous = end;
    }
}

function validateOperations(magic, bytes, count, sourceLength, input) {
    if (input) requireCondition(count === input.readUInt16LE(10), `${magic} changed the operation count`);
    for (let index = 0; index < count; index++) {
        const at = HEADER + 18 * index;
        const kind = bytes[at];
        const type = bytes[at + 1];
        const start = bytes.readUInt16LE(at + 2);
        const end = bytes.readUInt16LE(at + 4);
        const relatedStart = bytes.readUInt16LE(at + 6);
        const relatedEnd = bytes.readUInt16LE(at + 8);
        const relatedValid = (relatedStart === NO_RELATED && relatedEnd === NO_RELATED) ||
            ((kind === 17 || kind === 19) && relatedStart < relatedEnd && relatedEnd <= sourceLength);
        const declared = kind === 25 || kind === 26;
        const value = declared || (magic === 'SYER' && (kind <= 16 || kind === 19 || kind === 20));
        requireCondition(kind >= 1 && kind <= 27 && (value ? type === 1 || type === 2 : type === 0) &&
            start < end && end <= sourceLength && relatedValid, `Invalid ${magic} row ${index + 1}`);
        if (input) {
            requireCondition(kind === input[at] && (declared ? type === input[at + 1] : true) &&
                bytes.subarray(at + 2, at + 10).equals(input.subarray(at + 2, at + 10)),
            `${magic} changed the operation or origin at row ${index + 1}`);
            if (kind === 2 || kind === 20) {
                const payloadOffset = at + (kind === 2 ? 10 : 12);
                requireCondition(bytes.readUInt16LE(payloadOffset) === input.readUInt16LE(at + 10),
                    `${magic} changed the Bool literal or call arity at row ${index + 1}`);
            }
        }
    }
}

function validateIr(bytes, count, resolved) {
    requireCondition(count === resolved.readUInt16LE(10), 'SYEI changed the operation count');
    const expected = Buffer.from(resolved);
    expected.write('SYEI', 'ascii');
    const branches = [];
    for (let ordinal = 1; ordinal <= count; ordinal++) {
        const at = HEADER + 18 * (ordinal - 1);
        switch (resolved[at]) {
        case 17:
            branches.push({ ordinal, at, otherwise: null });
            break;
        case 18: {
            const branch = branches.at(-1);
            requireCondition(branch && branch.otherwise === null, `Unexpected SYER Else at row ${ordinal}`);
            branch.otherwise = at;
            expected.writeUInt16LE(ordinal, branch.at + 10);
            break;
        }
        case 19: {
            const branch = branches.pop();
            requireCondition(branch && branch.otherwise !== null, `Unexpected SYER Join at row ${ordinal}`);
            expected.writeUInt16LE(ordinal, branch.at + 12);
            expected.writeUInt16LE(ordinal, branch.otherwise + 10);
            expected.writeUInt16LE(branch.ordinal, at + 10);
            break;
        }
        }
    }
    requireCondition(branches.length === 0 && bytes.equals(expected),
        'SYEI differs from the canonical navigation and rows of SYER');
}

function runStage(context, stage) {
    const { receipt } = context;
    const tool = `${stage.name}.syl`;
    const image = `${stage.name}.exe`;
    const imagePath = path.join(receipt.scratch, image);
    const source = readBounded(path.join(__dirname, tool), MAX_TOOL).bytes;
    const stagedTool = stageFile(path.join(receipt.scratch, tool), source);
    const build = invoke(context, stage.build, ['build', '--edition', 'evolution', tool, '-o', image]);
    requireUnchanged(stagedTool);
    requireCleanExit(stage.build, build);
    requireCondition(build.stdout.length === 0, `${stage.build} emitted unexpected stdout`);
    const fingerprinted = fingerprint(imagePath);
    receipt.tools[stage.name] = { sourceSha256: sha256(source), executableSha256: fingerprinted.sha256 };

    const outputPath = path.join(receipt.scratch, FILES[stage.output]);
    requireCondition(!fs.lstatSync(outputPath, { throwIfNoEntry: false }), `${stage.name} output already exists`);
    const priorFiles = Object.values(context.files);
    for (const file of priorFiles) requireUnchanged(file);
    // Stage 0 pins the native image and grants during the run. The surrounding
    // byte checks verify the captured snapshots in the protected scratch tree.
    const run = invoke(context, stage.name, [
        'run', image, ...stage.inputs.flatMap((key) => ['--input', `entry::${key}=${FILES[key]}`]),
        '--output', `entry::${stage.output}=${FILES[stage.output]}`,
    ]);
    for (const file of priorFiles) requireUnchanged(file);
    requireUnchanged(stagedTool);
    requireSameImage(imagePath, fingerprinted);
    requireCleanExit(stage.name, run);

    const sourceLength = context.files.source.length;
    if (!run.stdout.equals(SUCCESS)) {
        const diagnostic = decodeDiagnostic(stage.name, run.stdout, sourceLength);
        const output = fs.lstatSync(outputPath, { throwIfNoEntry: false });
        requireCondition(!output || (output.isFile() && readBounded(outputPath, 0).length === 0),
            `${stage.name} published data on rejection`);
        return diagnostic;
    }
    const file = { filename: outputPath, ...readBounded(outputPath, HEADER + stage.size * stage.max + FOOTER.length) };
    const count = frameCount(stage, file.bytes, sourceLength, context.width);
    if (stage.output === 'tokens') validateTokens(file.bytes, count, sourceLength);
    if (stage.output === 'parsed') validateOperations(stage.magic, file.bytes, count, sourceLength);
    if (stage.output === 'resolved') validateOperations(stage.magic, file.bytes, count, sourceLength, context.files.parsed.bytes);
    if (stage.output === 'ir') validateIr(file.bytes, count, context.files.resolved.bytes);
    recordArtifact(context, stage.output, file);
    return null;
}

function readExecution(child) {
    if (child.status === 1) {
        const diagnostic = child.stderr.toString('latin1');
        requireCondition(child.stdout.length === 0 && ['R001\n', 'R002\n', 'R005\n'].includes(diagnostic),
            'execute returned an unknown runtime fault. Check its captured channels');
        return { result: null, fault: diagnostic.slice(0, -1) };
    }
    const value = child.stdout.toString('latin1');
    const match = /^(0|-?[1-9][0-9]{0,18})\n$/.exec(value);
    requireCondition(child.status === 0 && child.stderr.length === 0 && match?.[0] === value,
        'execute returned an invalid result. Check its captured channels');
    const result = BigInt(match[1]);
    requireCondition(result >= -9223372036854775808n && result <= 9223372036854775807n,
        'execute returned a result outside signed P64');
    return { result: match[1], fault: null };
}

function emitAndExecute(context) {
    const { receipt, files } = context;
    const scratch = createScratch(receipt.scratch, 'source-free-');
    const ir = stageFile(path.join(scratch, IR_FILE), files.ir.bytes);
    const entries = fs.readdirSync(scratch);
    requireCondition(entries.length === 1 && entries[0] === IR_FILE,
        'Source-free emission scratch must contain only the IR snapshot');
    const expected = receipt.artifacts.ir.sha256;
    const emit = invoke(context, 'emit', ['emit-bootstrap-evolution', expected], context.stage0, scratch);
    requireUnchanged(ir);
    requireUnchanged(files.ir);
    requireCleanExit('emit', emit);
    const text = emit.stdout.toString('latin1');
    const match = /^SYEI(?: [a-f0-9]{64}){6}\n$/.exec(text);
    requireCondition(match?.[0] === text, 'emit returned a malformed identity receipt');
    const [, irSha256, objectSha256, runtimeSha256, linkerSha256, kernel32Sha256, executableSha256] =
        text.slice(0, -1).split(' ');
    requireCondition(irSha256 === expected, 'Emission receipt names a different SYEI digest');
    const executable = path.join(scratch, APPLICATION);
    context.application = fingerprint(executable);
    requireCondition(context.application.sha256 === executableSha256, 'Published executable differs from the emission receipt');
    receipt.emission = {
        scratch, emitterSha256: context.compiler.sha256, irSha256, objectSha256, runtimeSha256,
        linkerSha256, kernel32Sha256, executableSha256,
    };
    receipt.artifacts.executable = { bytes: context.application.length, sha256: executableSha256 };
    const run = invoke(context, 'execute', [], executable, scratch);
    requireUnchanged(ir);
    receipt.execution = readExecution(run);
}

function runEvolutionPipeline(options) {
    const receipt = {
        target: options.target ?? null, outcome: 'failed', diagnostic: null, scratch: null,
        tools: {}, stages: {}, artifacts: {},
    };
    try {
        requireCondition(process.platform === 'win32', 'Use the provisioned native Windows Stage-0 host');
        requireCondition(options.target === 'p32' || options.target === 'p64', 'Use --target p32 or --target p64');
        if (options.emit) {
            requireCondition(options.target === 'p64', '--emit requires --target p64');
            requireCondition(!Object.keys(process.env).some((key) => LINKER_OVERRIDES.has(key.toUpperCase())),
                '--emit requires trusted linker and SDK discovery');
        }
        const stage0 = diskPath(options.stage0);
        requireCondition(/\.exe$/i.test(stage0), 'Select a trusted Stage-0 .exe with --stage0');
        const compiler = fingerprint(stage0);
        receipt.stage0 = { bytes: compiler.length, sha256: compiler.sha256 };
        // Every oversized file is rejected by the scanner after its bounded
        // read. Preserve precisely those observed bytes in the staged copy.
        const source = readBounded(diskPath(options.source), MAX_SOURCE + 1, { prefix: true });
        if (source.identity.size > BigInt(source.length)) {
            receipt.sourceBytesBeforeTruncation = source.identity.size.toString();
        }
        const width = Number(options.target.slice(1));
        receipt.scratch = createScratch(options['trusted-scratch-root'], 'syle-evolution-');
        const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toUpperCase() !== 'SYLE_TIMINGS'));
        const context = { stage0, compiler, receipt, env, width, files: {} };
        for (const [key, bytes] of [['source', source.bytes], ['target', Buffer.of(width)]]) {
            recordArtifact(context, key, stageFile(path.join(receipt.scratch, FILES[key]), bytes));
        }

        for (const stage of STAGES) {
            const diagnostic = runStage(context, stage);
            if (diagnostic) {
                receipt.diagnostic = diagnostic;
                receipt.outcome = 'rejected';
                return receipt;
            }
        }
        if (options.emit) emitAndExecute(context);
        receipt.outcome = options.emit ? 'executed' : 'validated';
    } catch (error) {
        receipt.error = error.message;
    }
    return receipt;
}

const usage = [
    'Usage: node pipeline.cjs --stage0 <trusted.exe>',
    '  --trusted-scratch-root <protected-local-directory> --source <file> --target p32|p64 [--emit]',
    'The caller supplies a physical local scratch root with protected ancestry and ACLs.',
    'Add --emit with --target p64 to emit from a separate source-free directory and run the program.',
    'Exit 0 means IR validated or execution recorded, 1 means source rejection, and 2 means pipeline failure.',
].join('\n');

function main(args) {
    if (args.length === 1 && args[0] === '--help') {
        process.stdout.write(`${usage}\n`);
        return 0;
    }
    try {
        const required = ['stage0', 'trusted-scratch-root', 'source', 'target'];
        const { values, tokens } = parseArgs({
            args, options: {
                ...Object.fromEntries(required.map((key) => [key, { type: 'string' }])),
                emit: { type: 'boolean' },
            },
            strict: true, tokens: true,
        });
        requireCondition(tokens.length === Object.keys(values).length, 'Supply each flag once');
        for (const key of required) requireCondition(values[key], `Missing --${key}`);
        const receipt = runEvolutionPipeline(values);
        process.stdout.write(`${JSON.stringify(receipt)}\n`);
        if (receipt.outcome === 'validated' || receipt.outcome === 'executed') return 0;
        return receipt.outcome === 'rejected' ? 1 : 2;
    } catch (error) {
        process.stderr.write(`${error.message}\n${usage}\n`);
        return 2;
    }
}

module.exports = { runEvolutionPipeline };

if (require.main === module) process.exitCode = main(process.argv.slice(2));
