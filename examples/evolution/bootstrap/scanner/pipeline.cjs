'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const { parseArgs } = require('node:util');
const { performance } = require('node:perf_hooks');

const stages = [
    { tool: 'scan', key: 'tokens', file: 'program.syet', magic: 'SYET', rowSize: 5, cap: 2048, limit: 10256,
        inputs: [['source', 'captured.syl']] },
    { tool: 'parse', key: 'parsed', file: 'program.syep', magic: 'SYEP', rowSize: 18, cap: 2000, limit: 36016,
        inputs: [['tokens', 'program.syet']] },
    { tool: 'analyze', key: 'resolved', file: 'program.syer', magic: 'SYER', rowSize: 18, cap: 2000, limit: 36016,
        inputs: [['source', 'captured.syl'], ['parsed', 'program.syep'], ['target', 'width.bin']] },
    { tool: 'lower', key: 'ir', file: 'program.syei', magic: 'SYEI', rowSize: 18, cap: 2000, limit: 36864,
        inputs: [['source', 'captured.syl'], ['resolved', 'program.syer']] },
];
const wideStages = [
    { ...stages[0], source: 'scan-wide.syl', cap: 4096, limit: 20496 },
    ...stages.slice(1),
];
const nominalStages = wideStages.map((stage, index) => index === 0 ? stage :
    { ...stage, cap: 4000, limit: stage.tool === 'lower' ? 73728 : 72016 });

const sha = bytes => createHash('sha256').update(bytes).digest('hex');
function requireCondition(condition, message) {
    if (!condition) throw new Error(message);
}

function physicalScratch(root) {
    const directory = path.resolve(root);
    requireCondition(/^[a-z]:\\/i.test(directory) && directory.length > 3, 'Use physical Windows local scratch');
    requireCondition(fs.realpathSync.native(directory).toLowerCase() === directory.toLowerCase(),
        'Scratch root must be physical');
    for (let current = directory; current.length > 3; current = path.dirname(current)) {
        const info = fs.lstatSync(current);
        requireCondition(info.isDirectory() && !info.isSymbolicLink(), 'Scratch ancestry must be physical');
    }
    return directory;
}

function captured(file, limit) {
    const selection = fs.lstatSync(file, { bigint: true });
    requireCondition(selection.isFile(), `Not a regular file: ${file}`);
    const fd = fs.openSync(file, 'r');
    try {
        const before = fs.fstatSync(fd, { bigint: true });
        requireCondition(before.isFile() && before.dev === selection.dev && before.ino === selection.ino &&
            before.size <= BigInt(limit), `Identity changed or byte limit exceeded: ${file}`);
        const content = Buffer.alloc(Number(before.size));
        for (let offset = 0; offset < content.length;) {
            const actual = fs.readSync(fd, content, offset, content.length - offset, offset);
            requireCondition(actual > 0, `File shortened during capture: ${file}`);
            offset += actual;
        }
        const after = fs.fstatSync(fd, { bigint: true });
        requireCondition(after.size === before.size && after.mtimeNs === before.mtimeNs &&
            after.ctimeNs === before.ctimeNs, `File changed during capture: ${file}`);
        return content;
    } finally {
        fs.closeSync(fd);
    }
}

function checkFrame(bytes, stage, source, width, version) {
    const target = stage.tool === 'scan' || stage.tool === 'parse' ? 0 : width;
    requireCondition(bytes.length >= 16 && bytes.subarray(0, 4).toString('ascii') === stage.magic &&
        bytes[4] === version && bytes[5] === 2 && bytes[6] === target && bytes[7] === 1 &&
        bytes.readUInt16LE(8) === source.length && bytes.subarray(-4).toString('ascii') === 'DONE',
    `Invalid ${stage.magic} frame identity`);
    const rows = bytes.readUInt16LE(10);
    const rowsEnd = 12 + stage.rowSize * rows;
    requireCondition(rows > 0 && rows <= stage.cap && (stage.tool === 'lower' ?
        rowsEnd + 8 <= bytes.length : rowsEnd + 4 === bytes.length), `Invalid ${stage.magic} row count`);
    return rows;
}

function runScannerPipeline(options) {
    requireCondition(process.platform === 'win32' && process.arch === 'x64', 'This bootstrap uses Windows x64 tools');
    const width = { p32: 32, p64: 64 }[options.target];
    requireCondition(width === 32 || width === 64, 'Use --target p32 or p64');
    requireCondition(!options.emit || width === 64, '--emit requires --target p64');
    const nominal = Boolean(options.nominal);
    requireCondition(!nominal || !options['wide-intake'], 'Select one development profile');
    const wide = nominal || Boolean(options['wide-intake']);
    requireCondition(!options.emit || !wide, 'Wide development IR has no native emission route');
    const version = nominal ? 4 : wide ? 3 : 2;
    const disallowed = ['SYLE_LINK_EXE', 'SYLE_KERNEL32_LIB'];
    requireCondition(!Object.keys(process.env).some(key => disallowed.includes(key.toUpperCase())),
        'Use trusted installed toolchain roots for the bootstrap');
    const root = physicalScratch(options['trusted-scratch-root']);
    const stage0 = path.resolve(options.stage0);
    const host = captured(stage0, 64 * 1024 * 1024);
    const source = captured(path.resolve(options.source), 2 * 1024 * 1024);
    const scratch = fs.mkdtempSync(path.join(root, 'syle-scanner-'));
    const receipt = {
        outcome: 'pipeline-failed', target: options.target, artifactVersion: version, scratch,
        compilerSha256: sha(host), tools: {}, stages: {},
        artifacts: { source: { bytes: source.length, sha256: sha(source) } },
    };
    const pins = new Map([[stage0, { bytes: host.length, sha256: sha(host) }]]);
    const processEnv = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
        key.toUpperCase() !== 'SYLE_TIMINGS'));
    function stageBytes(name, data) {
        const file = path.join(scratch, name);
        fs.writeFileSync(file, data, { flag: 'wx' });
        pins.set(file, { bytes: data.length, sha256: sha(data) });
    }
    function verifyPins() {
        for (const [file, info] of pins) {
            requireCondition(sha(captured(file, info.bytes)) === info.sha256,
                `Captured artifact changed: ${file}`);
        }
    }
    function invoke(id, args, cwd = scratch) {
        verifyPins();
        const start = performance.now();
        const result = spawnSync(stage0, args, {
            cwd, env: processEnv, windowsHide: true, maxBuffer: 16384,
            stdio: ['ignore', 'pipe', 'pipe'],
        });
        if (result.error) throw result.error;
        receipt.stages[id] = { status: result.status, signal: result.signal,
            stdoutHex: result.stdout.toString('hex'), stderrHex: result.stderr.toString('hex'),
            elapsedMs: performance.now() - start };
        verifyPins();
        return result;
    }

    try {
        stageBytes('captured.syl', source);
        stageBytes('width.bin', Buffer.from([width]));
        receipt.moduleSha256 = {};
        for (const name of ['storage.syl', 'source-pages.syl', 'code-pages.syl']) {
            const module = captured(path.join(__dirname, name), 256 * 1024);
            stageBytes(name, module);
            receipt.moduleSha256[name] = sha(module);
        }
        receipt.storageSha256 = receipt.moduleSha256['storage.syl'];
        if (wide) {
            const name = 'token-profile.syl';
            const selection = nominal ? 'token-profile-nominal.syl' : name;
            const profile = captured(path.join(__dirname, selection), 4096);
            stageBytes(name, profile);
            receipt.moduleSha256[name] = sha(profile);
        }
        for (const stage of nominal ? nominalStages : wide ? wideStages : stages) {
            const sourceName = stage.source ?? `${stage.tool}.syl`;
            const exeName = `${stage.tool}.exe`;
            const stageSource = captured(path.join(__dirname, sourceName), 256 * 1024);
            stageBytes(sourceName, stageSource);
            const built = invoke(`build-${stage.tool}`,
                ['build', '--edition', 'evolution', sourceName, '-o', exeName]);
            requireCondition(built.status === 0 && !built.stdout.length && !built.stderr.length,
                `Stage-0 build failed: ${stage.tool}`);
            const binaryPath = path.join(scratch, exeName);
            const binary = captured(binaryPath, 16 * 1024 * 1024);
            pins.set(binaryPath, { bytes: binary.length, sha256: sha(binary) });
            receipt.tools[stage.tool] = { sourceSha256: sha(stageSource), imageSha256: sha(binary) };
            const args = stage.inputs.flatMap(([key, name]) => ['--input', `entry::${key}=${name}`]);
            const result = invoke(stage.tool, ['run', exeName, ...args, '--output', `entry::${stage.key}=${stage.file}`]);
            requireCondition(result.status === 0 && !result.stderr.length, `Stage failed: ${stage.tool}`);
            const file = path.join(scratch, stage.file);
            const data = captured(file, stage.limit);
            if (!result.stdout.equals(Buffer.from('0\n'))) {
                const diagnostic = /^ERROR ([A-Z][0-9]{3}) ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)\n1\n$/
                    .exec(result.stdout.toString('ascii'));
                requireCondition(diagnostic && !data.length, `Malformed rejection: ${stage.tool}`);
                receipt.diagnostic = { stage: stage.tool, code: diagnostic[1], locations: diagnostic.slice(2).map(Number) };
                receipt.outcome = 'rejected';
                return receipt;
            }
            const rows = checkFrame(data, stage, source, width, version);
            const info = { bytes: data.length, sha256: sha(data) };
            pins.set(file, info);
            receipt.artifacts[stage.key] = { ...info, rows };
        }
        receipt.outcome = 'lowered';
        if (options.emit) {
            const isolated = fs.mkdtempSync(path.join(scratch, 'source-free-'));
            const file = path.join(isolated, 'program.syei');
            const input = captured(path.join(scratch, 'program.syei'), 36864);
            const irSha256 = receipt.artifacts.ir.sha256;
            requireCondition(sha(input) === irSha256, 'IR input changed after lowering');
            fs.writeFileSync(file, input, { flag: 'wx' });
            pins.set(file, { bytes: input.length, sha256: irSha256 });
            receipt.outcome = 'pipeline-failed';
            const emitted = invoke('emit', ['emit-bootstrap-scanner', irSha256], isolated);
            const message = emitted.stdout.toString('ascii');
            const fields = message.trimEnd().split(' ');
            requireCondition(emitted.status === 0 && !emitted.stderr.length && fields.length === 7 &&
                fields[0] === 'SYEI' && fields[1] === irSha256 &&
                fields.slice(1).every(field => /^[0-9a-f]{64}$/.test(field)) &&
                message === fields.join(' ') + '\n', 'Invalid scanner emission receipt');
            const image = path.join(isolated, 'program.exe');
            const executableSha256 = sha(captured(image, 4 * 1024 * 1024));
            requireCondition(executableSha256 === fields[6], 'Published scanner differs from receipt');
            receipt.emission = { scratch: isolated, executableSha256, irSha256,
                objectSha256: fields[2], runtimeSha256: fields[3], linkerSha256: fields[4], sdkSha256: fields[5] };
            receipt.outcome = 'emitted';
        }
    } catch (error) {
        receipt.error = error.message;
    }
    return receipt;
}

function main(args) {
    try {
        const names = ['stage0', 'source', 'trusted-scratch-root', 'target'];
        const { values, tokens } = parseArgs({ args, strict: true, tokens: true,
            options: { ...Object.fromEntries(names.map(key => [key, { type: 'string' }])),
                emit: { type: 'boolean' }, 'wide-intake': { type: 'boolean' }, nominal: { type: 'boolean' } } });
        requireCondition(names.every(name => values[name]) && tokens.length === Object.keys(values).length,
            'Use --stage0, --source, --target and --trusted-scratch-root exactly once. Select --wide-intake or --nominal for development IR, or --emit for approved P64 scanner emission.');
        const receipt = runScannerPipeline(values);
        process.stdout.write(`${JSON.stringify(receipt)}\n`);
        return ['lowered', 'emitted'].includes(receipt.outcome) ? 0 : receipt.outcome === 'rejected' ? 1 : 2;
    } catch (error) {
        process.stderr.write(`${error.message}\n`);
        return 2;
    }
}

module.exports = { runScannerPipeline };
if (require.main === module) process.exitCode = main(process.argv.slice(2));
