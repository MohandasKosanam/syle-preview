const playground = document.querySelector("[data-playground]");
const find = (selector) => playground.querySelector(selector);
const sourceField = find("#example-source");
const inputField = find("#playground-stdin");
const exampleChoice = find("#example-choice");
const profileChoice = find("#playground-profile");
const examples = new Map(JSON.parse(find("[data-examples]").textContent).map((example) => [example.id, example]));
const status = find("[data-status]");
const timings = find("[data-timings]");
const stdout = find("[data-stdout]");
const stderr = find("[data-stderr]");
const diagnosticBox = find("[data-diagnostic]");
const diagnosticJump = find("[data-diagnostic-jump]");
const diagnosticCode = find("[data-diagnostic-code]");
const diagnosticMessage = find("[data-diagnostic-message]");
const diagnosticBytes = find("[data-diagnostic-bytes]");
const runButton = find("[data-run]");
const checkButton = find("[data-check]");
const formatButton = find("[data-format]");
const stopButton = find("[data-stop]");
const resetButton = find("[data-reset]");
const downloadButton = find("[data-download]");
const highlight = find("[data-highlight]");
const lineNumbers = find("[data-line-numbers]");
const terminal = find(".playground-terminal");
const editable = find(".playground-editable");
const startupTimeoutMs = 45_000;
const timeoutMs = 10_000;
const canRun = typeof Worker === "function" && typeof WebAssembly === "object";
const ready = canRun ? "Ready" : "This browser needs Web Workers and WebAssembly.";
const working = { run: "Checking and running…", check: "Checking…", format: "Formatting…" };
let worker;
let active;
let nextId = 0;
let diagnosticRange;

const keywords = new Set([
  "Let", "Yield", "be", "if", "then", "else", "plus", "exceeds", "equals", "divided", "by",
  "Int", "Bool", "Text", "Array", "Option", "Result", "true", "false", "Function", "returns",
  "Return", "End", "function", "Display", "Read", "If", "Set", "While", "while", "For", "for",
  "each", "do", "Repeat", "repeat", "Exit", "Continue", "loop", "Import", "Export", "as",
  "borrow", "mutable", "minus", "times", "modulo", "not", "and", "or", "Assert", "Record",
  "Require", "External", "Compute", "Find", "Count", "Collect", "Sum", "Match",
]);
const tokenPattern = /"(?:\\[^\n]|[^"\\\n])*"?|\b\d+(?:\.\d+)?\b|[A-Za-z_][A-Za-z_0-9]*|[=<>!+\-*/%]|\|\||&&/g;

function synchronizeEditor() {
  highlight.scrollTop = sourceField.scrollTop;
  highlight.scrollLeft = sourceField.scrollLeft;
  lineNumbers.scrollTop = sourceField.scrollTop;
}

function refreshEditor() {
  const source = sourceField.value;
  if (source.length > 30_000) {
    editable.removeAttribute("data-highlighted");
    highlight.replaceChildren();
    lineNumbers.textContent = "";
    return;
  }
  const fragments = document.createDocumentFragment();
  let from = 0;
  for (const { 0: token, index } of source.matchAll(tokenPattern)) {
    const type = /^["\d]/.test(token) ? "literal"
      : keywords.has(token) ? "keyword"
      : /^[=<>!+\-*/%|&]/.test(token) ? "operator" : "";
    if (type) {
      fragments.append(source.slice(from, index));
      const segment = document.createElement("span");
      segment.dataset.token = type;
      segment.textContent = token;
      fragments.append(segment);
      from = index + token.length;
    }
  }
  // Keep the final blank row scrollable when the source ends with a newline.
  fragments.append(source.slice(from) + "\n");
  highlight.replaceChildren(fragments);
  lineNumbers.textContent = source.split("\n").map((_, index) => index + 1).join("\n");
  editable.setAttribute("data-highlighted", "");
  synchronizeEditor();
}

function utf16IndexAtByte(source, offset) {
  if (!Number.isInteger(offset) || offset < 0) return null;
  let byte = 0;
  let index = 0;
  for (const character of source) {
    if (byte === offset) return index;
    const point = character.codePointAt(0);
    byte += point <= 0x7f ? 1 : point <= 0x7ff ? 2 : point <= 0xffff ? 3 : 4;
    if (byte > offset) return null;
    index += character.length;
  }
  return byte === offset ? index : null;
}

function showDiagnostic(diagnostic) {
  if (!diagnostic) return;
  diagnosticBox.hidden = false;
  diagnosticCode.textContent = diagnostic.code;
  diagnosticMessage.textContent = diagnostic.message;
  const hasLocation = Number.isInteger(diagnostic.line) && diagnostic.line > 0 &&
    Number.isInteger(diagnostic.column) && diagnostic.column > 0;
  const location = hasLocation ? "Line " + diagnostic.line + ", column " + diagnostic.column : "";
  const source = sourceField.value;
  const start = utf16IndexAtByte(source, diagnostic.start);
  const end = utf16IndexAtByte(source, diagnostic.end);
  if (start !== null && end !== null && start <= end) {
    diagnosticRange = [start, end];
    diagnosticJump.textContent = location || "Select source span";
    diagnosticJump.hidden = false;
    diagnosticBytes.textContent = "UTF-8 byte span [" + diagnostic.start + ", " + diagnostic.end + ")";
  } else {
    diagnosticBytes.textContent = location;
  }
}

function clearResult() {
  stdout.textContent = "";
  stderr.textContent = "";
  timings.textContent = "";
  diagnosticBox.hidden = true;
  diagnosticJump.hidden = true;
  diagnosticBytes.textContent = "";
  diagnosticRange = undefined;
  terminal.scrollTop = 0;
}

function setBusy(busy) {
  runButton.setAttribute("aria-disabled", String(!canRun || busy));
  checkButton.setAttribute("aria-disabled", String(!canRun || busy));
  formatButton.setAttribute("aria-disabled", String(!canRun || busy));
  stopButton.setAttribute("aria-disabled", String(!busy));
}

function finish() {
  clearTimeout(active.timer);
  active = undefined;
  setBusy(false);
}

function cancel(message) {
  if (active) {
    finish();
    worker?.terminate();
    worker = undefined;
  }
  status.textContent = message;
}

function applyFormattedSource(formatted) {
  if (sourceField.value === formatted) return;
  const { selectionStart, selectionEnd, selectionDirection, scrollTop, scrollLeft } = sourceField;
  sourceField.value = formatted;
  const source = sourceField.value;
  const clampSelection = (offset) => {
    const at = Math.min(offset, source.length);
    const previous = source.charCodeAt(at - 1);
    const next = source.charCodeAt(at);
    // Keep selection endpoints on UTF-16 scalar boundaries.
    return previous >= 0xd800 && previous <= 0xdbff && next >= 0xdc00 && next <= 0xdfff ? at - 1 : at;
  };
  sourceField.setSelectionRange(clampSelection(selectionStart), clampSelection(selectionEnd), selectionDirection);
  sourceField.scrollTop = scrollTop;
  sourceField.scrollLeft = scrollLeft;
  refreshEditor();
}

function receive(result) {
  if (!active || result?.id !== active.id) return;
  if (result.type === "ready") {
    if (active.ready) return;
    active.ready = true;
    clearTimeout(active.timer);
    status.textContent = working[active.action];
    active.timer = setTimeout(() => cancel("Time limit reached. The browser job was stopped."), timeoutMs);
    return;
  }
  if (result.type !== "result") return;
  const action = active.action;
  if (action === "format" && (active.source !== sourceField.value || active.profile !== profileChoice.value ||
      editable.hasAttribute("data-composing"))) {
    invalidate();
    return;
  }
  finish();
  if (result.status === "unavailable") {
    worker?.terminate();
    worker = undefined;
  }
  const labels = {
    ok: { run: "Run complete", check: "Check passed", format: "Format complete" }[action],
    "compile-error": action === "format" ? "Format failed" : "Check failed",
    "runtime-error": "Runtime error",
    unsupported: "Outside the browser profile",
    limit: "Browser limit reached",
    unavailable: "Browser compiler unavailable",
  };
  if (action === "format" && result.status === "ok") {
    if (typeof result.formatted !== "string" || result.formatted.length > 32 * 1024) {
      status.textContent = "Unexpected formatter response";
      return;
    }
    applyFormattedSource(result.formatted);
  }
  status.textContent = labels[result.status] ?? "Unexpected browser compiler response";
  if (result.diagnostic?.code) status.textContent += " (" + result.diagnostic.code + ")";
  stdout.textContent = result.stdout ?? "";
  stderr.textContent = result.stderr ?? "";
  showDiagnostic(result.diagnostic);
  const details = [];
  if (Number.isFinite(result.compileMs)) details.push((action === "format" ? "Format " : "Compile ") + result.compileMs.toFixed(2) + " ms");
  if (Number.isFinite(result.runMs)) details.push("Run " + result.runMs.toFixed(2) + " ms");
  if (Number.isInteger(result.exit)) details.push("Exit " + result.exit);
  timings.textContent = details.join(" · ");
}

function start(action) {
  if (!canRun || active) return;
  clearResult();
  const source = sourceField.value;
  const stdin = action === "run" ? inputField.value : "";
  // UTF-8 has at least as many bytes as its UTF-16 code units. Avoid
  // cloning oversized editor input before the Worker checks exact bytes.
  if (source.length > 32 * 1024 || stdin.length > 64 * 1024) {
    status.textContent = "Browser source or console input limit exceeded.";
    return;
  }
  const id = ++nextId;
  const profile = profileChoice.value;
  status.textContent = worker
    ? working[action]
    : "Loading browser compiler…";
  setBusy(true);
  active = {
    id,
    action,
    source,
    profile,
    ready: false,
    timer: setTimeout(() => cancel("Compiler download timed out. Try again."), startupTimeoutMs),
  };
  try {
    if (!worker) {
      const created = new Worker(new URL("./playground-worker.js?protocol=3", import.meta.url), { type: "module" });
      worker = created;
      created.addEventListener("message", (event) => {
        if (worker === created) receive(event.data);
      });
      const unavailable = () => {
        if (worker !== created) return;
        created.terminate();
        worker = undefined;
        cancel("Browser compiler unavailable.");
      };
      created.addEventListener("error", unavailable);
      created.addEventListener("messageerror", unavailable);
    }
    worker.postMessage({ id, action, source, profile, stdin });
  } catch {
    cancel("Browser compiler unavailable.");
  }
}

function invalidate() {
  clearResult();
  cancel(active ? "Input changed. The previous job was stopped." : ready);
}

function loadExample() {
  const example = examples.get(exampleChoice.value);
  sourceField.value = example.source;
  inputField.value = example.stdin;
  profileChoice.value = example.profile;
  sourceField.setSelectionRange(0, 0);
  sourceField.scrollTop = 0;
  sourceField.scrollLeft = 0;
  refreshEditor();
  invalidate();
}

exampleChoice.addEventListener("change", loadExample);
resetButton.addEventListener("click", loadExample);
sourceField.addEventListener("scroll", synchronizeEditor);
sourceField.addEventListener("input", () => {
  refreshEditor();
  invalidate();
});
sourceField.addEventListener("compositionstart", () => editable.setAttribute("data-composing", ""));
sourceField.addEventListener("compositionend", () => editable.removeAttribute("data-composing"));
inputField.addEventListener("input", invalidate);
profileChoice.addEventListener("change", invalidate);
runButton.addEventListener("click", () => start("run"));
checkButton.addEventListener("click", () => start("check"));
formatButton.addEventListener("click", () => start("format"));
stopButton.addEventListener("click", () => {
  if (active) cancel("Stopped.");
});
diagnosticJump.addEventListener("click", () => {
  if (!diagnosticRange) return;
  const [start, end] = diagnosticRange;
  sourceField.focus();
  sourceField.setSelectionRange(start, end);
  const line = sourceField.value.slice(0, start).split("\n").length - 1;
  const lineHeight = Number.parseFloat(getComputedStyle(sourceField).lineHeight);
  sourceField.scrollTop = Math.max(0, line * lineHeight - sourceField.clientHeight / 2);
  synchronizeEditor();
});
downloadButton.addEventListener("click", () => {
  const file = new Blob([sourceField.value], { type: "text/plain;charset=utf-8" });
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = "playground.syl";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1_000);
});

playground.addEventListener("keydown", (event) => {
  if (event.isComposing || event.repeat) return;
  if (event.key === "Escape" && active) {
    event.preventDefault();
    cancel("Stopped.");
  }
  if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && canRun) {
    if (event.altKey && event.shiftKey) return;
    event.preventDefault();
    start(event.altKey ? "format" : event.shiftKey ? "check" : "run");
  }
});

const divider = find("[data-divider]");
const panels = find(".playground-panels");
const mobile = matchMedia("(max-width: 750px)");
let sourceShare = 56;
let sourceHeight = 300;

function resizeSource(value) {
  const stacked = mobile.matches;
  const min = stacked ? 220 : 30;
  const max = stacked ? 620 : 70;
  const size = Math.round(Math.min(max, Math.max(min, value)));
  if (stacked) {
    sourceHeight = size;
    panels.style.setProperty("--mobile-source-height", size + "px");
  } else {
    sourceShare = size;
    panels.style.setProperty("--source-share", size + "fr");
    panels.style.setProperty("--console-share", 100 - size + "fr");
  }
  divider.setAttribute("aria-orientation", stacked ? "horizontal" : "vertical");
  divider.setAttribute("aria-valuemin", min);
  divider.setAttribute("aria-valuemax", max);
  divider.setAttribute("aria-valuenow", size);
  divider.setAttribute("aria-valuetext", size + (stacked ? " pixels" : " percent"));
}

function drag(event) {
  const bounds = panels.getBoundingClientRect();
  if (mobile.matches) {
    resizeSource(event.clientY - bounds.top - divider.offsetHeight / 2);
  } else {
    resizeSource(100 * (event.clientX - bounds.left - divider.offsetWidth / 2) /
      (bounds.width - divider.offsetWidth));
  }
}

divider.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || !event.isPrimary) return;
  divider.focus();
  divider.setPointerCapture(event.pointerId);
});
divider.addEventListener("pointermove", (event) => {
  if (divider.hasPointerCapture(event.pointerId)) drag(event);
});
divider.addEventListener("keydown", (event) => {
  const stacked = mobile.matches;
  const current = stacked ? sourceHeight : sourceShare;
  const step = stacked ? 24 : 4;
  const smaller = stacked ? "ArrowUp" : "ArrowLeft";
  const larger = stacked ? "ArrowDown" : "ArrowRight";
  if (event.key === smaller) resizeSource(current - step);
  else if (event.key === larger) resizeSource(current + step);
  else if (event.key === "Home") resizeSource(0);
  else if (event.key === "End") resizeSource(Infinity);
  else return;
  event.preventDefault();
});
mobile.addEventListener("change", () => resizeSource(mobile.matches ? sourceHeight : sourceShare));

for (const button of [runButton, checkButton, formatButton, stopButton, resetButton, downloadButton]) button.disabled = false;
setBusy(false);
refreshEditor();
resizeSource(mobile.matches ? sourceHeight : sourceShare);
status.textContent = ready;
