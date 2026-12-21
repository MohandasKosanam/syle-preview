'use strict';

const { spawn } = require('node:child_process');
const path = require('node:path');
const { fileURLToPath, pathToFileURL } = require('node:url');

const SOURCE_LIMIT = 2 * 1024 * 1024;
const SNAPSHOT_LIMIT = 8 * 1024 * 1024;
const OVERLAY_LIMIT = 32;
const PATH_LIMIT = 1024;
const MESSAGE_LIMIT = 16 * 1024 * 1024;
const RESULT_LIMIT = 32 * 1024 * 1024;
const OPEN_LIMIT = 64;
const REQUEST_LIMIT = 32;
const COMPILER_LIMIT = 2;
const COMPILER_TIMEOUT = 15000;
const tokenTypes = ['keyword', 'operator', 'number', 'string', 'variable', 'function',
    'type', 'namespace', 'parameter', 'property', 'macro'];
const windows = process.platform === 'win32';
const devices = /^(?:con|prn|aux|nul|com[0-9¹²³]|lpt[0-9¹²³])(?:\.|$)/i;
const fatalUtf8 = new TextDecoder('utf-8', { fatal: true });

function isLocalPath(value) {
    if (typeof value !== 'string' || !path.isAbsolute(value) || /[\x00-\x1f]/.test(value)) return false;
    if (!windows) return !value.startsWith('//');
    if (!/^[A-Za-z]:[\\/]/.test(value)) return false;
    const components = value.slice(3).split(/[\\/]/);
    return components.every(component => !/[<>:"|?*]/.test(component) &&
        !/[. ]$/.test(component) && !devices.test(component));
}

function normalizeSourcePath(filename) {
    const normalized = path.normalize(filename);
    return windows ? normalized[0].toUpperCase() + normalized.slice(1) : normalized;
}

function localDocumentPath(uri) {
    if (typeof uri !== 'string' || !/^file:\/\/(?:localhost)?\//i.test(uri) || /[?#\\]/.test(uri)) {
        return null;
    }
    try {
        const filename = fileURLToPath(uri);
        return isLocalPath(filename) && /\.syl$/i.test(filename) ? normalizeSourcePath(filename) : null;
    } catch {
        return null;
    }
}

function withinDirectory(entry, candidate) {
    const dir = path.dirname(entry);
    const prefix = dir.endsWith(path.sep) ? dir : dir + path.sep;
    return candidate !== entry && candidate.startsWith(prefix);
}

function overlayPath(entry, candidate) {
    if (!withinDirectory(entry, candidate)) return null;
    const relative = path.relative(path.dirname(entry), candidate).split(path.sep).join('/');
    if (!relative.endsWith('.syl') || Buffer.byteLength(relative) > PATH_LIMIT) return null;
    const components = relative.split('/');
    if (components.some(component => component.length > 255)) return null;
    components[components.length - 1] = components.at(-1).slice(0, -4);
    if (components.some(component => !/^[A-Za-z0-9_-]+$/.test(component) || devices.test(component))) return null;
    return relative;
}

function frameSnapshot(entry, documents, edition) {
    let size = entry.bytes;
    const overlays = [];
    if (edition === 'evolution') {
        for (const document of documents.values()) {
            const relative = overlayPath(entry.filename, document.filename);
            if (!relative) continue;
            size += document.bytes;
            overlays.push({ relative, document });
        }
    }
    if (size > SNAPSHOT_LIMIT || overlays.length > OVERLAY_LIMIT) {
        throw new Error('The edited Syle project exceeds the editor snapshot limits.');
    }
    const invalid = entry.error ?? overlays.find(({ document }) => document.error)?.document.error;
    if (invalid) throw new Error(invalid);
    const buffers = [];
    function integer(value) {
        const buffer = Buffer.allocUnsafe(4);
        buffer.writeUInt32LE(value);
        buffers.push(buffer);
    }
    function string(value) {
        const buffer = Buffer.from(value, 'utf8');
        integer(buffer.length);
        buffers.push(buffer);
    }
    string(entry.text);
    integer(overlays.length);
    overlays.sort((left, right) => {
        if (left.relative < right.relative) return -1;
        if (left.relative > right.relative) return 1;
        return 0;
    });
    for (const { relative, document } of overlays) {
        string(relative);
        string(document.text);
    }
    return Buffer.concat(buffers);
}

function readMessages(input, receive, fail) {
    const separator = Buffer.from('\r\n\r\n');
    const header = Buffer.allocUnsafe(8192);
    let headerLength = 0;
    let body;
    let filled = 0;
    input.on('data', function (chunk) {
        try {
            let offset = 0;
            while (offset < chunk.length) {
                if (body) {
                    const copied = chunk.copy(body, filled, offset, offset + body.length - filled);
                    offset += copied;
                    filled += copied;
                    if (filled === body.length) {
                        const payload = body;
                        body = undefined;
                        filled = 0;
                        let message;
                        try {
                            message = JSON.parse(fatalUtf8.decode(payload));
                        } catch {
                            receive(undefined);
                            continue;
                        }
                        receive(message);
                    }
                    continue;
                }
                header[headerLength++] = chunk[offset++];
                if (headerLength >= separator.length &&
                    header.subarray(headerLength - separator.length, headerLength).equals(separator)) {
                    const lines = header.toString('ascii', 0, headerLength - separator.length).split('\r\n');
                    const lengths = lines.filter(line => /^content-length\s*:/i.test(line));
                    const match = lengths[0]?.match(/^content-length:[ \t]*(\d+)[ \t]*$/i);
                    const length = Number(match?.[1]);
                    if (lengths.length !== 1 || !Number.isSafeInteger(length) || length < 1 || length > MESSAGE_LIMIT) {
                        throw new Error('Invalid Content-Length');
                    }
                    body = Buffer.allocUnsafe(length);
                    headerLength = 0;
                } else if (headerLength === header.length) {
                    throw new Error('Header too large');
                }
            }
        } catch {
            fail();
        }
    });
    input.on('error', fail);
}

function invokeCompiler(spawnCompiler, compilerPath, args, frame, signal) {
    return new Promise((resolve, reject) => {
        const child = spawnCompiler(compilerPath, args, {
            shell: false,
            windowsHide: true,
            stdio: ['pipe', 'pipe', 'ignore'],
        });
        const chunks = [];
        let size = 0;
        let failure;
        function stop(error) {
            failure ??= error;
            child.kill();
        }
        const abort = () => stop(new Error('Syle editor analysis was canceled.'));
        const timer = setTimeout(() => stop(new Error('Syle editor analysis timed out.')), COMPILER_TIMEOUT);
        signal.addEventListener('abort', abort, { once: true });
        child.stdout.on('data', chunk => {
            if (failure) return;
            size += chunk.length;
            if (size > RESULT_LIMIT) {
                stop(new Error('The Syle editor result exceeds the response limit.'));
                return;
            }
            chunks.push(chunk);
        });
        child.stdin.on('error', () => {});
        child.once('error', error => {
            failure ??= error;
        });
        child.once('close', code => {
            clearTimeout(timer);
            signal.removeEventListener('abort', abort);
            if (failure || code !== 0) {
                reject(failure ?? new Error(`The Syle editor command exited with status ${code}.`));
                return;
            }
            try {
                const result = JSON.parse(fatalUtf8.decode(Buffer.concat(chunks, size)));
                if (!result || !Array.isArray(result.definitions) || !Array.isArray(result.symbols) ||
                    !Array.isArray(result.tokens) || !(result.formatted === null || typeof result.formatted === 'string')) {
                    throw new Error();
                }
                resolve(result);
            } catch {
                reject(new Error('The Syle editor command returned an invalid result.'));
            }
        });
        child.stdin.end(frame);
    });
}

function position(pair) {
    return { line: pair[0], character: pair[1] };
}

function range(start, end) {
    return { start: position(start), end: position(end) };
}

function comparePosition(left, right) {
    return left[0] - right[0] || left[1] - right[1];
}

function fullDocumentRange(text) {
    const lines = text.split(/\r\n|\r|\n/);
    return range([0, 0], [lines.length - 1, lines.at(-1).length]);
}

function semanticTokens(tokens) {
    const data = [];
    let previousLine = 0;
    let previousCharacter = 0;
    for (const { start, end, type } of [...tokens].sort((a, b) => comparePosition(a.start, b.start))) {
        const [line, character] = start;
        const length = end[1] - character;
        if (end[0] !== line || length <= 0 || type < 0 || type >= tokenTypes.length) continue;
        const deltaLine = line - previousLine;
        data.push(deltaLine, deltaLine === 0 ? character - previousCharacter : character, length, type, 0);
        previousLine = line;
        previousCharacter = character;
    }
    return { data };
}

function featureResult(method, params, entry, result, locationUri, documentSymbols) {
    switch (method) {
        case 'textDocument/definition': {
            const cursor = params.position;
            const point = [cursor.line, cursor.character];
            const definition = result.definitions.find(item =>
                comparePosition(item.start, point) <= 0 && comparePosition(point, item.end) < 0);
            const uri = definition && locationUri(definition.file);
            return uri ? { uri, range: range(definition.targetStart, definition.targetEnd) } : null;
        }
        case 'textDocument/documentSymbol':
            return result.symbols.map(({ name, kind, start, end }) => {
                const location = range(start, end);
                return documentSymbols ? { name, kind, range: location, selectionRange: location } :
                    { name, kind, location: { uri: entry.uri, range: location } };
            });
        case 'textDocument/semanticTokens/full':
            return semanticTokens(result.tokens);
        case 'textDocument/formatting':
            return result.formatted === null || result.formatted === entry.text ? [] :
                [{ range: fullDocumentRange(entry.text), newText: result.formatted }];
    }
}

const emptyFeatures = new Map([
    ['textDocument/definition', null],
    ['textDocument/documentSymbol', []],
    ['textDocument/semanticTokens/full', { data: [] }],
    ['textDocument/formatting', []],
]);

function validPosition(value) {
    return Number.isSafeInteger(value?.line) && value.line >= 0 &&
        Number.isSafeInteger(value.character) && value.character >= 0;
}

function serve({ input = process.stdin, output = process.stdout, onExit = process.exit,
    spawnCompiler = spawn } = {}) {
    let state = 'new';
    let compilerPath;
    let edition = 'genesis';
    let target = 'p64';
    let supportsRelated = false;
    let diagnosticVersions = false;
    let documentSymbols = false;
    let diagnosticTimer;
    const documents = new Map();
    const pending = new Map();
    const active = new Set();
    const dirty = new Set();
    const contributions = new Map();
    const published = new Map();

    function send(message) {
        if (state === 'exited') return;
        const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }), 'utf8');
        if (body.length > RESULT_LIMIT || output.writableLength > RESULT_LIMIT) {
            exit(1);
            return;
        }
        output.write(`Content-Length: ${body.length}\r\n\r\n`);
        output.write(body);
    }

    function reply(id, result) {
        send({ id, result });
    }

    function error(id, code, message) {
        send({ id, error: { code, message } });
    }

    function notify(method, params) {
        send({ method, params });
    }

    function locationUri(filename) {
        if (!isLocalPath(filename)) return null;
        const normalized = normalizeSourcePath(filename);
        return documents.get(normalized)?.uri ?? pathToFileURL(normalized).href;
    }

    function publish(uri) {
        const sameDocument = [...documents.values()].find(entry => entry.uri === uri);
        const distinct = new Map();
        for (const contribution of contributions.values()) {
            if (contribution.uri === uri) {
                distinct.set(JSON.stringify(contribution.diagnostic), contribution.diagnostic);
            }
        }
        const params = { uri, diagnostics: [...distinct.values()] };
        if (sameDocument && diagnosticVersions) params.version = sameDocument.version;
        const serialized = JSON.stringify(params);
        if (published.get(uri) === serialized || (!sameDocument && !distinct.size && !published.has(uri))) return;
        if (!sameDocument && !distinct.size) published.delete(uri);
        else published.set(uri, serialized);
        notify('textDocument/publishDiagnostics', params);
    }

    function recordDiagnostic(entry, result) {
        const value = result.diagnostic;
        const oldUri = contributions.get(entry.filename)?.uri;
        contributions.delete(entry.filename);
        let uri;
        if (value) {
            uri = locationUri(value.file);
            if (uri) {
                const diagnostic = {
                    severity: 1, code: value.code, source: 'syle', message: value.message,
                    range: range(value.start, value.end),
                };
                if (supportsRelated && Array.isArray(value.related) && value.related.length) {
                    diagnostic.relatedInformation = value.related.flatMap(item => {
                        const relatedUri = locationUri(item.file);
                        return relatedUri ? [{ location: { uri: relatedUri, range: range(item.start, item.end) },
                            message: item.message }] : [];
                    });
                }
                contributions.set(entry.filename, { uri, diagnostic });
            }
        }
        if (oldUri && oldUri !== uri) publish(oldUri);
        if (uri) publish(uri);
    }

    function finish(job, code, message) {
        job.canceled = true;
        job.controller?.abort();
        if (job.id === undefined) return;
        pending.delete(job.id);
        error(job.id, code, message);
    }

    function invalidate(filenames) {
        const affected = filename => !filenames || filenames.some(changed =>
            filename === changed || (edition === 'evolution' && overlayPath(filename, changed) !== null));
        for (const job of pending.values()) {
            if (affected(job.entry.filename)) finish(job, -32801, 'The Syle document changed.');
        }
        for (const job of active) {
            if (job.id === undefined && affected(job.entry.filename)) finish(job);
        }
        const cleared = new Set();
        for (const [filename, contribution] of contributions) {
            if (affected(filename)) {
                cleared.add(contribution.uri);
                contributions.delete(filename);
            }
        }
        for (const filename of documents.keys()) {
            if (affected(filename)) dirty.add(filename);
        }
        for (const uri of cleared) publish(uri);
        clearTimeout(diagnosticTimer);
        diagnosticTimer = setTimeout(() => {
            diagnosticTimer = undefined;
            pump();
        }, 60);
        pump();
    }

    async function run(job) {
        const { entry, method, params, id } = job;
        try {
            const frame = frameSnapshot(entry, documents, edition);
            const args = ['editor', entry.filename, '--edition', edition, '--target', target];
            if (method === 'textDocument/formatting') args.push('--format');
            job.controller = new AbortController();
            const result = await invokeCompiler(spawnCompiler, compilerPath, args, frame, job.controller.signal);
            if (job.canceled) return;
            if (id === undefined) recordDiagnostic(entry, result);
            else reply(id, featureResult(method, params, entry, result, locationUri, documentSymbols));
        } catch (cause) {
            if (job.canceled) return;
            if (id === undefined) notify('window/logMessage', { type: 2, message: cause.message });
            else error(id, -32603, cause.message);
        } finally {
            if (pending.get(id) === job) pending.delete(id);
            active.delete(job);
            pump();
        }
    }

    function pump() {
        if (state !== 'ready') return;
        while (active.size < COMPILER_LIMIT) {
            let job = [...pending.values()].find(candidate => !active.has(candidate));
            if (!job && !diagnosticTimer && dirty.size) {
                const filename = dirty.values().next().value;
                dirty.delete(filename);
                const entry = documents.get(filename);
                if (!entry) continue;
                job = { entry };
            }
            if (!job) return;
            active.add(job);
            void run(job);
        }
    }

    function setDocument(filename, uri, version, text) {
        const bytes = Buffer.byteLength(text);
        let error;
        if (bytes > SOURCE_LIMIT) error = 'The edited Syle project exceeds the editor snapshot limits.';
        else if (/[\uD800-\uDFFF]/u.test(text)) error = 'The edited Syle snapshot contains an unpaired UTF-16 surrogate.';
        documents.set(filename, { filename, uri, version, bytes, text: error ? null : text, error });
        invalidate([filename]);
    }

    function updateSettings(settings) {
        const nextEdition = ['genesis', 'evolution'].includes(settings?.edition) ? settings.edition : edition;
        const nextTarget = ['p32', 'p64'].includes(settings?.target) ? settings.target : target;
        if (nextEdition === edition && nextTarget === target) return;
        edition = nextEdition;
        target = nextTarget;
        if (state === 'ready') invalidate();
    }

    function stopJobs() {
        clearTimeout(diagnosticTimer);
        for (const job of pending.values()) finish(job, -32800, 'The Syle language server is shutting down.');
        for (const job of active) {
            if (job.id === undefined) finish(job);
        }
    }

    function exit(code) {
        if (state === 'exited') return;
        state = 'exited';
        stopJobs();
        input.pause();
        onExit(code);
    }

    function receive(message) {
        if (message === undefined) {
            error(null, -32700, 'Parse error.');
            return;
        }
        if (!message || message.jsonrpc !== '2.0' || typeof message.method !== 'string' ||
            (message.id !== undefined && typeof message.id !== 'string' && !Number.isSafeInteger(message.id))) {
            error(null, -32600, 'Invalid request.');
            return;
        }
        const { method, id, params } = message;
        if (id === undefined && method === 'exit') {
            exit(state === 'shutdown' ? 0 : 1);
            return;
        }
        if (state === 'new' && method === 'initialize' && id !== undefined) {
            const configuredPath = params?.initializationOptions?.compilerPath;
            if (!isLocalPath(configuredPath) || (windows && !/\.exe$/i.test(configuredPath))) {
                error(id, -32602, 'Specify an absolute path to a local Syle compiler executable.');
                return;
            }
            compilerPath = path.normalize(configuredPath);
            updateSettings(params.initializationOptions);
            const textCapabilities = params.capabilities?.textDocument;
            const diagnosticCapabilities = textCapabilities?.publishDiagnostics;
            supportsRelated = diagnosticCapabilities?.relatedInformation === true;
            diagnosticVersions = diagnosticCapabilities?.versionSupport === true;
            documentSymbols = textCapabilities?.documentSymbol?.hierarchicalDocumentSymbolSupport === true;
            state = 'ready';
            reply(id, {
                capabilities: {
                    positionEncoding: 'utf-16',
                    textDocumentSync: { openClose: true, change: 1, save: { includeText: false } },
                    definitionProvider: true,
                    documentSymbolProvider: true,
                    semanticTokensProvider: { legend: { tokenTypes, tokenModifiers: [] }, full: true },
                    documentFormattingProvider: true,
                },
                serverInfo: { name: 'Syle' },
            });
            return;
        }
        if (state !== 'ready') {
            if (id !== undefined) {
                if (state === 'new') error(id, -32002, 'Server not initialized.');
                else error(id, -32600, 'The Syle language server has shut down.');
            }
            return;
        }
        if (id !== undefined && method === 'shutdown') {
            state = 'shutdown';
            stopJobs();
            reply(id, null);
            return;
        }
        const item = params?.textDocument;
        const filename = localDocumentPath(item?.uri);
        const entry = documents.get(filename);
        if (id !== undefined) {
            if (!emptyFeatures.has(method)) {
                error(id, -32601, `Unknown request ${method}.`);
            } else if (!filename || (method === 'textDocument/definition' && !validPosition(params?.position))) {
                error(id, -32602, 'Expected a local Syle document and valid request parameters.');
            } else if (!entry) {
                reply(id, emptyFeatures.get(method));
            } else if (pending.size >= REQUEST_LIMIT || pending.has(id)) {
                error(id, -32603, 'The Syle language server request queue is full or already contains this ID.');
            } else {
                pending.set(id, { id, entry, method, params });
                pump();
            }
            return;
        }
        switch (method) {
            case '$/cancelRequest': {
                const job = pending.get(params?.id);
                if (job) finish(job, -32800, 'The request was canceled.');
                break;
            }
            case 'workspace/didChangeConfiguration':
                updateSettings(params?.settings);
                break;
            case 'workspace/didChangeWatchedFiles': {
                if (!Array.isArray(params?.changes)) break;
                const filenames = params.changes.map(change => localDocumentPath(change?.uri)).filter(Boolean);
                if (filenames.length) invalidate(filenames);
                break;
            }
            case 'textDocument/didOpen':
                if (filename && !entry && Number.isSafeInteger(item.version) && typeof item.text === 'string') {
                    if (documents.size >= OPEN_LIMIT) {
                        notify('window/logMessage', { type: 2, message: 'The Syle open document limit was reached.' });
                    } else {
                        setDocument(filename, item.uri, item.version, item.text);
                    }
                }
                break;
            case 'textDocument/didChange': {
                const changes = params?.contentChanges;
                if (entry?.uri === item?.uri && entry && Number.isSafeInteger(item.version) &&
                    item.version > entry.version && Array.isArray(changes) && changes.length &&
                    changes.every(change => typeof change?.text === 'string' && change.range === undefined)) {
                    setDocument(filename, item.uri, item.version, changes.at(-1).text);
                }
                break;
            }
            case 'textDocument/didSave':
                if (entry) invalidate([filename]);
                break;
            case 'textDocument/didClose':
                if (entry?.uri === item?.uri && entry) {
                    documents.delete(filename);
                    dirty.delete(filename);
                    invalidate([filename]);
                    publish(entry.uri);
                }
                break;
        }
    }

    readMessages(input, receive, () => exit(1));
    input.once('end', () => exit(state === 'shutdown' ? 0 : 1));
    output.on('error', () => exit(1));
}

if (require.main === module) serve();

module.exports = { serve };
