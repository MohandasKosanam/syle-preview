'use strict';

// SYL-039. The host freezes explicit bytes, invokes the four stages, and frames
// their outputs. All import discovery, name resolution and lowering run in Syle.
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { performance } = require('node:perf_hooks');

const roles = {
    scan: ['source-pages'],
    parse: ['code-pages', 'source-pages', 'storage'],
    analyze: ['code-pages', 'source-pages', 'graph', 'catalog', 'storage'],
    lower: ['code-pages', 'source-pages', 'storage'],
};
const shared = new Set(['code-pages', 'source-pages', 'storage']);
const digest = bytes => crypto.createHash('sha256').update(bytes).digest('hex');
const identity = bytes => ({ bytes: bytes.length, sha256: digest(bytes) });
const MiB = 1024 * 1024;

function physical(directory) {
    const resolved = path.resolve(directory);
    assert.match(resolved, /^[a-z]:\\.+/i);
    assert.equal(fs.realpathSync.native(resolved).toLowerCase(), resolved.toLowerCase());
    for (let current = resolved; current.length > 3; current = path.dirname(current)) {
        const stat = fs.lstatSync(current);
        assert.ok(stat.isDirectory() && !stat.isSymbolicLink(), 'Physical local directories required');
    }
    return resolved;
}

function capture(file, limit) {
    const selection = fs.lstatSync(file, { bigint: true });
    assert.ok(selection.isFile() && selection.size <= BigInt(limit), 'Invalid or oversized snapshot');
    const fd = fs.openSync(file, 'r');
    try {
        const before = fs.fstatSync(fd, { bigint: true });
        assert.ok(before.isFile() && before.dev === selection.dev && before.ino === selection.ino &&
            before.size === selection.size, 'Snapshot identity changed');
        const bytes = Buffer.alloc(Number(before.size));
        for (let at = 0; at < bytes.length;) {
            const n = fs.readSync(fd, bytes, at, bytes.length - at, at);
            assert.ok(n > 0, 'Snapshot shortened');
            at += n;
        }
        const after = fs.fstatSync(fd, { bigint: true });
        assert.ok(before.size === after.size && before.mtimeNs === after.mtimeNs &&
            before.ctimeNs === after.ctimeNs, 'Snapshot changed during capture');
        return bytes;
    } finally {
        fs.closeSync(fd);
    }
}

function little(size, value) {
    const bytes = Buffer.alloc(size);
    bytes.writeUIntLE(value, 0, size);
    return bytes;
}

function sourcePack(sources) {
    assert.doesNotMatch(sources.keys().next().value, /[\\/]/, 'Entry must be a basename');
    const parts = [Buffer.from('SYMS'), Buffer.from([5, sources.size])];
    let total = 0;
    for (const [name, content] of sources) {
        assert.match(name, /^[\x20-\x7e]{1,1024}$/);
        const key = Buffer.from(name, 'ascii');
        assert.ok(Buffer.isBuffer(content) && content.length <= 2 * MiB);
        total += content.length;
        assert.ok(total <= 8 * MiB);
        parts.push(little(2, key.length), little(4, content.length), key, content);
    }
    return Buffer.concat(parts);
}

function frames(bytes, magic, stride) {
    const result = [];
    let sourceBase = 0;
    for (let at = 0; at < bytes.length;) {
        assert.ok(at + 16 <= bytes.length && bytes.subarray(at, at + 4).equals(Buffer.from(magic)));
        assert.deepEqual([...bytes.subarray(at + 4, at + 8)], [5, 2, 0, 1]);
        const length = bytes.readUInt16LE(at + 8);
        const rows = bytes.readUInt16LE(at + 10);
        assert.ok(length <= 36855 && rows <= (stride === 5 ? 4096 : 4000));
        const end = at + 12 + stride * rows;
        assert.ok(bytes.subarray(end, end + 4).equals(Buffer.from('DONE')));
        result.push({ sourceBase, length, rows });
        sourceBase += length;
        at = end + 4;
    }
    assert.ok(result.length >= 1 && result.length <= 256);
    return result;
}

function createPipeline(compiler, scratch, producer) {
    assert.equal(process.platform, 'win32');
    assert.equal(process.arch, 'x64');
    const seed = path.resolve(compiler);
    physical(path.dirname(seed));
    const generation = producer?.generation ?? 0;
    assert.ok(Number.isInteger(generation) && generation >= 0 && generation <= 3);
    const directory = producer?.exact
        ? path.join(physical(scratch), 'g' + generation)
        : fs.mkdtempSync(path.join(physical(scratch), 'syle-g' + generation + '-'));
    if (producer?.exact) fs.mkdirSync(directory);
    const pins = new Map();
    const tools = new Map();
    const tokenCache = new Map();
    const rejected = new Map();
    const environment = { ...process.env };
    for (const key of Object.keys(environment)) {
        if (['SYLE_LINK_EXE', 'SYLE_KERNEL32_LIB', 'SYLE_TIMINGS'].includes(key.toUpperCase())) {
            delete environment[key];
        }
    }
    const receipt = {
        generation, wire: 5, seed: identity(capture(seed, 64 * MiB)), sources: {},
        executables: {}, stages: [], projects: {},
    };
    const file = name => path.join(directory, name);
    if (producer) {
        assert.equal(receipt.seed.sha256, producer.launcher);
        assert.deepEqual(Object.keys(producer.images), Object.keys(roles));
        receipt.producer = producer.parent;
    }
    function save(name, bytes) {
        fs.writeFileSync(file(name), bytes, { flag: 'wx' });
        pins.set(name, identity(bytes));
    }
    function pinned(name) {
        const pin = pins.get(name);
        const bytes = capture(file(name), pin.bytes);
        assert.equal(digest(bytes), pin.sha256, 'Replaced snapshot ' + name);
        return bytes;
    }
    function invoke(label, args, inputs) {
        function check() {
            assert.equal(digest(capture(seed, receipt.seed.bytes)), receipt.seed.sha256);
            for (const input of inputs) pinned(input);
        }
        check();
        const start = performance.now();
        const child = spawnSync(seed, args, {
            cwd: directory, windowsHide: true, maxBuffer: 64 * 1024, env: environment,
            stdio: ['ignore', 'pipe', 'pipe'],
        });
        const elapsedMs = performance.now() - start;
        if (child.error) throw child.error;
        check();
        receipt.stages.push({
            label, args, elapsedMs, status: child.status, signal: child.signal,
            stdoutHex: child.stdout.toString('hex'), stderrHex: child.stderr.toString('hex'),
        });
        assert.equal(child.status, 0, label + ' ' + child.stderr.toString());
        assert.equal(child.stderr.length, 0);
        return child;
    }
    for (const name of new Set([...Object.keys(roles), ...Object.values(roles).flat()])) {
        const key = name + '.syl';
        const parent = shared.has(name) ? path.join(__dirname, '..', 'scanner') : __dirname;
        const bytes = capture(path.join(physical(parent), key), 2 * MiB);
        if (producer) assert.equal(digest(bytes), producer.sources[key], 'Source changed ' + key);
        save(key, bytes);
        tools.set(key, bytes);
        receipt.sources[key] = { ...identity(bytes), path: path.relative(__dirname, path.join(parent, key)) };
    }
    for (const [role, imports] of Object.entries(roles)) {
        const exe = role + '.exe';
        const inputs = [role, ...imports].map(name => name + '.syl');
        if (producer) {
            const { image, sha256 } = producer.images[role];
            physical(path.dirname(image));
            const imageBytes = capture(image, 16 * MiB);
            assert.equal(digest(imageBytes), sha256, 'Unexpected producer ' + role);
            save(exe, imageBytes);
        } else {
            const child = invoke('build-' + role, ['build', '--edition', 'evolution', inputs[0], '-o', exe], inputs);
            assert.equal(child.stdout.length, 0);
        }
        const pin = identity(capture(file(exe), 16 * MiB));
        if (producer) assert.equal(pin.sha256, producer.images[role].sha256);
        pins.set(exe, pin);
        receipt.executables[role] = { ...pin, inputs, origin: producer?.images[role].image };
    }

    function run(role, inputs, port, output) {
        const exe = role + '.exe';
        const args = ['run', exe];
        for (const [key, name] of Object.entries(inputs)) args.push('--input', key + '=' + name);
        args.push('--output', 'entry::' + port + '=' + output);
        const child = invoke(output, args, [exe, ...Object.values(inputs)]);
        const bytes = capture(file(output), 16 * MiB);
        const ok = child.stdout.equals(Buffer.from('0\n'));
        if (!ok) assert.match(child.stdout.toString(), /^ERROR [A-Z]\d{3} [0-9 ]+\n1\n$/);
        const pin = identity(bytes);
        pins.set(output, pin);
        receipt.stages.at(-1).artifact = pin;
        receipt.stages.at(-1).usable = ok;
        return { ok, stage: role, stdout: child.stdout, stderr: child.stderr, status: child.status,
            file: ok ? file(output) : undefined, bytes: ok ? bytes : undefined };
    }

    function compile(id, sources, width) {
        assert.match(id, /^[a-z][a-z0-9-]{0,63}$/);
        assert.ok(sources instanceof Map && sources.size >= 1 && sources.size <= 33);
        assert.ok(width === 32 || width === 64);
        const source = id + '.syms';
        const parsed = id + '.symp';
        const target = id + '.width';
        const resolved = id + '.sygr';
        const ir = id + '.sygi';
        save(source, sourcePack(sources));
        save(target, Buffer.from([width]));
        const project = { width, units: [], snapshot: pins.get(source) };
        receipt.projects[id] = project;
        const parts = [Buffer.from('SYMP'), Buffer.from([5, sources.size])];
        let size = 6;
        for (const [name, bytes] of sources) {
            const key = digest(bytes);
            if (rejected.has(key)) return rejected.get(key);
            let unit = tokenCache.get(key);
            if (!unit) {
                const stem = 'unit-' + key;
                save(stem + '.syl', bytes);
                const tape = run('scan', { 'entry::source': stem + '.syl' }, 'tokens', stem + '.syet');
                if (!tape.ok) {
                    rejected.set(key, tape);
                    return tape;
                }
                const tree = run('parse', { 'entry::tokens': stem + '.syet' }, 'parsed', stem + '.syep');
                if (!tree.ok) {
                    rejected.set(key, tree);
                    return tree;
                }
                const tokens = frames(tape.bytes, 'SYET', 5);
                const nodes = frames(tree.bytes, 'SYEP', 18);
                assert.deepEqual(tokens.map(t => t.length), nodes.map(t => t.length));
                assert.equal(tokens.reduce((total, frame) => total + frame.length, 0), bytes.length);
                unit = { stem, source: identity(bytes), tokens: identity(tape.bytes), parsed: identity(tree.bytes),
                    frames: tokens.map((t, i) => ({ ...t, parsedRows: nodes[i].rows })) };
                tokenCache.set(key, unit);
            }
            project.units.push({ name, ...unit });
            const artifact = pinned(unit.stem + '.syep');
            size += 4 + artifact.length;
            assert.ok(size <= 16 * MiB, 'Parsed project capacity exceeded');
            parts.push(little(4, artifact.length), artifact);
        }
        const packed = Buffer.concat(parts);
        assert.ok(packed.length <= 16 * MiB);
        save(parsed, packed);
        project.parsed = pins.get(parsed);
        const result = run('analyze', {
            'graph.syl::source': source, 'graph.syl::parsed': parsed, 'entry::target': target,
        }, 'resolved', resolved);
        project.resolved = pins.get(resolved);
        if (!result.ok) return result;
        const lowered = run('lower', { 'entry::source': source, 'entry::resolved': resolved }, 'ir', ir);
        project.ir = pins.get(ir);
        return lowered;
    }
    function finish() {
        for (const name of pins.keys()) pinned(name);
        save('receipt.json', Buffer.from(JSON.stringify(receipt, null, 2) + '\n'));
        return receipt;
    }
    function rebuildInputs() {
        const entries = [];
        for (const [role, imports] of Object.entries(roles)) {
            const files = [role, ...imports].map(name => name + '.syl');
            const sources = new Map(files.map(name => [name, tools.get(name)]));
            for (const width of [32, 64]) {
                const id = role + '-p' + width;
                const result = compile(id, sources, width);
                assert.ok(result.ok, id + ' ' + result.stage + ' ' + result.stdout.toString());
                entries.push([id, width, 'OK'].join('\t'));
            }
        }
        save('cases.tsv', Buffer.from(entries.join('\n') + '\n'));
        return finish();
    }
    return { directory, compile, finish, rebuildInputs };
}

module.exports = { createPipeline };
if (require.main === module) {
    const [compiler, scratch] = process.argv.slice(2);
    const pipeline = createPipeline(compiler, scratch);
    console.log(pipeline.directory);
    pipeline.rebuildInputs();
}
