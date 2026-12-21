'use strict';

const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');

async function run() {
  const [code, compiler] = process.argv.slice(2);
  assert.ok(code && compiler && path.isAbsolute(code) && path.isAbsolute(compiler),
    'Usage: node editor/vscode/test/run.cjs <absolute Code.exe> <absolute syle.exe>');
  await fs.access(code);
  await fs.access(compiler);

  await launch(code, compiler, true);
  await launch(code, compiler, false);
}

async function launch(code, compiler, restricted) {
  const temporary = await fs.mkdtemp(path.join(os.tmpdir(), 'syle-vscode-'));
  const profile = path.join(temporary, 'profile');
  const workspace = path.join(temporary, 'workspace');
  const report = path.join(temporary, 'result.txt');
  await fs.mkdir(path.join(profile, 'User'), { recursive: true });
  await fs.mkdir(workspace);
  await fs.writeFile(path.join(profile, 'User', 'settings.json'), JSON.stringify({
    'syle.compilerPath': compiler
  }));

  const args = [
    '--user-data-dir=' + profile,
    '--extensions-dir=' + path.join(temporary, 'extensions'),
    '--disable-extensions',
    '--extensionDevelopmentPath=' + path.resolve(__dirname, '..'),
    '--extensionTestsPath=' + path.join(__dirname, 'host.cjs'),
    ...(restricted ? [workspace] : ['--new-window'])
  ];
  const log = await fs.open(path.join(temporary, 'code.log'), 'w');
  const child = spawn(code, args, {
    env: {
      ...process.env,
      SYLE_EDITOR_TEST_REPORT: report,
      SYLE_EDITOR_TEST_COMPILER: compiler,
      SYLE_EDITOR_TEST_WORKSPACE: workspace,
      SYLE_EDITOR_TEST_RESTRICTED: restricted ? '1' : '0'
    },
    stdio: ['ignore', log.fd, log.fd]
  });
  const status = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => {
      child.kill();
      reject(new Error('VS Code extension test timed out. Logs are under ' + temporary));
    }, 90000);
    child.once('error', (error) => {
      clearTimeout(timeout);
      reject(error);
    });
    child.once('close', (result) => {
      clearTimeout(timeout);
      resolve(result);
    });
  }).finally(() => log.close());
  const result = await fs.readFile(report, 'utf8').catch(() => 'No extension-host report was written.\n');
  process.stdout.write((restricted ? 'Restricted Mode: ' : 'Trusted VS Code: ') + result);
  assert.equal(status, 0, 'VS Code extension test failed. Logs are under ' + temporary);
  assert.match(result, /^Syle VS Code extension-host checks passed\./);
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
