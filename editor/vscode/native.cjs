'use strict';

const { execFile } = require('node:child_process');
const { lstat, stat } = require('node:fs/promises');
const path = require('node:path');
const { promisify } = require('node:util');
const vscode = require('vscode');

const execute = promisify(execFile);
const deviceName = /^(?:con|prn|aux|nul|conin\$|conout\$|com[0-9¹²³]|lpt[0-9¹²³])(?:\.|$)/i;

function isLocalPath(file, extension) {
  if (process.platform !== 'win32' || typeof file !== 'string' || !/^[A-Za-z]:[\\/]/.test(file)
      || path.extname(file).toLowerCase() !== extension) return false;
  return file.slice(3).split(/[\\/]/).every((component) =>
    component && !/[<>:"|?*\u0000-\u001f]/.test(component) && !/[. ]$/.test(component)
    && !deviceName.test(component));
}

function localSource(uri) {
  return uri?.scheme === 'file' && !uri.authority && isLocalPath(uri.fsPath, '.syl');
}

function settings() {
  const config = vscode.workspace.getConfiguration('syle');
  return {
    // Read the user value explicitly as a second guard against workspace settings.
    compilerPath: config.inspect('compilerPath')?.globalValue ?? '',
    edition: config.get('edition') === 'evolution' ? 'evolution' : 'genesis',
    target: config.get('target') === 'p32' ? 'p32' : 'p64'
  };
}

async function compilerFile(file) {
  if (!isLocalPath(file, '.exe') || !(await stat(file).catch(() => undefined))?.isFile()) {
    throw new Error('Set Syle: Compiler Path in User Settings to an absolute local path to your trusted syle.exe.');
  }
  return file;
}

async function newOutput(source) {
  const destination = await vscode.window.showSaveDialog({
    defaultUri: vscode.Uri.file(source.fsPath.replace(/\.syl$/i, '.exe')),
    filters: { 'Windows executable': ['exe'] },
    saveLabel: 'Build New Executable'
  });
  if (!destination) return undefined;
  if (destination.scheme !== 'file' || destination.authority || !isLocalPath(destination.fsPath, '.exe')) {
    throw new Error('Choose a new local .exe output path.');
  }
  try {
    await lstat(destination.fsPath);
  } catch (error) {
    if (error.code === 'ENOENT') return destination.fsPath;
    throw error;
  }
  throw new Error('That output path exists. Choose a new .exe path.');
}

function contains(parent, file) {
  const relative = path.relative(parent, file);
  return relative === '' || (!path.isAbsolute(relative) && relative !== '..' && !relative.startsWith('..' + path.sep));
}

async function saveSources(source, edition) {
  const root = path.dirname(source.uri.fsPath);
  const dirty = vscode.workspace.textDocuments.filter((document) => document.isDirty && (
    document === source
    || (edition === 'evolution' && localSource(document.uri) && contains(root, document.uri.fsPath))
  ));
  if (dirty.length === 0) return true;
  const choice = await vscode.window.showWarningMessage(
    'Save ' + (dirty.length === 1 ? 'the modified Syle file' : dirty.length + ' modified Syle files') + ' before invoking the compiler?',
    { modal: true },
    'Save'
  );
  if (choice !== 'Save') return false;
  for (const document of dirty) {
    if (!await document.save()) return false;
  }
  return true;
}

async function nativeCommand(command, output) {
  if (!vscode.workspace.isTrusted) return false;
  try {
    const options = settings();
    const compiler = await compilerFile(options.compilerPath);
    let source = vscode.window.activeTextEditor?.document;
    if (source?.languageId === 'syle' && source.isUntitled) {
      const choice = await vscode.window.showWarningMessage(
        'Save this Syle source to a local .syl file before invoking the compiler?',
        { modal: true },
        'Save Source'
      );
      if (choice !== 'Save Source') return false;
      await vscode.commands.executeCommand('workbench.action.files.save');
      source = vscode.window.activeTextEditor?.document;
    }
    if (!source || !localSource(source.uri)) throw new Error('Open a saved local .syl file.');
    const argv = [command, '--edition', options.edition, source.uri.fsPath, '--target', options.target];
    let destination;
    if (command === 'build') {
      if (options.target !== 'p64') throw new Error('Native builds require the P64 target.');
      destination = await newOutput(source.uri);
      if (!destination) return false;
      argv.push('-o', destination);
    }
    if (!await saveSources(source, options.edition) || !vscode.workspace.isTrusted) return false;
    const label = command === 'check' ? 'Syle check' : 'Syle build';
    output.appendLine(label + ' (' + options.edition + ', ' + options.target + '): ' + source.uri.fsPath);
    const result = await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Window, title: label },
      () => execute(compiler, argv, {
        cwd: path.dirname(compiler),
        timeout: 60000,
        maxBuffer: 1024 * 1024,
        windowsHide: true
      })
    );
    if (result.stdout) output.append(result.stdout);
    if (result.stderr) output.append(result.stderr);
    output.appendLine(destination ? 'Built ' + destination : 'Syle check passed.');
    if (destination) void vscode.window.showInformationMessage('Built ' + destination);
    else void vscode.window.showInformationMessage('Syle check passed.');
    return true;
  } catch (error) {
    const detail = error.stderr?.trim() || error.stdout?.trim() || error.message;
    output.appendLine(detail);
    void vscode.window.showErrorMessage('Syle: ' + detail.split(/\r?\n/, 1)[0]);
    return false;
  }
}

module.exports = { compilerFile, localSource, nativeCommand, settings };
