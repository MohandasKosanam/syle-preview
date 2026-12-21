'use strict';

const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { readFile } = require('node:fs/promises');
const path = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const { pathToFileURL } = require('node:url');

if (process.argv[2] === '--server') {
    require('./server.cjs').serve({
        spawnCompiler(compiler, args, options) {
            assert.equal(compiler, process.execPath);
            assert.equal(options.shell, false);
            return spawn(process.execPath, [__filename, '--compiler', ...args], options);
        },
    });
} else if (process.argv[2] === '--compiler') {
    fixtureCompiler();
} else {
    const { test } = require('node:test');
    const directory = path.join(path.parse(process.cwd()).root, 'syle transport fixture');
    const main = path.join(directory, 'main.syl');
    const imported = path.join(directory, 'lib', 'dep.syl');
    const other = path.join(directory, 'lib', 'helper.syl');
    const wrongCase = path.join(path.dirname(directory), 'Syle transport fixture', 'excluded.syl');
    const nonportable = path.join(directory, 'bad name.syl');
    const uri = filename => pathToFileURL(filename).href;

    test('framing and native results round-trip through LSP in UTF-16', async t => {
        const client = new Client(t);
        await initialize(client, { edition: 'evolution', target: 'p32' }, true);
        client.open(wrongCase, 'excluded');
        client.open(nonportable, 'excluded');
        client.open(imported, 'import unsaved');
        client.open(other, 'helper unsaved');
        client.open(main, 'ok😀 function\r\nsecond');

        client.send(2, 'textDocument/definition', {
            textDocument: { uri: uri(main) }, position: { line: 0, character: 5 },
        });
        client.send(3, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        client.send(4, 'textDocument/semanticTokens/full', { textDocument: { uri: uri(main) } });
        client.send(5, 'textDocument/formatting', { textDocument: { uri: uri(main) }, options: { tabSize: 4, insertSpaces: true } });
        assert.deepEqual((await client.response(2)).result, {
            uri: uri(imported), range: { start: { line: 2, character: 1 }, end: { line: 2, character: 4 } },
        });
        assert.deepEqual((await client.response(3)).result[0], {
            name: 'evolution/p32/import unsaved/helper unsaved', kind: 13,
            range: { start: { line: 0, character: 0 }, end: { line: 0, character: 2 } },
            selectionRange: { start: { line: 0, character: 0 }, end: { line: 0, character: 2 } },
        });
        assert.deepEqual((await client.response(4)).result, { data: [0, 0, 2, 4, 0, 0, 5, 8, 5, 0, 1, 1, 2, 0, 0] });
        assert.deepEqual((await client.response(5)).result, [{
            range: { start: { line: 0, character: 0 }, end: { line: 1, character: 6 } }, newText: 'ok😀 function\nsecond\n',
        }]);
        await client.shutdown();
    });

    test('configuration and edited dependencies invalidate prior requests and diagnostics', async t => {
        const client = new Client(t);
        await initialize(client, { edition: 'evolution', target: 'p64' });
        client.open(imported, 'import unsaved');
        client.open(other, 'helper unsaved');
        client.open(main, 'error');
        const first = await client.next(message => message.method === 'textDocument/publishDiagnostics' &&
            message.params.uri === uri(imported) && message.params.diagnostics.length > 0);
        assert.deepEqual(first.params, {
            uri: uri(imported), version: 1,
            diagnostics: [{ severity: 1, code: 'E123', source: 'syle', message: 'Private declaration',
                range: { start: { line: 0, character: 2 }, end: { line: 0, character: 5 } },
                relatedInformation: [{ location: { uri: uri(main), range: {
                    start: { line: 0, character: 0 }, end: { line: 0, character: 1 },
                } }, message: 'Imported here' }],
            }],
        });

        client.change(main, 2, 'slow');
        client.send(2, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        client.change(imported, 2, 'new unsaved');
        assert.equal((await client.response(2)).error.code, -32801);
        const cleared = await client.next(message => message.method === 'textDocument/publishDiagnostics' &&
            message.params.uri === uri(imported) && message.params.diagnostics.length === 0);
        assert.equal(cleared.params.version, 1);

        client.send(3, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        client.send(undefined, '$/cancelRequest', { id: 3 });
        assert.equal((await client.response(3)).error.code, -32800);
        client.send(4, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        client.send(undefined, 'workspace/didChangeConfiguration', {
            settings: { edition: 'genesis', target: 'p32', compilerPath: path.join(directory, 'other.exe') },
        });
        assert.equal((await client.response(4)).error.code, -32801);
        client.change(main, 3, 'ok');
        client.change(main, 2, 'ignored old version');
        client.send(5, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        assert.equal((await client.response(5)).result[0].name, 'genesis/p32/undefined/undefined');
        client.send(undefined, 'textDocument/didClose', { textDocument: { uri: uri(main) } });
        client.send(6, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        assert.deepEqual((await client.response(6)).result, []);
        assert.equal(client.messages.some(message => message.id === 2 || message.id === 3 || message.id === 4), false);
        await client.shutdown();
    });

    test('rejects nonlocal locations, relative executables and oversized snapshots', async t => {
        const client = new Client(t);
        client.send(91, 'initialize', { initializationOptions: { compilerPath: 'syle.exe' } });
        assert.equal((await client.response(91)).error.code, -32602);
        await initialize(client);
        const invalidUris = ['https://example.com/test.syl', 'file://example.com/share/test.syl', `${uri(main)}?other`];
        for (let index = 0; index < invalidUris.length; index++) {
            const id = index + 2;
            client.send(id, 'textDocument/documentSymbol', { textDocument: { uri: invalidUris[index] } });
            assert.equal((await client.response(id)).error.code, -32602);
        }
        client.open(main, 'a'.repeat(2 * 1024 * 1024 + 1));
        client.send(5, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        assert.match((await client.response(5)).error.message, /snapshot limits/);
        client.change(main, 2, 'unpaired \uD800');
        client.send(6, 'textDocument/documentSymbol', { textDocument: { uri: uri(main) } });
        assert.match((await client.response(6)).error.message, /unpaired UTF-16 surrogate/);
        await client.shutdown();
    });

    const compilerPath = process.env.SYLE_EDITOR_TEST_COMPILER;
    test('production Syle editor uses the open snapshot and real module loader', { skip: !compilerPath }, async t => {
        const modules = path.join(__dirname, '..', '..', 'examples', 'evolution', 'modules');
        const entry = path.join(modules, 'main.syl');
        const dependency = path.join(modules, 'calculations.syl');
        const editorDependencyUri = uri(dependency).replace(/^file:\/\/\/([A-Z]):/i,
            (_, drive) => `file:///${drive.toLowerCase()}%3A`);
        const [entryText, dependencyText] = await Promise.all([readFile(entry, 'utf8'), readFile(dependency, 'utf8')]);
        const client = new Client(t, true);
        await initialize(client, { compilerPath });
        const standalone = path.join(modules, 'editor-unsaved.syl');
        client.open(standalone, 'n=4\nYield n\n');
        client.send(2, 'textDocument/definition', {
            textDocument: { uri: uri(standalone) }, position: { line: 1, character: 6 },
        });
        assert.deepEqual((await client.response(2)).result, {
            uri: uri(standalone), range: { start: { line: 0, character: 0 }, end: { line: 0, character: 1 } },
        });
        client.send(3, 'textDocument/formatting', { textDocument: { uri: uri(standalone) } });
        assert.match((await client.response(3)).result[0].newText, /n\s+=\s+4/);
        client.send(undefined, 'textDocument/didClose', { textDocument: { uri: uri(standalone) } });

        client.send(undefined, 'workspace/didChangeConfiguration', { settings: { edition: 'evolution', target: 'p32' } });
        client.open(dependency, '\n' + dependencyText, editorDependencyUri);
        client.open(entry, entryText);
        const usage = entryText.split(/\r?\n/).findIndex(line => line.includes('::total'));
        client.send(4, 'textDocument/definition', {
            textDocument: { uri: uri(entry) }, position: { line: usage, character: 21 },
        });
        assert.deepEqual((await client.response(4)).result, {
            uri: editorDependencyUri, range: { start: { line: 1, character: 16 }, end: { line: 1, character: 21 } },
        });
        client.send(5, 'textDocument/documentSymbol', { textDocument: { uri: uri(entry) } });
        assert.ok((await client.response(5)).result.some(value => value.name === 'calculations' && value.kind === 3));
        client.send(6, 'textDocument/semanticTokens/full', { textDocument: { uri: uri(entry) } });
        const { data } = (await client.response(6)).result;
        assert.ok(data.some((value, index) => index % 5 === 3 && value === 5));

        client.change(dependency, 2, dependencyText.replace(/Sum of .* End sum/, 'missing'), editorDependencyUri);
        const diagnostic = await client.next(message => message.method === 'textDocument/publishDiagnostics' &&
            message.params.uri === editorDependencyUri && message.params.version === 2 && message.params.diagnostics.length);
        assert.match(diagnostic.params.diagnostics[0].message, /missing|name|binding/i);
        assert.equal(await readFile(dependency, 'utf8'), dependencyText);
        await client.shutdown();
    });
}

async function initialize(client, options, fragment) {
    await client.send(1, 'initialize', {
        capabilities: { textDocument: { publishDiagnostics: { versionSupport: true, relatedInformation: true },
            documentSymbol: { hierarchicalDocumentSymbolSupport: true } } },
        initializationOptions: { compilerPath: process.execPath, ...options },
    }, fragment);
    const { result } = await client.response(1);
    assert.equal(result.capabilities.positionEncoding, 'utf-16');
    assert.equal(result.capabilities.textDocumentSync.change, 1);
    assert.equal(result.capabilities.semanticTokensProvider.legend.tokenTypes[5], 'function');
    client.send(undefined, 'initialized', {});
}

function fixtureCompiler() {
    const [, , , command, filename, editionFlag, edition, targetFlag, target, formatFlag] = process.argv;
    assert.equal(command, 'editor');
    assert.ok(path.isAbsolute(filename));
    assert.equal(editionFlag, '--edition');
    assert.equal(targetFlag, '--target');
    const chunks = [];
    process.stdin.on('data', chunk => chunks.push(chunk));
    process.stdin.on('end', async () => {
        const frame = Buffer.concat(chunks);
        let offset = 0;
        function integer() {
            const number = frame.readUInt32LE(offset);
            offset += 4;
            return number;
        }
        function string() {
            const size = integer();
            const value = frame.toString('utf8', offset, offset + size);
            offset += size;
            return value;
        }
        const text = string();
        const count = integer();
        const overlays = new Map();
        for (let index = 0; index < count; index++) overlays.set(string(), string());
        assert.equal(offset, frame.length);
        if (text === 'slow') await delay(900);
        const imported = path.join(path.dirname(filename), 'lib', 'dep.syl');
        if (text.startsWith('ok') || text === 'error') {
            assert.deepEqual([...overlays.keys()], edition === 'evolution' ? ['lib/dep.syl', 'lib/helper.syl'] : []);
        }
        process.stdout.write(JSON.stringify({
            diagnostic: text === 'error' ? { file: imported, start: [0, 2], end: [0, 5], code: 'E123',
                message: 'Private declaration', related: [{ file: filename, start: [0, 0], end: [0, 1], message: 'Imported here' }],
            } : null,
            definitions: [{ start: [0, 5], end: [0, 13], file: imported, targetStart: [2, 1], targetEnd: [2, 4] }],
            symbols: [{ name: `${edition}/${target}/${overlays.get('lib/dep.syl')}/${overlays.get('lib/helper.syl')}`,
                kind: 13, start: [0, 0], end: [0, 2] }],
            tokens: [{ start: [1, 1], end: [1, 3], type: 0 }, { start: [0, 5], end: [0, 13], type: 5 },
                { start: [0, 0], end: [0, 2], type: 4 }],
            formatted: formatFlag === '--format' ? text.replace(/\r\n/g, '\n') + '\n' : null,
        }));
    });
}

function frame(message) {
    const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }), 'utf8');
    return Buffer.concat([Buffer.from(`Content-Length: ${body.length}\r\n\r\n`), body]);
}

class Client {
    constructor(t, actualCompiler = false) {
        this.messages = [];
        this.buffer = Buffer.alloc(0);
        const args = actualCompiler ? [path.join(__dirname, 'server.cjs')] : [__filename, '--server'];
        this.child = spawn(process.execPath, args, { windowsHide: true });
        this.closed = new Promise(resolve => this.child.once('close', (code, signal) => resolve({ code, signal })));
        t.after(() => this.child.kill());
        this.child.stdout.on('data', chunk => this.read(chunk));
        this.child.stderr.on('data', chunk => process.stderr.write(chunk));
    }

    read(chunk) {
        this.buffer = Buffer.concat([this.buffer, chunk]);
        while (this.buffer.length) {
            const end = this.buffer.indexOf('\r\n\r\n');
            if (end === -1) return;
            const length = Number(this.buffer.toString('ascii', 0, end).match(/^Content-Length: (\d+)$/)[1]);
            const start = end + 4;
            if (this.buffer.length < start + length) return;
            this.messages.push(JSON.parse(this.buffer.toString('utf8', start, start + length)));
            this.buffer = this.buffer.subarray(start + length);
        }
    }

    async send(id, method, params, fragment = false) {
        const buffer = frame({ id, method, params });
        if (fragment) {
            this.child.stdin.write(buffer.subarray(0, 9));
            await delay(30);
            this.child.stdin.write(buffer.subarray(9, 33));
            await delay(30);
            this.child.stdin.write(buffer.subarray(33));
        } else {
            this.child.stdin.write(buffer);
        }
    }

    open(filename, text, documentUri = pathToFileURL(filename).href) {
        this.send(undefined, 'textDocument/didOpen', { textDocument: {
            uri: documentUri, version: 1, languageId: 'syle', text,
        } });
    }

    change(filename, version, text, documentUri = pathToFileURL(filename).href) {
        this.send(undefined, 'textDocument/didChange', {
            textDocument: { uri: documentUri, version }, contentChanges: [{ text }],
        });
    }

    async next(predicate) {
        for (let attempt = 0; attempt < 350; attempt++) {
            const index = this.messages.findIndex(predicate);
            if (index !== -1) return this.messages.splice(index, 1)[0];
            await delay(10);
        }
        assert.fail(`No matching language server response: ${JSON.stringify(this.messages)}`);
    }

    response(id) {
        return this.next(message => message.id === id);
    }

    async shutdown() {
        this.send(99, 'shutdown', null);
        assert.equal((await this.response(99)).result, null);
        this.send(undefined, 'exit');
        assert.deepEqual(await this.closed, { code: 0, signal: null });
    }
}
