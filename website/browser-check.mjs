import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFile, mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep, extname } from "node:path";
import { setTimeout } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { examples } from "./examples.mjs";

const [chromium, outputDir] = process.argv.slice(2);
assert(chromium && outputDir, "Usage: node website/browser-check.mjs <Chromium executable> <screenshot directory>");
const prefix = "/syle-preview/";
const dist = join(dirname(fileURLToPath(import.meta.url)), "dist");
const output = resolve(outputDir);
await mkdir(output, { recursive: true });
const profile = await mkdtemp(join(tmpdir(), "syle-browser-check-"));
const downloads = join(profile, "downloads");
await mkdir(downloads);
const media = { ".css": "text/css", ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".png": "image/png", ".wasm": "application/wasm" };
const requests = [];
const server = createServer(async (req, res) => {
  const route = new URL(req.url, "http://localhost").pathname;
  const target = resolve(dist, route.slice(prefix.length), route.endsWith("/") ? "index.html" : "");
  const allowed = route.startsWith(prefix) && target.startsWith(dist + sep) && !route.includes("..");
  const data = allowed ? await readFile(target).catch(() => null) : null;
  const contentType = media[extname(target)] ?? "text/plain";
  requests.push({ route, status: data ? 200 : 404, contentType });
  res.writeHead(data ? 200 : 404, { "Content-Type": contentType });
  res.end(data ?? "Not found");
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
const home = "http://127.0.0.1:" + server.address().port + prefix;
const browser = spawn(chromium, [
  "--headless", "--no-first-run", "--disable-gpu", "--user-data-dir=" + profile,
  "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1", "about:blank",
], { stdio: "ignore" });
let socket;
const errors = [];
const metrics = [];
const screenshots = [];
const pending = new Map();
let id = 0;
try {
  let port;
  for (let attempt = 0; attempt < 100 && !port; attempt++) {
    await setTimeout(80);
    port = Number((await readFile(join(profile, "DevToolsActivePort"), "utf8").catch(() => "")).split("\n")[0]);
  }
  assert(port, "Chromium did not expose the local debugging port");
  const tabs = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  socket = new WebSocket(tabs.find((tab) => tab.type === "page").webSocketDebuggerUrl);
  await once(socket, "open");
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(event.data);
    if (message.id) {
      const request = pending.get(message.id);
      if (!request) return;
      pending.delete(message.id);
      if (message.error) request.reject(Error(JSON.stringify(message.error)));
      else request.resolve(message.result);
    } else if (message.method === "Runtime.exceptionThrown") {
      errors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
    } else if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      errors.push(message.params.args.map((argument) => argument.description ?? argument.value).join(" "));
    }
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const current = ++id;
    pending.set(current, { resolve, reject });
    socket.send(JSON.stringify({ id: current, method, params }));
  });
  const js = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    assert(!exceptionDetails, exceptionDetails?.exception?.description);
    return result.value;
  };
  async function navigate(route) {
    const link = home + route;
    await send("Page.navigate", { url: link });
    for (let attempt = 0; attempt < 100; attempt++) {
      if (await js("location.href === " + JSON.stringify(link) + " && document.readyState === 'complete'")) return;
      await setTimeout(40);
    }
    throw Error("Page did not load: " + route);
  }
  async function screenshot(name) {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    await writeFile(join(output, name + ".png"), Buffer.from(data, "base64"));
    screenshots.push(name);
  }
  async function waitFor(description, check, timeoutMs = 12_000) {
    const deadline = Date.now() + timeoutMs;
    do {
      const result = await check();
      if (result) return result;
      await setTimeout(25);
    } while (Date.now() < deadline);
    throw Error("Timed out waiting for " + description);
  }
  const click = (selector) => js(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const focus = (selector) => js(`document.querySelector(${JSON.stringify(selector)}).focus()`);
  const active = (selector) => js(`document.activeElement.matches(${JSON.stringify(selector)})`);
  const select = (selector, value) => js(`{
    const select = document.querySelector(${JSON.stringify(selector)});
    select.value = ${JSON.stringify(value)};
    select.dispatchEvent(new Event("change", { bubbles: true }));
  }`);
  async function fill(selector, value) {
    await js(`{
      const field = document.querySelector(${JSON.stringify(selector)});
      field.focus();
      field.select();
    }`);
    await send("Input.insertText", { text: value });
    assert.equal(await js(`document.querySelector(${JSON.stringify(selector)}).value`), value);
  }
  async function press(key, windowsVirtualKeyCode, modifiers = 0) {
    const keyboardEvent = { key, code: key, windowsVirtualKeyCode, modifiers };
    const enter = key === "Enter" && modifiers === 0;
    await send("Input.dispatchKeyEvent", enter ? { type: "keyDown", ...keyboardEvent, text: "\r" }
      : { type: "rawKeyDown", ...keyboardEvent });
    await send("Input.dispatchKeyEvent", { type: "keyUp", ...keyboardEvent });
  }
  async function outcome(label, expectedStatus) {
    const result = await waitFor(label, () => js(`{
      const read = (selector) => document.querySelector(selector).textContent;
      const status = read("[data-status]");
      document.querySelector("[data-stop]").getAttribute("aria-disabled") === "true" && {
        status,
        stdout: read("[data-stdout]"),
        stderr: read("[data-stderr]"),
        timings: read("[data-timings]"),
      };
    }`));
    assert.equal(result.status, expectedStatus, label + ": " + JSON.stringify(result));
    return result;
  }
  const runs = {};
  const formatting = {};
  const sourceValue = () => js(`document.querySelector("#example-source").value`);
  async function recordFormat(label, expected) {
    const result = await outcome(label, "Format complete");
    assert.equal(await sourceValue(), expected, label + " exact source");
    assert.equal(result.stdout, "", label);
    assert.equal(result.stderr, "", label);
    assert.match(result.timings, /^Format \d+\.\d+ ms$/, label);
    formatting[label] = { ...result, source: expected };
  }
  async function recordRun(label, stdout) {
    const result = await outcome(label, "Run complete");
    assert.equal(result.stdout, stdout, label);
    assert.equal(result.stderr, "", label);
    assert.match(result.timings, /Compile \d+\.\d+ ms.*Run \d+\.\d+ ms.*Exit 0/, label);
    runs[label] = result;
  }
  async function tap(selector) {
    const point = await js(`{
      const element = document.querySelector(${JSON.stringify(selector)});
      element.scrollIntoView({ block: "center" });
      const { x, y, width, height } = element.getBoundingClientRect();
      ({ x: x + width / 2, y: y + height / 2 });
    }`);
    await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [point] });
    await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  }
  await send("Page.enable");
  await send("Runtime.enable");
  const browserVersion = await send("Browser.getVersion");
  await send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: downloads });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
  for (const [name, width, height] of [["desktop", 1440, 1000], ["tablet", 820, 1100], ["mobile", 390, 844]]) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: name === "mobile" });
    for (const route of ["", "get-started/", "language/", "docs/", "architecture/", "playground/", "progress/", "roadmap/", "releases/", "community/"]) {
      await navigate(route);
      const page = await js("({ viewport: innerWidth, content: document.documentElement.scrollWidth, headings: document.querySelectorAll('h1').length, elapsedMs: performance.getEntriesByType('navigation')[0]?.duration })");
      assert.equal(page.headings, 1);
      assert(page.content <= page.viewport + 1, name + " overflow on " + route + ": " + JSON.stringify(page));
      metrics.push({ name, route, ...page });
      if (!route) await screenshot("home-" + name);
    }
  }
  await navigate("");
  assert.equal(await js("getComputedStyle(document.querySelector('.hero-text')).animationName"), "none");
  assert.equal(await js("getComputedStyle(document.documentElement).scrollBehavior"), "auto");
  assert(await js("document.querySelector('.menu-toggle').click(); document.querySelector('.menu-toggle').getAttribute('aria-expanded') === 'true' && getComputedStyle(document.getElementById('site-nav')).display !== 'none'"));
  assert(await js("document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); document.activeElement === document.querySelector('.menu-toggle')"));
  assert(await js("document.getElementById('tab-english').focus(); document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key:'ArrowRight', bubbles:true })); document.activeElement.id === 'tab-symbolic' && document.getElementById('code-english').hidden && !document.getElementById('code-symbolic').hidden"));
  await navigate("architecture/");
  assert(await js("const pipeline = document.querySelector('[data-pipeline]'); pipeline.querySelectorAll('button')[1].click(); pipeline.querySelector('[data-stage-values]').textContent.includes('plus 8–12')"));
  assert(await js("pipeline.querySelectorAll('button')[4].click(); document.getElementById('pipeline-detail').textContent.includes('Cranelift') && pipeline.querySelector('[data-stage-values]').textContent.includes('exit: 0')"));
  assert(await js("const generations = document.querySelector('.generations'); generations.querySelectorAll('button')[3].click(); document.getElementById('generations-detail').textContent.includes('reproduced') && generations.querySelector('[data-stage-values]').textContent.includes('P32 and P64')"));
  await navigate("docs/");
  await js("const box = document.getElementById('doc-search'); box.value = 'ownership'; box.dispatchEvent(new Event('input'))");
  for (let attempt = 0; attempt < 40; attempt++) {
    if (await js("document.querySelectorAll('#search-results li').length > 0")) break;
    await setTimeout(50);
  }
  assert(await js("document.getElementById('search-status').textContent.includes('results')"));
  await screenshot("documentation-mobile");

  await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await navigate("playground/");
  assert(await js("navigator.maxTouchPoints > 0 && matchMedia('(pointer: coarse)').matches"));
  assert(await js(`{
    const source = document.querySelector(".source-pane").getBoundingClientRect();
    const console = document.querySelector(".console-pane").getBoundingClientRect();
    source.bottom < console.top && document.querySelector("[data-divider]").getAttribute("aria-orientation") === "horizontal";
  }`));
  await tap("[data-run]");
  await waitFor("the emulated mobile tap to submit a run", () => js(`document.querySelector("[data-status]").textContent !== "Ready"`));
  await recordRun("mobileGenesisEnglish", "12\n");
  assert(await js(`{
    const button = document.querySelector("[data-format]");
    button.scrollIntoView({ block: "center" });
    const { left, top, right, bottom } = button.getBoundingClientRect();
    left >= 0 && right <= innerWidth && top >= 0 && bottom <= innerHeight &&
      document.elementFromPoint((left + right) / 2, (top + bottom) / 2) === button;
  }`));
  const mobileEdited = "Let   left be 9 Let right be 5 Let total be left plus right Yield if total exceeds 10 then total else 0";
  const mobileFormatted = "Let left be 9\nLet right be 5\nLet total be left plus right\nYield if total exceeds 10 then total else 0\n";
  await fill("#example-source", mobileEdited);
  await tap("[data-format]");
  await recordFormat("mobileTouchFormat", mobileFormatted);
  await js(`document.querySelector("[data-playground]").scrollIntoView({ block: "start" })`);
  await screenshot("playground-mobile-formatted");
  await tap("[data-run]");
  await recordRun("mobileAfterFormat", "14\n");
  await js(`document.querySelector("[data-playground]").scrollIntoView({ block: "start" })`);
  await screenshot("playground-mobile");
  await js(`document.querySelector(".console-pane").scrollIntoView({ block: "center" })`);
  await screenshot("playground-mobile-console");

  await send("Emulation.setTouchEmulationEnabled", { enabled: false });
  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 1000, deviceScaleFactor: 1, mobile: false });
  await navigate("playground/");
  const english = examples.find(({ id }) => id === "english").source;
  assert.equal(await js(`document.querySelector("#example-source").value`), english);
  assert.equal(await js(`document.querySelector("[data-format]").getAttribute("aria-keyshortcuts")`), "Control+Alt+Enter Meta+Alt+Enter");
  await click("[data-run]");
  await recordRun("desktopGenesisEnglish", "12\n");
  await click("[data-format]");
  await recordFormat("bundled:english", english);
  await click("[data-run]");
  await recordRun("formatted:english", "12\n");
  await select("#example-choice", "symbolic");
  await click("[data-run]");
  await recordRun("desktopGenesisSymbolic", "12\n");
  await click("[data-format]");
  await recordFormat("bundled:symbolic", examples.find(({ id }) => id === "symbolic").source);
  await click("[data-run]");
  await recordRun("formatted:symbolic", "12\n");

  await fill("#example-source", english.replace("be 7", "be 9"));
  assert.equal(await js(`document.querySelector("[data-stdout]").textContent`), "");
  await press("Enter", 13, 2);
  await recordRun("desktopEditedSource", "14\n");
  await focus("[data-download]");
  await press("Enter", 13);
  const downloaded = await waitFor("source download", () => readFile(join(downloads, "playground.syl"), "utf8").catch(() => null));
  assert.equal(downloaded, english.replace("be 7", "be 9"));
  await click("[data-reset]");
  assert.equal(await js(`document.querySelector("#example-source").value`), examples.find(({ id }) => id === "symbolic").source);
  assert.equal(await js(`document.querySelector("[data-stdout]").textContent`), "");

  const editedEnglish = " Let   x be 7\n  y=5 Yield x plus y ";
  const formattedEnglish = "Let x be 7\ny = 5\nYield x plus y\n";
  await fill("#example-source", editedEnglish);
  await click("[data-run]");
  await recordRun("mixedBeforeFormat", "12\n");
  await focus("#example-source");
  await js(`document.querySelector("#example-source").setSelectionRange(1, 4)`);
  await press("Enter", 13, 2 | 1);
  await recordFormat("desktopKeyboardFormat", formattedEnglish);
  assert(await active("#example-source"));
  assert.deepEqual(await js(`{
    const field = document.querySelector("#example-source");
    [field.selectionStart, field.selectionEnd];
  }`), [1, 4]);
  assert.equal(await js(`document.querySelector("[data-highlight]").textContent`), formattedEnglish + "\n");
  // The exact expected spelling preserves both English and symbolic tokens,
  // omits periods, and has no inserted punctuation.
  await click("[data-format]");
  await recordFormat("desktopFormatIdempotence", formattedEnglish);
  await click("[data-run]");
  await recordRun("mixedAfterFormat", "12\n");
  await screenshot("playground-desktop-formatted");

  await fill("#example-source", "x=7 y=5.Yield x+y.");
  await click("[data-format]");
  await recordFormat("desktopPeriodsPreserved", "x = 7\ny = 5.\nYield x + y.\n");

  await select("#example-choice", "function");
  assert.equal(await js(`document.querySelector("#playground-profile").value`), "evolution");
  await focus("#example-source");
  await press("Enter", 13, 2 | 8);
  runs.desktopKeyboardCheck = await outcome("keyboard Check", "Check passed");
  assert.equal(runs.desktopKeyboardCheck.stdout, "");
  assert.equal(runs.desktopKeyboardCheck.stderr, "");
  assert.match(runs.desktopKeyboardCheck.timings, /^Compile \d+\.\d+ ms$/);
  await click("[data-run]");
  await recordRun("desktopEvolutionFunction", "30\n");
  await click("[data-format]");
  await recordFormat("bundled:function", examples.find(({ id }) => id === "function").source);
  await click("[data-run]");
  await recordRun("formatted:function", "30\n");
  for (const example of examples.filter(({ id }) => !["english", "symbolic", "function"].includes(id))) {
    await select("#example-choice", example.id);
    assert.equal(await js(`document.querySelector("#playground-profile").value`), example.edition);
    assert.equal(await js(`document.querySelector("#playground-stdin").value`), example.stdin ?? "");
    await click("[data-run]");
    await recordRun("example:" + example.id, example.output);
    await click("[data-format]");
    await recordFormat("bundled:" + example.id, example.source);
    await click("[data-run]");
    await recordRun("formatted:" + example.id, example.output);
  }

  await fill("#example-source", "Function add(a: Int, b: Int) returns Int\n    Return a + b\nEnd function\n\nfirst = 0\nRead first\nYield add(first, 7)\n");
  await fill("#playground-stdin", "35\n");
  await click("[data-run]");
  await recordRun("desktopEvolutionInput", "42\n");
  await focus("[data-divider]");
  const share = Number(await js(`document.activeElement.getAttribute("aria-valuenow")`));
  await press("ArrowRight", 39);
  assert.equal(Number(await js(`document.activeElement.getAttribute("aria-valuenow")`)), share + 4);
  for (const selector of ["[data-stdout]", "[data-stderr]", "#playground-stdin"]) {
    await press("Tab", 9);
    assert(await active(selector), selector + " receives keyboard focus in the console");
  }
  await js(`document.querySelector("[data-playground]").scrollIntoView({ block: "start" })`);
  await screenshot("playground-desktop");

  const invalidSource = 'Display "é🙂"\nYield missing\n';
  await fill("#example-source", invalidSource);
  await click("[data-check]");
  runs.desktopDiagnostic = await outcome("unknown name after UTF-8 text", "Check failed (G001)");
  assert.equal(await js(`document.querySelector("[data-diagnostic-code]").textContent`), "G001");
  const startByte = Buffer.byteLength(invalidSource.slice(0, invalidSource.indexOf("missing")));
  assert.equal(await js(`document.querySelector("[data-diagnostic-bytes]").textContent`), `UTF-8 byte span [${startByte}, ${startByte + 7})`);
  await focus("[data-diagnostic-jump]");
  await press("Enter", 13);
  assert.equal(await js(`document.activeElement.value.slice(document.activeElement.selectionStart, document.activeElement.selectionEnd)`), "missing");
  await screenshot("playground-desktop-diagnostic");
  await click("[data-format]");
  formatting.desktopInvalidFormat = await outcome("Format unknown name after UTF-8 text", "Format failed (G001)");
  assert.equal(await sourceValue(), invalidSource);
  assert.equal(await js(`document.querySelector("[data-diagnostic-code]").textContent`), "G001");
  assert.equal(await js(`document.querySelector("[data-diagnostic-bytes]").textContent`), `UTF-8 byte span [${startByte}, ${startByte + 7})`);
  await focus("[data-diagnostic-jump]");
  await press("Enter", 13);
  assert.equal(await js(`document.activeElement.value.slice(document.activeElement.selectionStart, document.activeElement.selectionEnd)`), "missing");
  await screenshot("playground-desktop-format-diagnostic");

  const expansion = "If true then ".repeat(48) + "Display 0 ".repeat(200) + "End if ".repeat(48) + "Yield 0";
  await fill("#example-source", expansion);
  await click("[data-format]");
  formatting.desktopFormatOutputLimit = await outcome("Formatter expansion limit", "Browser limit reached");
  assert.match(formatting.desktopFormatOutputLimit.stderr, /Formatted source exceeds the 32 KiB browser limit/);
  assert.equal(await sourceValue(), expansion);
  const oversized = " ".repeat(32 * 1024) + "Yield 0";
  await fill("#example-source", oversized);
  await click("[data-format]");
  formatting.desktopFormatSourceLimit = await outcome("Formatter source limit", "Browser source or console input limit exceeded.");
  assert.equal(await sourceValue(), oversized);

  // Trigger each invalidation in the same browser event as Format, ensuring
  // the active worker result cannot reach the UI before the competing action.
  await fill("#example-source", editedEnglish);
  await js(`{
    document.querySelector("[data-format]").click();
    const source = document.querySelector("#example-source");
    source.value = "Yield 99";
    source.dispatchEvent(new Event("input", { bubbles: true }));
  }`);
  formatting.desktopFormatStaleSource = await outcome("Format cancelled by edit", "Input changed. The previous job was stopped.");
  assert.equal(await sourceValue(), "Yield 99");
  await click("[data-run]");
  await recordRun("desktopAfterFormatEdit", "99\n");
  assert.equal(await sourceValue(), "Yield 99");

  await fill("#example-source", editedEnglish);
  await js(`{
    document.querySelector("[data-format]").click();
    const profile = document.querySelector("#playground-profile");
    profile.value = "genesis";
    profile.dispatchEvent(new Event("change", { bubbles: true }));
  }`);
  formatting.desktopFormatStaleEdition = await outcome("Format cancelled by edition change", "Input changed. The previous job was stopped.");
  assert.equal(await sourceValue(), editedEnglish);
  await js(`{
    document.querySelector("[data-format]").click();
    const idle = ["[data-run]", "[data-check]", "[data-format]"].every(selector =>
      document.querySelector(selector).getAttribute("aria-disabled") === "true");
    if (!idle) throw Error("Run, Check and Format must be disabled while formatting");
    document.querySelector("[data-stop]").click();
  }`);
  formatting.desktopFormatStopped = await outcome("Stop formatter", "Stopped.");
  assert.equal(await sourceValue(), editedEnglish);
  await click("[data-format]");
  await recordFormat("desktopAfterFormatStop", formattedEnglish);
  await select("#playground-profile", "evolution");

  await fill("#example-source", 'denominator = 0\nRead denominator\nDisplay "Before division"\nYield 10 / denominator\n');
  await fill("#playground-stdin", "0\n");
  await click("[data-run]");
  runs.desktopRuntimeFault = await outcome("divide by zero", "Runtime error");
  assert.equal(runs.desktopRuntimeFault.stdout, "Before division\n");
  assert.equal(runs.desktopRuntimeFault.stderr, "R002\n");
  assert.match(runs.desktopRuntimeFault.timings, /Exit 1$/);

  const loop = "i = 0\nWhile true do\n    Set i to i + 1\nEnd while\nYield i\n";
  await fill("#example-source", loop);
  await click("[data-run]");
  runs.desktopLoopLimit = await outcome("ordinary loop limit", "Browser limit reached");
  assert.match(runs.desktopLoopLimit.timings, /Run \d+\.\d+ ms/);

  await navigate("architecture/");
  await screenshot("architecture-desktop");
  await navigate("playground/");
  await select("#playground-profile", "evolution");
  await fill("#example-source", loop);
  await focus("[data-stop]");
  const busy = await js(`{
    document.querySelector("[data-run]").click();
    ({ status: document.querySelector("[data-status]").textContent,
      stop: document.querySelector("[data-stop]").getAttribute("aria-disabled") });
  }`);
  assert.match(busy.status, /^(?:Loading browser compiler|Checking and running)/);
  assert.equal(busy.stop, "false");
  await press("Enter", 13);
  runs.desktopStopped = await outcome("Stop button", "Stopped.");
  runs.desktopStopped.previousStatus = busy.status;
  assert.equal(runs.desktopStopped.stdout, "");
  await screenshot("playground-desktop-stopped");
  await click("[data-reset]");
  await click("[data-run]");
  await recordRun("desktopAfterStop", "12\n");

  assert.deepEqual(errors, []);
  assert(requests.every(({ status, route }) => status === 200 || route === "/favicon.ico"), JSON.stringify(requests.filter(({ status }) => status !== 200)));
  for (const [name, contentType] of [["playground-worker.js", "text/javascript"], ["syle-browser.wasm", "application/wasm"]]) {
    assert(requests.some((asset) => asset.route === prefix + "assets/" + name && asset.status === 200 && asset.contentType === contentType));
  }
  const receipt = { home, browser: { ...browserVersion, platform: process.platform, architecture: process.arch },
    mobile: "390×844 viewport and touch emulation in the desktop browser",
    checked: ["mobile navigation", "keyboard tabs", "token and native pipeline details", "successive generation transitions",
      "documentation search", "reduced motion", "touch Run", "all bundled examples", "edited source and reset", "keyboard Run and Check", "source download",
      "keyboard separator and console focus", "UTF-8 diagnostic jump", "runtime fault", "loop work limit", "Stop and rerun",
      "touch Format and Run", "keyboard Format and source selection", "exact bundled canonical source and before/after output",
      "mixed spelling without periods", "existing periods preserved", "idempotent Format", "invalid source and diagnostic preserved",
      "Format input and output limits preserve source", "Format cancelled by edits and edition changes", "Stop Format and recover"],
    screenshots, metrics, runs, formatting, requests, errors };
  await writeFile(join(output, "browser-receipt.json"), JSON.stringify(receipt, null, 2) + "\n");
  console.log("Verified " + metrics.length + " route/viewport combinations and " + receipt.checked.length + " interactive checks.");
} finally {
  socket?.close();
  browser.kill();
  server.close();
}
