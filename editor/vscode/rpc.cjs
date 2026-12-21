'use strict';

const { spawn } = require('node:child_process');

const maxHeaderBytes = 8192;
const maxMessageBytes = 32 * 1024 * 1024;
const separator = Buffer.from('\r\n\r\n');
const utf8 = new TextDecoder('utf-8', { fatal: true });

class Rpc {
  constructor(script, cwd, onNotification, onClose, onStderr) {
    this.sequence = 0;
    this.pending = new Map();
    this.header = Buffer.allocUnsafe(maxHeaderBytes);
    this.headerLength = 0;
    this.body = undefined;
    this.bodyLength = 0;
    this.closed = false;
    this.child = spawn(process.execPath, [script], {
      cwd,
      env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' },
      stdio: ['pipe', 'pipe', 'pipe'],
      windowsHide: true
    });
    this.terminated = new Promise((resolve) => this.child.once('close', resolve));
    this.child.stdout.on('data', (bytes) => {
      try {
        this.receive(bytes, onNotification);
      } catch (error) {
        end(error);
      }
    });
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', onStderr);
    const end = (error) => {
      if (this.closed) return;
      this.close(error);
      onClose(error);
    };
    this.child.on('error', end);
    this.child.stdin.on('error', end);
    this.child.on('close', (code) => end(new Error('Language server closed (' + code + ').')));
  }

  receive(bytes, onNotification) {
    let offset = 0;
    while (offset < bytes.length) {
      if (!this.body) {
        this.header[this.headerLength++] = bytes[offset++];
        const end = this.headerLength;
        if (end >= separator.length && this.header.subarray(end - separator.length, end).equals(separator)) {
          const lines = this.header.toString('ascii', 0, end - separator.length).split('\r\n');
          const lengths = lines.filter((line) => /^content-length[ \t]*:/i.test(line));
          const match = lengths[0]?.match(/^content-length:[ \t]*(\d+)[ \t]*$/i);
          const length = Number(match?.[1]);
          if (lengths.length !== 1 || !Number.isSafeInteger(length) || length < 1 || length > maxMessageBytes) {
            throw new Error('Invalid LSP Content-Length.');
          }
          this.body = Buffer.allocUnsafe(length);
          this.headerLength = 0;
        } else if (end === maxHeaderBytes) {
          throw new Error('Invalid LSP header size.');
        }
        continue;
      }
      const copied = bytes.copy(this.body, this.bodyLength, offset, offset + this.body.length - this.bodyLength);
      this.bodyLength += copied;
      offset += copied;
      if (this.bodyLength !== this.body.length) continue;
      const message = JSON.parse(utf8.decode(this.body));
      this.body = undefined;
      this.bodyLength = 0;
      if (message.jsonrpc !== '2.0') throw new Error('Invalid language server message.');
      if (typeof message.method === 'string') {
        if (message.id === undefined) onNotification(message);
        else this.send({ id: message.id, error: { code: -32601, message: 'Method not found' } });
      } else {
        const request = this.pending.get(message.id);
        if (request) {
          this.pending.delete(message.id);
          request.subscription?.dispose();
          if (message.error) request.reject(new Error(message.error.message));
          else request.resolve(message.result);
        }
      }
    }
  }

  send(message) {
    if (this.closed) return;
    const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }), 'utf8');
    this.child.stdin.write(Buffer.concat([
      Buffer.from('Content-Length: ' + body.length + '\r\n\r\n', 'ascii'),
      body
    ]));
  }

  notify(method, params) {
    this.send({ method, params });
  }

  request(method, params, token) {
    if (this.closed || token?.isCancellationRequested) return Promise.resolve(undefined);
    const id = ++this.sequence;
    return new Promise((resolve, reject) => {
      const request = { resolve, reject };
      this.pending.set(id, request);
      request.subscription = token?.onCancellationRequested(() => {
        if (!this.pending.delete(id)) return;
        request.subscription?.dispose();
        this.notify('$/cancelRequest', { id });
        resolve(undefined);
      });
      this.send({ id, method, params });
    });
  }

  async stop() {
    if (this.closed) return;
    let timeout;
    const expired = new Promise((resolve) => { timeout = setTimeout(resolve, 1000); });
    try {
      await Promise.race([this.request('shutdown'), expired]);
      this.notify('exit');
      this.child.stdin.end();
      await Promise.race([this.terminated, expired]);
    } finally {
      clearTimeout(timeout);
      this.close();
    }
  }

  close(error) {
    if (this.closed) return;
    this.closed = true;
    for (const { resolve, reject, subscription } of this.pending.values()) {
      subscription?.dispose();
      if (error) reject(error);
      else resolve(undefined);
    }
    this.pending.clear();
    this.child.kill();
  }
}

module.exports = { Rpc };
