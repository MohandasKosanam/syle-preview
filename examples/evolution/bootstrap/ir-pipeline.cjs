'use strict';

const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { parseArgs } = require('node:util');
const { runSemanticPipeline, validateResolved } = require('./semantic-pipeline.cjs');

// SYL-034 advances SYL-STD-005 with the same trusted scratch and grant
// assumptions as SYL-033 (SYL-SEC-001). Spans preserve SYL-PROP-003.
const HEADER_LENGTH = 12;
const IR_RECORD_LENGTH = 18;
const RESOLVED_RECORD_LENGTH = 20;
const MAX_IR = HEADER_LENGTH + 512 * IR_RECORD_LENGTH + 4;
const MAX_BINDINGS = 169;
const MAX_TOOL_SOURCE = 2 * 1024 * 1024;
const SUCCESS = Buffer.from('0\n');
const REJECTION = Buffer.from('ERROR B106 0 0 65535 65535\n1\n');
const LINKER_OVERRIDES = new Set(['SYLE_LINK_EXE', 'SYLE_KERNEL32_LIB']);
const STAGED_SEMANTIC_FILES = {
    source: 'captured-source.syl',
    tape: 'tokens.sylt',
    tree: 'tree.syla',
    bundle: 'semantic-input.syls',
    result: 'resolved.sylr',
};
const TOOL_SOURCE = 'lower-ir.syl';
const TOOL_EXECUTABLE = 'lower-ir.exe';
const IR_FILE = 'program.syli';
const APPLICATION = 'program.exe';

function requireCondition(condition, message) {
    if (!condition) throw new Error(message);
}

function validateIr(ir, result, source, tree, width) {
    const count = validateResolved(result, source, tree, width);
    const expected = Buffer.alloc(HEADER_LENGTH + IR_RECORD_LENGTH * count + 4);
    expected.write('SYLI', 'ascii');
    expected[4] = 1;
    expected[6] = width;
    expected[7] = 1;
    expected.writeUInt16LE(source.length, 8);
    expected.writeUInt16LE(count, 10);
    expected.write('DONE', expected.length - 4, 'ascii');

    const roots = [];
    let bindings = 0;
    for (let index = 0; index < count; index++) {
        const resolvedOffset = HEADER_LENGTH + source.length + RESOLVED_RECORD_LENGTH * index;
        const offset = HEADER_LENGTH + IR_RECORD_LENGTH * index;
        const kind = result[resolvedOffset];
        expected[offset] = kind;
        expected[offset + 1] = kind <= 4 ? 1 : 0;
        result.copy(expected, offset + 2, resolvedOffset + 2, resolvedOffset + 6);

        // Derive operands from the validated postorder shape, independently
        // of both the SYLR child fields and the lowerer's operand fields.
        if (kind === 3 || kind === 4) {
            expected.writeUInt16LE(roots.pop(), offset + 8);
            expected.writeUInt16LE(roots.pop(), offset + 6);
        } else if (kind >= 5) {
            expected.writeUInt16LE(roots.pop(), offset + 6);
        }
        if (kind <= 4) roots.push(index + 1);

        if (kind === 1) {
            const literal = result.readBigInt64LE(resolvedOffset + 12);
            expected.writeBigInt64LE(literal, offset + 10);
        } else if (kind === 2 || kind === 5) {
            const binding = result.readUInt16LE(resolvedOffset + 10);
            if (kind === 5) {
                requireCondition(binding === bindings && bindings < MAX_BINDINGS,
                    'Invalid SYLR binding ID for canonical IR');
                bindings++;
            } else {
                requireCondition(binding < bindings, 'SYLR read references an unfinished binding');
            }
            expected.writeUInt16LE(binding, offset + 10);
        }
    }

    requireCondition(Buffer.isBuffer(ir) && ir.equals(expected),
        'SYLI differs from the canonical IR derived from the captured source and validated SYLR');
    return count;
}

function sameIdentity(first, second) {
    return first.dev === second.dev && first.ino === second.ino;
}

function captureFile(filename, read) {
    const selected = fs.lstatSync(filename, { bigint: true });
    requireCondition(selected.isFile(), `Expected a regular file: ${filename}`);
    const fd = fs.openSync(filename, 'r');
    try {
        const before = fs.fstatSync(fd, { bigint: true });
        requireCondition(before.isFile() && sameIdentity(selected, before),
            `File identity changed before capture: ${filename}`);
        const { length, value } = read(fd, before.size);
        const after = fs.fstatSync(fd, { bigint: true });
        requireCondition(sameIdentity(before, after) && before.size === after.size &&
            before.mtimeNs === after.mtimeNs && before.ctimeNs === after.ctimeNs &&
            BigInt(length) === after.size, `File changed during capture: ${filename}`);
        return value;
    } finally {
        fs.closeSync(fd);
    }
}

function readBounded(filename, limit) {
    return captureFile(filename, (fd) => {
        const bytes = Buffer.alloc(limit + 1);
        let length = 0;
        while (length < bytes.length) {
            const count = fs.readSync(fd, bytes, length, bytes.length - length, length);
            if (count === 0) break;
            length += count;
        }
        requireCondition(length <= limit, `File exceeds the ${limit}-byte limit: ${filename}`);
        return { length, value: bytes.subarray(0, length) };
    });
}

function digestFile(filename) {
    return captureFile(filename, (fd, size) => {
        requireCondition(size <= BigInt(Number.MAX_SAFE_INTEGER), `File is too large to hash: ${filename}`);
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
        return { length, value: { bytes: length, sha256: hash.digest('hex') } };
    });
}

function requireUnchanged(filename, original) {
    requireCondition(readBounded(filename, original.length).equals(original),
        `Staged bytes changed: ${filename}`);
}

function sha256(bytes) {
    return createHash('sha256').update(bytes).digest('hex');
}

function invoke(executable, receipt, stage, args) {
    const child = spawnSync(executable, args, {
        cwd: receipt.scratch,
        env: Object.fromEntries(
            Object.entries(process.env).filter(([key]) => key.toUpperCase() !== 'SYLE_TIMINGS'),
        ),
        maxBuffer: 16384,
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
    });
    const stdout = child.stdout ?? Buffer.alloc(0);
    const stderr = child.stderr ?? Buffer.alloc(0);
    receipt.stages[stage] = {
        status: child.status,
        signal: child.signal,
        stdoutHex: stdout.toString('hex'),
        stderrHex: stderr.toString('hex'),
    };
    return { ...child, stdout, stderr };
}

function requireCleanExit(stage, child) {
    requireCondition(!child.error, `${stage} could not finish: ${child.error?.message}`);
    requireCondition(child.status === 0 && child.signal === null && child.stderr.length === 0,
        `${stage} did not exit cleanly. Check its captured channels`);
}

function readEmissionReceipt(stdout) {
    const text = stdout.toString('latin1');
    const match = /^SYLI(?: [a-f0-9]{64}){6}\n$/.exec(text);
    requireCondition(match?.[0] === text, 'emit returned a malformed identity receipt');
    const [, irSha256, objectSha256, runtimeSha256, linkerSha256, kernel32Sha256, executableSha256] =
        text.slice(0, -1).split(' ');
    return { irSha256, objectSha256, runtimeSha256, linkerSha256, kernel32Sha256, executableSha256 };
}

function readExecutionReceipt(child) {
    requireCondition(!child.error, `execute could not finish: ${child.error?.message}`);
    requireCondition(child.signal === null, 'execute exited on a signal. Check its captured channels');
    if (child.status === 1) {
        const diagnostic = child.stderr.toString('latin1');
        requireCondition(child.stdout.length === 0 && (diagnostic === 'R001\n' || diagnostic === 'R002\n'),
            'execute returned an unknown runtime fault. Check its captured channels');
        return { result: null, fault: diagnostic.slice(0, -1) };
    }
    const text = child.stdout.toString('latin1');
    const result = /^(0|-?[1-9][0-9]{0,18})\n$/.exec(text);
    requireCondition(child.status === 0 && child.stderr.length === 0 && result?.[0] === text,
        'execute returned an invalid result. Check its captured channels');
    const integer = BigInt(result[1]);
    requireCondition(integer >= -9223372036854775808n && integer <= 9223372036854775807n,
        'execute returned a result outside signed P64');
    return { result: result[1], fault: null };
}

function emitAndExecute(stage0, receipt, ir) {
    const irFile = path.join(receipt.scratch, IR_FILE);
    const application = path.join(receipt.scratch, APPLICATION);
    const emitter = digestFile(stage0);
    requireCondition(!fs.lstatSync(application, { throwIfNoEntry: false }),
        'The emission destination already exists');
    requireUnchanged(irFile, ir);
    const emit = invoke(stage0, receipt, 'emit', ['emit-bootstrap', receipt.artifacts.ir.sha256]);
    requireUnchanged(irFile, ir);
    requireCondition(digestFile(stage0).sha256 === emitter.sha256, 'Emitter bytes changed during emission');
    requireCleanExit('emit', emit);
    const identities = readEmissionReceipt(emit.stdout);
    requireCondition(identities.irSha256 === receipt.artifacts.ir.sha256,
        'Emission receipt names a different SYLI digest');
    const executable = digestFile(application);
    requireCondition(executable.bytes > 0 && executable.sha256 === identities.executableSha256,
        'Published executable differs from the emission receipt');
    receipt.emission = { emitterSha256: emitter.sha256, ...identities };
    receipt.artifacts.executable = executable;

    const run = invoke(application, receipt, 'execute', []);
    requireCondition(digestFile(application).sha256 === executable.sha256,
        'Executable bytes changed during execution');
    receipt.execution = readExecutionReceipt(run);
}

function emissionPreflight(settings) {
    if (settings.target !== 'p64') return '--emit requires --target p64';
    const overrides = Object.keys(process.env).filter((key) => LINKER_OVERRIDES.has(key.toUpperCase()));
    if (overrides.length > 0) return '--emit uses trusted discovery without direct linker or SDK overrides';
    return null;
}

function runIrPipeline(options) {
    const settings = { ...options };
    if (settings.emit === true) {
        const error = emissionPreflight(settings);
        if (error) return {
            target: settings.target ?? null,
            outcome: 'failed',
            diagnostic: null,
            scratch: null,
            tools: {},
            stages: {},
            artifacts: {},
            error,
        };
    }
    const receipt = runSemanticPipeline(settings);
    if (receipt.outcome !== 'resolved') return receipt;

    receipt.outcome = 'failed';
    try {
        const stage0 = path.resolve(settings.stage0);
        const staged = Object.fromEntries(Object.entries(STAGED_SEMANTIC_FILES).map(([key, file]) => [
            key, { file, bytes: Buffer.from(receipt.artifacts[key].hex, 'hex') },
        ]));
        const toolSource = readBounded(path.join(__dirname, TOOL_SOURCE), MAX_TOOL_SOURCE);
        const stagedTool = path.join(receipt.scratch, TOOL_SOURCE);
        receipt.tools['lower-ir'] = sha256(toolSource);
        fs.writeFileSync(stagedTool, toolSource, { flag: 'wx' });
        requireUnchanged(stagedTool, toolSource);
        const build = invoke(stage0, receipt, 'buildLowerer', [
            'build', '--edition', 'evolution', TOOL_SOURCE, '-o', TOOL_EXECUTABLE,
        ]);
        requireUnchanged(stagedTool, toolSource);
        requireCleanExit('buildLowerer', build);
        requireCondition(build.stdout.length === 0, 'buildLowerer emitted unexpected stdout');

        for (const { file, bytes } of Object.values(staged)) {
            requireUnchanged(path.join(receipt.scratch, file), bytes);
        }
        // The launcher pins the native image and its input. The protected
        // scratch root is inherited from the semantic pipeline.
        const lower = invoke(stage0, receipt, 'lower', [
            'run', TOOL_EXECUTABLE,
            '--input', `entry::resolved=${staged.result.file}`,
            '--output', `entry::ir=${IR_FILE}`,
        ]);
        for (const { file, bytes } of Object.values(staged)) {
            requireUnchanged(path.join(receipt.scratch, file), bytes);
        }
        requireUnchanged(stagedTool, toolSource);
        requireCleanExit('lower', lower);

        const ir = readBounded(path.join(receipt.scratch, IR_FILE), MAX_IR);
        if (lower.stdout.equals(REJECTION)) {
            requireCondition(ir.length === 0, 'lower published bytes on rejection');
            receipt.diagnostic = {
                stage: 'lower', code: 'B106', start: 0, end: 0, relatedStart: 65535, relatedEnd: 65535,
            };
            throw new Error('lower rejected the validated resolved input');
        }
        requireCondition(lower.stdout.equals(SUCCESS), 'lower emitted unexpected stdout');
        validateIr(ir, staged.result.bytes, staged.source.bytes, staged.tree.bytes,
            Number(settings.target.slice(1)));
        receipt.artifacts.ir = { bytes: ir.length, sha256: sha256(ir), hex: ir.toString('hex') };
        if (settings.emit === true) emitAndExecute(stage0, receipt, ir);
        receipt.outcome = settings.emit === true ? 'executed' : 'validated';
    } catch (error) {
        receipt.error = error.message;
    }
    return receipt;
}

const usage = [
    'Usage: node ir-pipeline.cjs --stage0 <trusted.exe>',
    '  --trusted-scratch-root <protected-local-directory> --source <file> --target p32|p64',
    '  [--expect-source <file>] [--expect-tape <file>] [--expect-tree <file>] [--emit]',
    'The caller supplies a physical local scratch root with protected ancestry and ACLs.',
    'Add --emit with --target p64 to emit and run the validated program.',
    'Exit 0 means IR validated or execution recorded, 1 means source rejection, and 2 means pipeline failure.',
].join('\n');

function main(args) {
    if (args.length === 1 && args[0] === '--help') {
        process.stdout.write(`${usage}\n`);
        return 0;
    }
    try {
        const required = ['stage0', 'trusted-scratch-root', 'source', 'target'];
        const keys = [...required, 'expect-source', 'expect-tape', 'expect-tree'];
        const { values, tokens } = parseArgs({
            args, options: {
                ...Object.fromEntries(keys.map((key) => [key, { type: 'string' }])),
                emit: { type: 'boolean' },
            },
            strict: true, tokens: true,
        });
        requireCondition(tokens.length === Object.keys(values).length, 'Supply each flag once');
        for (const key of required) requireCondition(values[key], `Missing --${key}`);
        const receipt = runIrPipeline(values);
        process.stdout.write(`${JSON.stringify(receipt)}\n`);
        if (receipt.outcome === 'validated' || receipt.outcome === 'executed') return 0;
        return receipt.outcome === 'rejected' ? 1 : 2;
    } catch (error) {
        process.stderr.write(`${error.message}\n${usage}\n`);
        return 2;
    }
}

module.exports = { runIrPipeline, validateIr };

if (require.main === module) process.exitCode = main(process.argv.slice(2));
