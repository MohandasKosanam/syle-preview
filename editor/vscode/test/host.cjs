'use strict';

const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs/promises');
const { setTimeout: delay } = require('node:timers/promises');
const vscode = require('vscode');

const genesis = 'Let x be 1 Yield x';
const unicode = 'Display "😀" Yield missing';
const exported = 'Export Function inc(x:Int) returns Int Return x End function\n';
const imported = 'Import "lib.syl" as lib\nYield lib::inc(42)\n';
const vocabulary = [
  'Define expression square version 1 "the square of {value}" using squareValue(value) End expression',
  'Use expression square version 1',
  'Function squareValue(value: Int) returns Int Return value * value End function',
  'Let operand be 3 Yield the square of operand'
].join('\n');

async function eventually(label, check) {
  const timeout = Date.now() + 15000;
  let value;
  do {
    value = await check();
    if (value) return value;
    await delay(100);
  } while (Date.now() < timeout);
  assert.fail('Timed out waiting for ' + label);
}

function definitions(document, fragment, from = 0) {
  const offset = document.getText().indexOf(fragment, from);
  assert.ok(offset >= 0, fragment);
  return vscode.commands.executeCommand(
    'vscode.executeDefinitionProvider', document.uri, document.positionAt(offset)
  );
}

function diagnostics(document) {
  return vscode.languages.getDiagnostics(document.uri).filter(({ source }) => source?.toLowerCase() === 'syle');
}

async function visibleSource(workspace, name, text) {
  const file = path.join(workspace, name);
  await fs.writeFile(file, text, { flag: 'wx' });
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(file));
  assert.equal(doc.languageId, 'syle');
  return vscode.window.showTextDocument(doc);
}

async function replace(editor, text) {
  assert.ok(await editor.edit((edit) => edit.replace(
    new vscode.Range(new vscode.Position(0, 0), editor.document.positionAt(editor.document.getText().length)), text
  )));
}

function selection(target) {
  return target.targetSelectionRange ?? target.range;
}

function targetUri(target) {
  return target.targetUri ?? target.uri;
}

async function testHost() {
  assert.ok(vscode.workspace.isTrusted, 'The local extension-test workspace must be trusted.');
  const extension = vscode.extensions.getExtension('syle-preview.syle');
  assert.ok(extension, 'VS Code loaded the source extension.');
  const compiler = process.env.SYLE_EDITOR_TEST_COMPILER;
  assert.ok(compiler);
  const config = vscode.workspace.getConfiguration('syle');
  assert.equal(config.inspect('compilerPath').globalValue, compiler);
  const workspace = process.env.SYLE_EDITOR_TEST_WORKSPACE;
  const editor = await visibleSource(workspace, 'main.syl', genesis);
  await extension.activate();
  const { document } = editor;

  const genesisDefinition = await eventually('Genesis definition', async () => {
    const result = await definitions(document, 'x', genesis.indexOf('Yield'));
    return result.length && result[0];
  });
  assert.equal(selection(genesisDefinition).start.character, genesis.indexOf('x'));

  const tokens = await vscode.commands.executeCommand('vscode.provideDocumentSemanticTokens', document.uri);
  assert.ok(tokens?.data?.length, 'VS Code requested compiler semantic tokens.');
  const formatting = await vscode.commands.executeCommand(
    'vscode.executeFormatDocumentProvider', document.uri, { tabSize: 2, insertSpaces: false }
  );
  const formatted = [...formatting].sort((left, right) => right.range.start.compareTo(left.range.start))
    .reduce((text, edit) => text.slice(0, document.offsetAt(edit.range.start))
      + edit.newText + text.slice(document.offsetAt(edit.range.end)), genesis);
  assert.equal(formatted.replace(/\r\n/g, '\n'), 'Let x be 1\nYield x\n');

  await config.update('edition', 'evolution', vscode.ConfigurationTarget.Global);
  await replace(editor, unicode);
  const problem = await eventually('UTF-16 Evolution diagnostic', () => diagnostics(document).find(({ code }) => code === 'G001'));
  assert.equal(problem.range.start.character, 19);
  assert.equal(problem.range.end.character, 26);
  await config.update('target', 'p64', vscode.ConfigurationTarget.Global);
  await delay(100);
  assert.equal(diagnostics(document).find(({ code }) => code === 'G001')?.range.start.character, 19);
  const scope = 'If true then inner=1 End if Yield inner';
  await replace(editor, scope);
  await eventually('out-of-scope diagnostic', () => diagnostics(document).find(({ code, range }) =>
    code === 'G001' && range.start.character === scope.lastIndexOf('inner')));
  assert.deepEqual(await definitions(document, 'inner', scope.indexOf('Yield')), []);

  await replace(editor, vocabulary);
  const vocabularyDefinition = await eventually('vocabulary definition', async () => {
    const result = await definitions(document, 'square of', vocabulary.indexOf('Yield'));
    return result.length && result[0];
  });
  assert.equal(selection(vocabularyDefinition).start.line, 0);
  assert.equal(document.getText(selection(vocabularyDefinition)), 'square');
  const operand = (await definitions(document, 'operand', vocabulary.indexOf('Yield')))[0];
  assert.ok(operand, 'The template argument resolves lexically.');
  assert.equal(selection(operand).start.line, 3);
  assert.equal(selection(operand).start.character, 'Let '.length);
  const symbols = await vscode.commands.executeCommand('vscode.executeDocumentSymbolProvider', document.uri);
  assert.ok(symbols.some(({ name }) => name === 'squareValue'));

  const libraryPath = path.join(workspace, 'lib.syl');
  await fs.writeFile(libraryPath, exported, { flag: 'wx' });
  await replace(editor, imported);
  const external = await eventually('imported function definition', async () => {
    const result = await definitions(document, 'inc');
    return result.length && result[0];
  });
  assert.equal(targetUri(external).toString(), vscode.Uri.file(libraryPath).toString());
  assert.equal(selection(external).start.character, exported.indexOf('inc'));
  const importPath = (await definitions(document, 'lib.syl'))[0];
  assert.ok(importPath);
  assert.equal(targetUri(importPath).toString(), vscode.Uri.file(libraryPath).toString());
  const alias = (await definitions(document, 'lib::'))[0];
  assert.ok(alias);
  assert.equal(selection(alias).start.character, imported.indexOf('lib\n'));
  await eventually('clear diagnostics for the imported call', () => diagnostics(document).length === 0);

  const library = await vscode.workspace.openTextDocument(vscode.Uri.file(libraryPath));
  const libraryEditor = await vscode.window.showTextDocument(library);
  await replace(libraryEditor, exported.replace('Export ', ''));
  const privateCall = await eventually('private function diagnostic after a dependency edit', () =>
    diagnostics(document).find(({ code, relatedInformation }) => code === 'G001' && relatedInformation?.length));
  assert.equal(privateCall.relatedInformation[0].location.uri.toString(), vscode.Uri.file(libraryPath).toString());
  assert.deepEqual(await definitions(document, 'inc'), []);

  await replace(libraryEditor, exported);
  await library.save();
  await vscode.window.showTextDocument(document);
  assert.ok(await document.save());
  await eventually('restored imported definition after saving', async () => (await definitions(document, 'inc')).length);
  assert.equal(await vscode.commands.executeCommand('syle.check'), true);
  await config.update('target', 'p32', vscode.ConfigurationTarget.Global);
  assert.equal(await vscode.commands.executeCommand('syle.build'), false);
  await config.update('target', 'p64', vscode.ConfigurationTarget.Global);

  const destination = path.join(workspace, 'program.exe');
  const chooseOutput = vscode.window.showSaveDialog;
  try {
    // Supply the selection that would normally come from the native file picker.
    vscode.window.showSaveDialog = async () => vscode.Uri.file(destination);
    assert.equal(await vscode.commands.executeCommand('syle.build'), true);
    const image = await fs.readFile(destination);
    assert.equal(image.toString('ascii', 0, 2), 'MZ');
    assert.equal(await vscode.commands.executeCommand('syle.build'), false);
    assert.deepEqual(await fs.readFile(destination), image);
  } finally {
    vscode.window.showSaveDialog = chooseOutput;
  }
}

async function run() {
  const report = process.env.SYLE_EDITOR_TEST_REPORT;
  try {
    if (process.env.SYLE_EDITOR_TEST_RESTRICTED === '1') {
      assert.equal(vscode.workspace.isTrusted, false);
      const workspace = process.env.SYLE_EDITOR_TEST_WORKSPACE;
      const editor = await visibleSource(workspace, 'restricted.syl', genesis);
      assert.deepEqual(await definitions(editor.document, 'x', genesis.indexOf('Yield')), []);
      await assert.rejects(() => vscode.commands.executeCommand('syle.check'), /not found/i);
    } else {
      await testHost();
    }
    await fs.writeFile(report, 'Syle VS Code extension-host checks passed.\n');
  } catch (error) {
    await fs.writeFile(report, error.stack + '\n');
    throw error;
  }
}

module.exports = { run };
