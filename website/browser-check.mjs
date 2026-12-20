import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFile, mkdtemp, mkdir, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, resolve, sep, extname } from "node:path";
import { setTimeout } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const [chromium, outputDir] = process.argv.slice(2);
assert(chromium && outputDir, "Usage: node website/browser-check.mjs <Chromium executable> <screenshot directory>");
const prefix = "/syle-preview/";
const dist = join(dirname(fileURLToPath(import.meta.url)), "dist");
const output = resolve(outputDir);
await mkdir(output, { recursive: true });
const profile = await mkdtemp(join(tmpdir(), "syle-browser-check-"));
const media = { ".css": "text/css", ".html": "text/html", ".js": "text/javascript", ".json": "application/json", ".png": "image/png" };
const requests = [];
const server = createServer(async (req, res) => {
  const route = new URL(req.url, "http://localhost").pathname;
  const target = resolve(dist, route.slice(prefix.length), route.endsWith("/") ? "index.html" : "");
  const allowed = route.startsWith(prefix) && target.startsWith(dist + sep) && !route.includes("..");
  const data = allowed ? await readFile(target).catch(() => null) : null;
  requests.push({ route, status: data ? 200 : 404 });
  res.writeHead(data ? 200 : 404, { "Content-Type": media[extname(target)] ?? "text/plain" });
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
  }
  await send("Page.enable");
  await send("Runtime.enable");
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
  await navigate("playground/");
  assert(await js("const area = document.getElementById('example-source'); area.value += ' edit'; area.dispatchEvent(new Event('input')); document.querySelector('[data-output]').hidden && !document.querySelector('[data-edit-note]').hidden"));
  assert(await js("document.querySelector('[data-reset]').click(); !document.querySelector('[data-output]').hidden && document.querySelector('[data-output]').textContent === '12\\n'"));
  await screenshot("playground-mobile");
  await send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 1000, deviceScaleFactor: 1, mobile: false });
  await navigate("architecture/");
  await screenshot("architecture-desktop");
  assert.deepEqual(errors, []);
  assert(requests.every(({ status, route }) => status === 200 || route === "/favicon.ico"), JSON.stringify(requests.filter(({ status }) => status !== 200)));
  const receipt = { home, screenshots: ["home-desktop", "home-tablet", "home-mobile", "documentation-mobile", "playground-mobile", "architecture-desktop"],
    checked: ["mobile navigation", "keyboard tabs", "token and native pipeline details", "successive generation transitions", "documentation search", "playground edit and reset", "reduced motion"],
    metrics, requests, errors };
  await writeFile(join(output, "browser-receipt.json"), JSON.stringify(receipt, null, 2) + "\n");
  console.log("Verified " + metrics.length + " route/viewport combinations and " + receipt.checked.length + " interactive checks.");
} finally {
  socket?.close();
  browser.kill();
  server.close();
}
