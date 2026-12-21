// The Wasm module contains the Rust frontend, formatter and bounded IR evaluator. The
// worker only transfers and validates bytes. User source never leaves the page.
const SOURCE_BYTES = 32 * 1024;
const INPUT_BYTES = 64 * 1024;
const RESPONSE_BYTES = 512 * 1024;
const WASM_BYTES = 2 * 1024 * 1024;
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
const statuses = new Set(["ok", "compile-error", "unsupported", "runtime-error", "limit", "unavailable"]);
let modulePromise;
let busy = false;

async function load() {
  const url = new URL("./syle-browser.wasm?abi=2", self.location.href);
  if (url.origin !== self.location.origin) throw new Error("Unexpected compiler origin.");
  const response = await fetch(url, { credentials: "same-origin", redirect: "error" });
  if (!response.ok) throw new Error("Compiler download failed.");
  if (!response.body) throw new Error("Empty compiler download.");
  const reader = response.body.getReader();
  const chunks = [];
  let size = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value.byteLength > WASM_BYTES - size) {
        await reader.cancel();
        throw new Error("Unexpected compiler size.");
      }
      chunks.push(value);
      size += value.byteLength;
    }
  } finally {
    reader.releaseLock();
  }
  const content = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    content.set(chunk, offset);
    offset += chunk.byteLength;
  }
  const module = await WebAssembly.compile(content);
  if (WebAssembly.Module.imports(module).length !== 0) throw new Error("Unexpected compiler imports.");
  const instance = await WebAssembly.instantiate(module);
  const exports = instance.exports;
  const names = ["syle_abi_version", "syle_alloc", "syle_compile", "syle_execute", "syle_format", "syle_response_ptr", "syle_response_len"];
  if (!(exports.memory instanceof WebAssembly.Memory) ||
      names.some(name => typeof exports[name] !== "function") || exports.syle_abi_version() !== 2) {
    throw new Error("Unexpected compiler interface.");
  }
  return exports;
}

function view(memory, address, length, maximum) {
  const bytes = memory.buffer;
  if (!Number.isSafeInteger(address) || address < 0 || address > bytes.byteLength ||
      !Number.isSafeInteger(length) || length < 0 || length > maximum ||
      length > bytes.byteLength - address) {
    throw new Error("Invalid compiler buffer.");
  }
  return new Uint8Array(bytes, address, length);
}

function readReply(wasm, source, action) {
  const bytes = view(wasm.memory, wasm.syle_response_ptr(), wasm.syle_response_len(), RESPONSE_BYTES);
  const result = JSON.parse(decoder.decode(bytes));
  if (!result || !statuses.has(result.status) || typeof result.stdout !== "string" ||
      typeof result.stderr !== "string" || ![null, 0, 1].includes(result.exit)) {
    throw new Error("Invalid compiler response.");
  }
  if (action === "format" && result.status === "ok") {
    if (typeof result.formatted !== "string" || result.formatted.length > SOURCE_BYTES ||
        result.stdout !== "" || result.stderr !== "" || result.diagnostic !== null || result.exit !== null) {
      throw new Error("Invalid formatter response.");
    }
    const formatted = encoder.encode(result.formatted);
    if (formatted.length > SOURCE_BYTES || decoder.decode(formatted) !== result.formatted) {
      throw new Error("Invalid formatted source.");
    }
  } else if (result.formatted !== null) {
    throw new Error("Unexpected formatted source.");
  }
  const error = result.diagnostic;
  if (error !== null) {
    if (!error || typeof error.code !== "string" || typeof error.message !== "string" ||
        !Number.isSafeInteger(error.line) || error.line < 1 ||
        !Number.isSafeInteger(error.column) || error.column < 1 ||
        !Number.isSafeInteger(error.start) || !Number.isSafeInteger(error.end) ||
        error.start < 0 || error.end < error.start || error.end > source.length) {
      throw new Error("Invalid compiler diagnostic.");
    }
    decoder.decode(source.subarray(0, error.start));
    decoder.decode(source.subarray(0, error.end));
  }
  return {
    status: result.status, stdout: result.stdout, stderr: result.stderr, exit: result.exit,
    formatted: result.formatted,
    diagnostic: error === null ? null : {
      code: error.code, message: error.message, line: error.line, column: error.column,
      start: error.start, end: error.end,
    },
  };
}

function failure(id, status, message) {
  self.postMessage({
    id, type: "result", status, stdout: "", stderr: message, diagnostic: null,
    compileMs: null, runMs: null, exit: null, formatted: null,
  });
}

self.addEventListener("message", async ({ data: request }) => {
  if (!request || !Number.isSafeInteger(request.id) || request.id < 0 || busy) return;
  const { id, action, source, profile, stdin } = request;
  if ((action !== "check" && action !== "run" && action !== "format") ||
      (profile !== "genesis" && profile !== "evolution") ||
      typeof source !== "string" || typeof stdin !== "string") {
    failure(id, "unavailable", "Invalid browser compiler request.");
    return;
  }
  if (source.length > SOURCE_BYTES || stdin.length > INPUT_BYTES) {
    failure(id, "limit", "Browser source or console input limit exceeded.");
    return;
  }
  const input = encoder.encode(action === "run" ? stdin : "");
  const text = encoder.encode(source);
  if (text.length > SOURCE_BYTES || input.length > INPUT_BYTES) {
    failure(id, "limit", "Browser source or console input UTF-8 limit exceeded.");
    return;
  }
  if (decoder.decode(text) !== source) {
    failure(id, "compile-error", "Browser source contains an invalid Unicode character.");
    return;
  }
  busy = true;
  try {
    const wasm = await (modulePromise ??= load());
    // The page separately bounds loading and actual compilation/execution.
    self.postMessage({ id, type: "ready" });
    const length = text.length + input.length;
    const address = wasm.syle_alloc(length);
    if (!address) throw new Error("Compiler allocation failed.");
    const buffer = view(wasm.memory, address, length, SOURCE_BYTES + INPUT_BYTES);
    buffer.set(text);
    buffer.set(input, text.length);

    const compileStarted = performance.now();
    const edition = profile === "genesis" ? 0 : 1;
    const compiled = action === "format"
      ? wasm.syle_format(edition, text.length)
      : wasm.syle_compile(edition, text.length);
    const compileMs = performance.now() - compileStarted;
    let result = readReply(wasm, text, action);
    if (action === "format" && compiled !== (result.status === "ok" ? 1 : 0)) {
      throw new Error("Unexpected formatter status.");
    }
    let runMs = null;
    if (compiled === 1 && result.status === "ok" && action === "run") {
      const runStarted = performance.now();
      wasm.syle_execute();
      runMs = performance.now() - runStarted;
      result = readReply(wasm, text, action);
    }
    self.postMessage({ id, type: "result", ...result, compileMs, runMs });
  } catch {
    modulePromise = undefined;
    failure(id, "unavailable", "The browser compiler could not complete this request.");
  } finally {
    busy = false;
  }
});
