'use strict';

const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { parseArgs } = require('node:util');

// SYL-033 advances SYL-STD-005 and exercises SYL-PROP-003 and SYL-SEC-001.
// The caller trusts Stage-0, its toolchain, this checkout, and a physical local
// scratch root with protected ancestry and ACLs. The scratch check below
// detects path aliases. The caller supplies the protection from other writers.
const MAX_SOURCE = 2048;
const MAX_RECORDS = 512;
const MAX_TAPE = 8 + 5 * MAX_RECORDS;
const MAX_TREE = 10 + 9 * MAX_RECORDS;
const MAX_BUNDLE = 16 + MAX_SOURCE + MAX_TREE;
const MAX_RESOLVED = 12 + MAX_SOURCE + 20 * MAX_RECORDS + 4;
const MAX_TOOL_SOURCE = 2 * 1024 * 1024;
const NO_BINDING = 65535;
const SUCCESS = Buffer.from('0\n');
const DIAGNOSTICS = {
    scan: new Set(['B101']),
    parse: new Set(['B101', 'B102', 'B103', 'G002', 'G004', 'G006', 'G007', 'G008',
        'G010', 'G011', 'G012', 'G013']),
    analyze: new Set(['B101', 'B104', 'B105', 'G001', 'G008', 'G009']),
};

const SCANNER = {
    build: 'buildScanner', name: 'scan-tape', stage: 'scan',
    input: 'source', output: 'tape', file: 'tokens.sylt', limit: MAX_TAPE,
};
const PARSER = {
    build: 'buildParser', name: 'parse-tape', stage: 'parse',
    input: 'tape', output: 'tree', file: 'tree.syla', limit: MAX_TREE,
};
const ANALYZER = {
    build: 'buildAnalyzer', name: 'analyze-tree', stage: 'analyze',
    input: 'bundle', output: 'resolved', file: 'resolved.sylr', limit: MAX_RESOLVED,
};

function requireCondition(condition, message) {
    if (!condition) throw new Error(message);
}

function validateSourceLength(length) {
    requireCondition(Number.isInteger(length) && length >= 0 && length <= MAX_SOURCE,
        'Source length is outside the arithmetic profile');
}

function validateWidth(width) {
    requireCondition(width === 32 || width === 64, 'Target width must be 32 or 64');
}

function validateTape(tape, sourceLength) {
    validateSourceLength(sourceLength);
    requireCondition(Buffer.isBuffer(tape), 'Expected a token tape buffer');
    const count = (tape.length - 8) / 5;
    requireCondition(Number.isInteger(count) && count >= 1 && count <= MAX_RECORDS &&
        tape.subarray(0, 6).equals(Buffer.from('SYLT\x01\x00')) &&
        tape.readUInt16LE(6) === sourceLength, 'Invalid SYLT header or length');

    const widths = [0, 0, 0, 1, 3, 2, 5, 1, 1, 4, 1, 1, 1, 2, 1, 7, 2, 4, 4, 4, 5, 2];
    let previousEnd = 0;
    for (let index = 0; index < count; index++) {
        const offset = 8 + 5 * index;
        const kind = tape[offset];
        const start = tape.readUInt16LE(offset + 1);
        const end = tape.readUInt16LE(offset + 3);
        if (index === count - 1) {
            requireCondition(kind === 0 && start === sourceLength && end === sourceLength,
                'Invalid SYLT EOF');
            break;
        }
        requireCondition(previousEnd <= start && start < end && end <= sourceLength,
            'Invalid SYLT token span');
        const length = end - start;
        if (kind >= 240 && kind <= 242) {
            requireCondition(index === count - 2 &&
                ((kind === 240 && length === 1) || (kind === 241 && length <= 4) ||
                    (kind === 242 && length >= 2)), 'Invalid SYLT lexical error record');
        } else {
            requireCondition(kind >= 1 && kind < widths.length &&
                (widths[kind] === 0 || widths[kind] === length), 'Invalid SYLT token kind or width');
        }
        previousEnd = end;
    }
    return count;
}

function validateTree(tree, sourceLength) {
    validateSourceLength(sourceLength);
    requireCondition(Buffer.isBuffer(tree) && tree.length >= 10 && tree.length <= MAX_TREE &&
        tree.subarray(0, 6).equals(Buffer.from('SYLA\x01\x00')) &&
        tree.readUInt16LE(6) === sourceLength, 'Invalid SYLA header');
    const count = tree.readUInt16LE(8);
    requireCondition(count >= 2 && count <= MAX_RECORDS && tree.length === 10 + 9 * count,
        'Invalid SYLA node count or length');
    const roots = [];
    for (let id = 1; id <= count; id++) {
        const offset = 10 + 9 * (id - 1);
        const kind = tree[offset];
        const start = tree.readUInt16LE(offset + 1);
        const end = tree.readUInt16LE(offset + 3);
        const left = tree.readUInt16LE(offset + 5);
        const right = tree.readUInt16LE(offset + 7);
        requireCondition(start < end && end <= sourceLength && kind >= 1 && kind <= 6 &&
            (kind === 6) === (id === count), 'Invalid SYLA node kind, span or final Yield');
        if (kind <= 2) {
            requireCondition(left === 0 && right === 0, 'Invalid SYLA leaf children');
            roots.push(id);
        } else if (kind <= 4) {
            requireCondition(roots.length >= 2 && roots.pop() === right && roots.pop() === left,
                'Invalid SYLA binary reduction');
            roots.push(id);
        } else {
            requireCondition(roots.length === 1 && roots.pop() === left && right === 0,
                'Invalid SYLA statement children');
        }
    }
    return count;
}

function packBundle(source, tree, width) {
    validateWidth(width);
    requireCondition(Buffer.isBuffer(source) && Buffer.isBuffer(tree), 'Expected source and AST buffers');
    validateSourceLength(source.length);
    requireCondition(tree.length <= MAX_TREE, 'AST exceeds the bundle ceiling');
    const header = Buffer.alloc(16);
    header.write('SYLS', 'ascii');
    header[4] = 1;
    header[6] = width;
    header.writeUInt16LE(source.length, 8);
    header.writeUInt16LE(tree.length, 10);
    let a = 0;
    let b = 0;
    for (const bytes of [header.subarray(0, 12), source, tree]) {
        for (const byte of bytes) {
            a = (a + byte) % 65521;
            b = (b + a) % 65521;
        }
    }
    header.writeUInt16LE(a, 12);
    header.writeUInt16LE(b, 14);
    return Buffer.concat([header, source, tree]);
}

function validateResolved(result, source, tree, width) {
    validateWidth(width);
    requireCondition(Buffer.isBuffer(source), 'Expected a source buffer');
    const count = validateTree(tree, source.length);
    const recordStart = 12 + source.length;
    requireCondition(Buffer.isBuffer(result) && result.length === recordStart + 20 * count + 4 &&
        result.subarray(0, 6).equals(Buffer.from('SYLR\x01\x00')) &&
        result[6] === width && result[7] === 1 && result.readUInt16LE(8) === source.length &&
        result.readUInt16LE(10) === count && result.subarray(-4).equals(Buffer.from('DONE')),
    'Invalid SYLR header, length or end marker');
    requireCondition(result.subarray(12, recordStart).equals(source),
        'SYLR source identity differs from the captured source');

    const declarations = [];
    const declaredNames = new Set();
    for (let index = 0; index < count; index++) {
        const offset = recordStart + 20 * index;
        const treeOffset = 10 + 9 * index;
        const kind = result[offset];
        requireCondition(kind === tree[treeOffset] && result[offset + 1] === 1 &&
            result.subarray(offset + 2, offset + 10).equals(tree.subarray(treeOffset + 1, treeOffset + 9)),
        'SYLR node kind, type, span or children differ from the validated tree');
        const start = result.readUInt16LE(offset + 2);
        const end = result.readUInt16LE(offset + 4);
        const binding = result.readUInt16LE(offset + 10);
        if (kind === 2 || kind === 5) {
            const name = source.subarray(start, end);
            if (kind === 5) {
                const key = name.toString('hex');
                requireCondition(binding === declarations.length && !declaredNames.has(key),
                    'Invalid SYLR declaration ID or duplicate name');
                declarations.push(name);
                declaredNames.add(key);
            } else {
                requireCondition(binding < declarations.length && name.equals(declarations[binding]),
                    'Invalid SYLR reference ID or name');
            }
        } else {
            requireCondition(binding === NO_BINDING, 'Unexpected SYLR binding ID');
        }
        const literal = result.readBigInt64LE(offset + 12);
        if (kind !== 1) {
            requireCondition(literal === 0n, 'Unexpected SYLR literal field');
        } else {
            requireCondition(end - start <= 20, 'SYLR integer spelling exceeds signed decimal capacity');
            const spelling = source.toString('latin1', start, end);
            const decimal = /^-?(?:0|[1-9][0-9]*)$/.exec(spelling);
            requireCondition(decimal?.[0] === spelling && BigInt(spelling) === literal,
                'SYLR integer payload differs from the source decimal');
            if (width === 32) {
                requireCondition(literal >= -2147483648n && literal <= 2147483647n,
                    'Invalid SYLR P32 literal representation');
            }
        }
    }
    return count;
}

function verifyExpectedArtifact(label, regenerated, expected) {
    requireCondition(Buffer.isBuffer(regenerated) && Buffer.isBuffer(expected) &&
        regenerated.equals(expected), `Expected ${label} does not match the regenerated bytes`);
}

function assertLocalDiskPath(filename) {
    requireCondition(/^[A-Za-z]:\\[^:]*$/.test(filename),
        `Expected a regular local disk path: ${filename}`);
}

function sameIdentity(first, second) {
    return first.dev === second.dev && first.ino === second.ino;
}

function readBounded(filename, limit, sourceIdentity) {
    // lstat avoids opening an obvious device, directory, or symbolic link. The
    // data still comes from one opened regular-file descriptor and its fstat.
    const selected = fs.lstatSync(filename, { bigint: true });
    requireCondition(selected.isFile(), `Expected a regular file: ${filename}`);
    requireCondition(!sourceIdentity || !sameIdentity(selected, sourceIdentity),
        'Use a separate file for each expected artifact comparison');
    const descriptor = fs.openSync(filename, 'r');
    try {
        const before = fs.fstatSync(descriptor, { bigint: true });
        requireCondition(before.isFile() && sameIdentity(selected, before),
            `File identity changed before capture: ${filename}`);
        const bytes = Buffer.alloc(limit + 1);
        let length = 0;
        while (length < bytes.length) {
            const count = fs.readSync(descriptor, bytes, length, bytes.length - length, length);
            if (count === 0) break;
            length += count;
        }
        requireCondition(length <= limit, `File exceeds the ${limit}-byte limit: ${filename}`);
        const after = fs.fstatSync(descriptor, { bigint: true });
        requireCondition(sameIdentity(before, after) && before.size === after.size &&
            before.mtimeNs === after.mtimeNs && before.ctimeNs === after.ctimeNs &&
            BigInt(length) === after.size, `File changed during capture: ${filename}`);
        return { bytes: bytes.subarray(0, length), identity: before };
    } finally {
        fs.closeSync(descriptor);
    }
}

function createScratch(supplied) {
    const root = path.resolve(supplied);
    assertLocalDiskPath(root);
    let directory = root;
    while (true) {
        const actual = fs.realpathSync.native(directory);
        requireCondition(fs.lstatSync(directory).isDirectory() &&
            directory.toLowerCase() === actual.toLowerCase(),
        `Trusted scratch ancestry must be physical: ${directory}`);
        const parent = path.dirname(directory);
        if (parent === directory) break;
        directory = parent;
    }
    return fs.mkdtempSync(path.join(root, 'syle-semantic-'));
}

function requireUnchanged(filename, original) {
    const observed = readBounded(filename, original.length).bytes;
    requireCondition(observed.equals(original), `Staged bytes changed: ${filename}`);
}

function sha256(bytes) {
    return createHash('sha256').update(bytes).digest('hex');
}

function artifact(bytes) {
    return {
        bytes: bytes.length,
        sha256: sha256(bytes),
        hex: bytes.toString('hex'),
    };
}

function invoke(context, stage, args) {
    const child = spawnSync(context.stage0, args, {
        cwd: context.receipt.scratch,
        env: context.env,
        maxBuffer: 16384,
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
    });
    const stdout = child.stdout ?? Buffer.alloc(0);
    const stderr = child.stderr ?? Buffer.alloc(0);
    context.receipt.stages[stage] = {
        status: child.status,
        signal: child.signal,
        stdoutHex: stdout.toString('hex'),
        stderrHex: stderr.toString('hex'),
    };
    return { ...child, stdout, stderr };
}

function requireCleanExit(stage, child) {
    requireCondition(!child.error, `${stage} could not finish: ${child.error?.message}`);
    requireCondition(child.status === 0 && child.stderr.length === 0,
        `${stage} did not exit cleanly. Check its captured channels`);
}

function build(context, stage) {
    const sourceName = `${stage.name}.syl`;
    const source = readBounded(path.join(__dirname, sourceName), MAX_TOOL_SOURCE).bytes;
    const staged = path.join(context.receipt.scratch, sourceName);
    context.receipt.tools[stage.name] = sha256(source);
    fs.writeFileSync(staged, source, { flag: 'wx' });
    requireUnchanged(staged, source);
    const child = invoke(context, stage.build, [
        'build', '--edition', 'evolution', sourceName, '-o', `${stage.name}.exe`,
    ]);
    requireUnchanged(staged, source);
    requireCleanExit(stage.build, child);
    requireCondition(child.stdout.length === 0, `${stage.build} emitted unexpected stdout`);
}

function decodeDiagnostic(stage, stdout, sourceLength) {
    const number = '(0|[1-9][0-9]{0,4})';
    const related = stage === 'analyze' ? ` ${number} ${number}` : '';
    const text = stdout.toString('latin1');
    const match = new RegExp(`^ERROR ([BG][0-9]{3}) ${number} ${number}${related}\\n1\\n$`).exec(text);
    requireCondition(match && match[0] === text, `${stage} emitted unexpected stdout`);
    const [, code, lo, hi, relatedLo, relatedHi] = match;
    requireCondition(DIAGNOSTICS[stage].has(code), `${stage} reported an unknown diagnostic code`);
    const start = Number(lo);
    const end = Number(hi);
    const relatedStart = relatedLo === undefined ? NO_BINDING : Number(relatedLo);
    const relatedEnd = relatedHi === undefined ? NO_BINDING : Number(relatedHi);
    const relatedValid = code === 'G009'
        ? relatedStart < relatedEnd && relatedEnd <= sourceLength
        : relatedStart === NO_BINDING && relatedEnd === NO_BINDING;
    requireCondition(start <= end && end <= sourceLength && relatedValid,
    `${stage} reported an invalid diagnostic span`);
    return { stage, code, start, end, relatedStart, relatedEnd };
}

function execute(context, stage, input, source) {
    const directory = context.receipt.scratch;
    const inputPath = path.join(directory, input.file);
    const sourcePath = path.join(directory, source.file);
    requireUnchanged(sourcePath, source.bytes);
    if (input !== source) requireUnchanged(inputPath, input.bytes);
    // The launcher keeps FILE_SHARE_READ pins on the native image and grant
    // during execution. These external byte checks observe the scratch files.
    const child = invoke(context, stage.stage, [
        'run', `${stage.name}.exe`,
        '--input', `entry::${stage.input}=${input.file}`,
        '--output', `entry::${stage.output}=${stage.file}`,
    ]);
    if (input !== source) requireUnchanged(inputPath, input.bytes);
    requireUnchanged(sourcePath, source.bytes);
    requireCleanExit(stage.stage, child);

    const bytes = readBounded(path.join(directory, stage.file), stage.limit).bytes;
    if (child.stdout.equals(SUCCESS)) {
        return { file: stage.file, bytes };
    }
    const diagnostic = decodeDiagnostic(stage.stage, child.stdout, source.bytes.length);
    requireCondition(bytes.length === 0, `${stage.stage} published bytes on rejection`);
    return { diagnostic };
}

function readExpected(options, sourceIdentity) {
    const result = {};
    for (const [key, limit] of [['source', MAX_SOURCE], ['tape', MAX_TAPE], ['tree', MAX_TREE]]) {
        const filename = options[`expect-${key}`];
        if (filename === undefined) continue;
        requireCondition(typeof filename === 'string' && filename.length > 0,
            `Supply a file path for --expect-${key}`);
        const absolute = path.resolve(filename);
        assertLocalDiskPath(absolute);
        result[key] = readBounded(absolute, limit, sourceIdentity).bytes;
    }
    return result;
}

function rejected(receipt, diagnostic, expected) {
    receipt.diagnostic = diagnostic;
    for (const key of ['tape', 'tree']) {
        requireCondition(!expected[key] || receipt.artifacts[key],
            `Expected ${key} could not be compared because ${diagnostic.stage} rejected the input`);
    }
    receipt.outcome = 'rejected';
    return receipt;
}

function runSemanticPipeline(options) {
    const receipt = {
        target: options.target ?? null,
        outcome: 'failed',
        diagnostic: null,
        scratch: null,
        tools: {},
        stages: {},
        artifacts: {},
    };
    try {
        requireCondition(process.platform === 'win32', 'Use the provisioned native Windows Stage-0 host');
        requireCondition(options.target === 'p32' || options.target === 'p64',
            'Use --target p32 or --target p64');
        const width = Number(options.target.slice(1));
        const stage0 = path.resolve(options.stage0);
        requireCondition(/\.exe$/i.test(stage0), 'Select a trusted Stage-0 .exe with --stage0');
        assertLocalDiskPath(stage0);
        const sourceFile = path.resolve(options.source);
        assertLocalDiskPath(sourceFile);

        const captured = readBounded(sourceFile, MAX_SOURCE);
        const source = { file: 'captured-source.syl', bytes: captured.bytes };
        receipt.artifacts.source = artifact(source.bytes);
        const expected = readExpected(options, captured.identity);
        if (expected.source) verifyExpectedArtifact('source', source.bytes, expected.source);

        receipt.scratch = createScratch(options['trusted-scratch-root']);
        fs.writeFileSync(path.join(receipt.scratch, source.file), source.bytes, { flag: 'wx' });
        const env = Object.fromEntries(
            Object.entries(process.env).filter(([key]) => key.toUpperCase() !== 'SYLE_TIMINGS'),
        );
        const context = { stage0, receipt, env };
        for (const stage of [SCANNER, PARSER, ANALYZER]) build(context, stage);

        const tape = execute(context, SCANNER, source, source);
        if (tape.diagnostic) return rejected(receipt, tape.diagnostic, expected);
        validateTape(tape.bytes, source.bytes.length);
        receipt.artifacts.tape = artifact(tape.bytes);
        if (expected.tape) verifyExpectedArtifact('tape', tape.bytes, expected.tape);

        const tree = execute(context, PARSER, tape, source);
        if (tree.diagnostic) return rejected(receipt, tree.diagnostic, expected);
        validateTree(tree.bytes, source.bytes.length);
        receipt.artifacts.tree = artifact(tree.bytes);
        if (expected.tree) verifyExpectedArtifact('tree', tree.bytes, expected.tree);

        const bundle = { file: 'semantic-input.syls', bytes: packBundle(source.bytes, tree.bytes, width) };
        requireCondition(bundle.bytes.length <= MAX_BUNDLE, 'Bundle exceeds the SYLS ceiling');
        fs.writeFileSync(path.join(receipt.scratch, bundle.file), bundle.bytes, { flag: 'wx' });
        receipt.artifacts.bundle = artifact(bundle.bytes);

        const result = execute(context, ANALYZER, bundle, source);
        if (result.diagnostic) return rejected(receipt, result.diagnostic, expected);
        validateResolved(result.bytes, source.bytes, tree.bytes, width);
        receipt.artifacts.result = artifact(result.bytes);
        receipt.outcome = 'resolved';
        return receipt;
    } catch (error) {
        receipt.error = error.message;
        return receipt;
    }
}

const usage = [
    'Usage: node semantic-pipeline.cjs --stage0 <trusted.exe>',
    '  --trusted-scratch-root <protected-local-directory> --source <file> --target p32|p64',
    '  [--expect-source <file>] [--expect-tape <file>] [--expect-tree <file>]',
    'The caller supplies a physical local scratch root with protected ancestry and ACLs.',
    'Exit 0 means resolved, 1 means application rejection, and 2 means pipeline failure.',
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
            args, options: Object.fromEntries(keys.map((key) => [key, { type: 'string' }])),
            strict: true, tokens: true,
        });
        requireCondition(tokens.length === Object.keys(values).length, 'Supply each flag once');
        for (const key of required) requireCondition(values[key], `Missing --${key}`);
        const receipt = runSemanticPipeline(values);
        process.stdout.write(`${JSON.stringify(receipt)}\n`);
        if (receipt.outcome === 'resolved') return 0;
        return receipt.outcome === 'rejected' ? 1 : 2;
    } catch (error) {
        process.stderr.write(`${error.message}\n${usage}\n`);
        return 2;
    }
}

module.exports = {
    packBundle, runSemanticPipeline, validateResolved, validateTape, validateTree, verifyExpectedArtifact,
};

if (require.main === module) process.exitCode = main(process.argv.slice(2));
