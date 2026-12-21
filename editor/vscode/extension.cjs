'use strict';

const path = require('node:path');
const vscode = require('vscode');
const { Rpc } = require('./rpc.cjs');
const { compilerFile, localSource, nativeCommand, settings } = require('./native.cjs');

const selector = { language: 'syle', scheme: 'file' };
const maxSourceBytes = 2 * 1024 * 1024;
const legend = new vscode.SemanticTokensLegend([
  'keyword', 'operator', 'number', 'string', 'variable', 'function',
  'type', 'namespace', 'parameter', 'property', 'macro'
], []);
let current;

function range(value) {
  return new vscode.Range(value.start.line, value.start.character, value.end.line, value.end.character);
}

function sourceUri(value) {
  const uri = vscode.Uri.parse(value, true);
  return localSource(uri) ? uri : undefined;
}

function location(value) {
  const uri = sourceUri(value.uri);
  return uri ? new vscode.Location(uri, range(value.range)) : undefined;
}

function definition(value) {
  if (!value.targetUri) return location(value);
  const targetUri = sourceUri(value.targetUri);
  if (!targetUri) return undefined;
  return {
    targetUri,
    targetRange: range(value.targetRange),
    targetSelectionRange: range(value.targetSelectionRange),
    originSelectionRange: value.originSelectionRange && range(value.originSelectionRange)
  };
}

function symbol(value) {
  const result = new vscode.DocumentSymbol(
    value.name, value.detail ?? '', value.kind - 1, range(value.range), range(value.selectionRange)
  );
  result.children = value.children?.map(symbol) ?? [];
  return result;
}

function diagnostic(value) {
  const result = new vscode.Diagnostic(range(value.range), value.message, (value.severity ?? 1) - 1);
  result.code = value.code;
  result.source = value.source ?? 'Syle';
  result.relatedInformation = value.relatedInformation?.flatMap((related) => {
    const target = location(related.location);
    return target ? [new vscode.DiagnosticRelatedInformation(target, related.message)] : [];
  });
  return result;
}

function isSource(document) {
  return document.languageId === 'syle' && localSource(document.uri);
}

function identifier(document) {
  return { uri: document.uri.toString() };
}

function snapshotText(document) {
  // If trimming is necessary, the prefix still exceeds the source limit.
  // The server can reject it without overflowing its JSON-RPC frame.
  return document.getText().slice(0, maxSourceBytes + 1);
}

function syncOpen(session, document) {
  if (!session.ready || !isSource(document)) return;
  const info = identifier(document);
  if (session.open.has(info.uri)) return;
  session.open.add(info.uri);
  session.rpc.notify('textDocument/didOpen', {
    textDocument: { ...info, languageId: 'syle', version: document.version, text: snapshotText(document) }
  });
}

async function stop() {
  const previous = current;
  current = undefined;
  await previous?.rpc?.stop().catch(() => {});
}

function activate(context) {
  if (vscode.workspace.isTrusted) activateTrusted(context);
  else context.subscriptions.push(vscode.workspace.onDidGrantWorkspaceTrust(() => activateTrusted(context)));
}

function activateTrusted(context) {
  const output = vscode.window.createOutputChannel('Syle');
  const diagnostics = vscode.languages.createDiagnosticCollection('syle');
  const watcher = vscode.workspace.createFileSystemWatcher('**/*.syl');
  const refreshTokens = new vscode.EventEmitter();
  let starting;
  context.subscriptions.push(output, diagnostics, watcher, refreshTokens);

  function report(error) {
    output.appendLine('Syle language server: ' + error.message);
  }

  function configure(session, { edition, target }) {
    if (!session.ready || (edition === session.edition && target === session.target)) return;
    session.edition = edition;
    session.target = target;
    diagnostics.clear();
    session.rpc.notify('workspace/didChangeConfiguration', { settings: { edition, target } });
    refreshTokens.fire();
  }

  async function connect() {
    const options = settings();
    if (current?.compilerPath === options.compilerPath) {
      configure(current, options);
      return;
    }
    diagnostics.clear();
    void stop();
    if (!vscode.workspace.isTrusted || !options.compilerPath) return;
    const session = { ...options, open: new Set() };
    current = session;
    try {
      const compilerPath = await compilerFile(options.compilerPath);
      if (current !== session || !vscode.workspace.isTrusted) return;
      const server = context.asAbsolutePath('server.cjs');
      const rpc = new Rpc(server, path.dirname(server), (message) => {
        if (current !== session) return;
        if (message.method === 'window/logMessage') {
          output.appendLine('Syle language server: ' + message.params.message);
          return;
        }
        if (message.method !== 'textDocument/publishDiagnostics') return;
        const { uri, version, diagnostics: values } = message.params;
        const target = sourceUri(uri);
        if (!target) return;
        const document = vscode.workspace.textDocuments.find((item) => item.uri.toString() === target.toString());
        if (document ? session.open.has(document.uri.toString()) && version === document.version : version === undefined) {
          if (values.length) diagnostics.set(document?.uri ?? target, values.map(diagnostic));
          else diagnostics.delete(document?.uri ?? target);
        }
      }, (error) => {
        if (current !== session) return;
        current = undefined;
        diagnostics.clear();
        report(error);
      }, (data) => output.append(data));
      session.rpc = rpc;
      const result = await rpc.request('initialize', {
        processId: process.pid,
        rootUri: null,
        capabilities: {
          general: { positionEncodings: ['utf-16'] },
          textDocument: {
            publishDiagnostics: { relatedInformation: true, versionSupport: true },
            definition: { linkSupport: true },
            documentSymbol: { hierarchicalDocumentSymbolSupport: true },
            semanticTokens: {
              tokenTypes: legend.tokenTypes,
              tokenModifiers: legend.tokenModifiers,
              formats: ['relative'],
              requests: { full: true }
            }
          }
        },
        initializationOptions: { ...options, compilerPath }
      });
      if (current !== session || !result) return;
      if (result.capabilities.positionEncoding && result.capabilities.positionEncoding !== 'utf-16') {
        throw new Error('The server selected an unsupported position encoding.');
      }
      rpc.notify('initialized', {});
      session.ready = true;
      configure(session, settings());
      for (const document of vscode.workspace.textDocuments) syncOpen(session, document);
      refreshTokens.fire();
    } catch (error) {
      if (current !== session) return;
      report(error);
      void stop();
    }
  }

  function reconnect() {
    starting = connect();
  }

  async function query(method, document, token, extra) {
    await starting;
    const session = current;
    if (!session?.ready || !isSource(document)) return undefined;
    const version = document.version;
    const { edition, target } = settings();
    syncOpen(session, document);
    try {
      const result = await session.rpc.request(method, { textDocument: identifier(document), ...extra }, token);
      const latest = settings();
      if (current === session && document.version === version && !document.isClosed
          && latest.edition === edition && latest.target === target && !token.isCancellationRequested) return result;
    } catch (error) {
      if (current === session) report(error);
    }
    return undefined;
  }

  function watched(uri, type) {
    if (localSource(uri) && current?.ready) {
      current.rpc.notify('workspace/didChangeWatchedFiles', { changes: [{ uri: uri.toString(), type }] });
      refreshTokens.fire();
    }
  }

  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('syle')) reconnect();
    }),
    vscode.workspace.onDidOpenTextDocument((document) => {
      if (current) syncOpen(current, document);
    }),
    vscode.workspace.onDidChangeTextDocument(({ document, contentChanges }) => {
      const session = current;
      if (!session?.ready || !isSource(document) || contentChanges.length === 0) return;
      const textDocument = identifier(document);
      if (!session.open.has(textDocument.uri)) syncOpen(session, document);
      else session.rpc.notify('textDocument/didChange', {
        textDocument: { ...textDocument, version: document.version },
        contentChanges: [{ text: snapshotText(document) }]
      });
      if (session.edition === 'evolution') refreshTokens.fire();
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (current?.ready && isSource(document)) {
        current.rpc.notify('textDocument/didSave', { textDocument: identifier(document) });
      }
    }),
    vscode.workspace.onDidCloseTextDocument((document) => {
      const textDocument = identifier(document);
      if (current?.open.delete(textDocument.uri)) {
        current.rpc.notify('textDocument/didClose', { textDocument });
        diagnostics.delete(document.uri);
        if (current.edition === 'evolution') refreshTokens.fire();
      }
    }),
    watcher.onDidCreate((uri) => watched(uri, 1)),
    watcher.onDidChange((uri) => watched(uri, 2)),
    watcher.onDidDelete((uri) => watched(uri, 3)),
    vscode.languages.registerDefinitionProvider(selector, {
      async provideDefinition(document, position, token) {
        const result = await query('textDocument/definition', document, token, {
          position: { line: position.line, character: position.character }
        });
        if (Array.isArray(result)) return result.map(definition).filter(Boolean);
        return result ? definition(result) : undefined;
      }
    }),
    vscode.languages.registerDocumentSymbolProvider(selector, {
      async provideDocumentSymbols(document, token) {
        return (await query('textDocument/documentSymbol', document, token))?.map(symbol);
      }
    }),
    vscode.languages.registerDocumentFormattingEditProvider(selector, {
      async provideDocumentFormattingEdits(document, options, token) {
        const result = await query('textDocument/formatting', document, token, {
          options: { tabSize: options.tabSize, insertSpaces: options.insertSpaces }
        });
        return result?.map((edit) => vscode.TextEdit.replace(range(edit.range), edit.newText));
      }
    }),
    vscode.languages.registerDocumentSemanticTokensProvider(selector, {
      onDidChangeSemanticTokens: refreshTokens.event,
      async provideDocumentSemanticTokens(document, token) {
        const result = await query('textDocument/semanticTokens/full', document, token);
        return result ? new vscode.SemanticTokens(Uint32Array.from(result.data), result.resultId) : undefined;
      }
    }, legend),
    vscode.commands.registerCommand('syle.check', () => nativeCommand('check', output)),
    vscode.commands.registerCommand('syle.build', () => nativeCommand('build', output))
  );
  reconnect();
}

module.exports = { activate, deactivate: stop };
