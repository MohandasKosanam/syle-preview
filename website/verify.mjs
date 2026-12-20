import { readFile, readdir, stat } from "node:fs/promises";
import { dirname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { pages } from "./content.mjs";

const dist = join(dirname(fileURLToPath(import.meta.url)), "dist");
const routes = ["", ...pages.map((page) => page.slug + "/")];
const base = new URL("https://local.invalid/syle-preview/");
const routeFiles = new Map();
const assets = new Map();
const report = [];
const assetNames = [
  "favicon.png", "share.png", "ui.css", "ui.js",
  "playground.css", "playground.js", "playground-worker.js", "syle-browser.wasm",
];
const rootNames = ["index.html", "robots.txt", "search.json", "sitemap.xml", ".nojekyll", "assets", ...pages.map(({ slug }) => slug)];
function verify(condition, message) {
  if (!condition) throw new Error(message);
}
async function checked(file) {
  const real = resolve(dist, file);
  verify(real.startsWith(dist + sep), "File escaped the site output: " + file);
  const bytes = await readFile(real);
  report.push([file, bytes.length, createHash("sha256").update(bytes).digest("hex")]);
  return bytes;
}
function sameFiles(actual, expected, label) {
  verify(JSON.stringify([...actual].sort()) === JSON.stringify([...expected].sort()), "Unexpected output in " + label);
}
sameFiles(await readdir(dist), rootNames, "website root");
sameFiles(await readdir(join(dist, "assets")), assetNames, "assets");
for (const name of assetNames) assets.set("assets/" + name, await checked("assets/" + name));
const wasmData = assets.get("assets/syle-browser.wasm").toString("latin1");
const hostPath = /[A-Z]:[\\/]+(?:Users|Documents and Settings)[\\/]|\/(?:home|Users)\/[^/\0\r\n]+\/|\/root\/\.(?:rustup|cargo)\//i;
verify(!hostPath.test(wasmData), "Browser Wasm contains a host user-profile path");
for (const route of routes) {
  if (route) sameFiles(await readdir(join(dist, route)), ["index.html"], route);
  const file = route + "index.html";
  const html = (await checked(file)).toString("utf8");
  const ids = Array.from(html.matchAll(/\bid="([^"]+)"/g), (match) => match[1]);
  verify(new Set(ids).size === ids.length, "Duplicate ID in " + file);
  verify(/<html lang="en">/.test(html) && /<title>.+<\/title>/.test(html) && /<main id="main">/.test(html),
    "Missing page landmarks or metadata in " + file);
  verify(Array.from(html.matchAll(/<h1\b/g)).length === 1, "Expected one page heading in " + file);
  verify(!/\b(?:OneDrive|AppData|protected scratch|LOCALAPPDATA)\b|[A-Za-z]:\\Users\\|refs\/codex\//i.test(html),
    "Private metadata in " + file);
  routeFiles.set(route, { html, ids: new Set(ids) });
}
const external = new Set();
let checkedLinks = 0;
function localLink(href, from) {
  const url = new URL(href.replaceAll("&amp;", "&"), new URL(from, base));
  verify(url.protocol === "https:", "Unsupported link protocol: " + href);
  if (url.origin !== base.origin) {
    external.add(url.href);
    return;
  }
  verify(url.pathname.startsWith(base.pathname), "Local link escapes the project base: " + href);
  const target = url.pathname.slice(base.pathname.length);
  if (assets.has(target)) return;
  const page = routeFiles.get(target);
  verify(page, "Broken local link from " + from + " to " + href);
  verify(!url.hash || page.ids.has(decodeURIComponent(url.hash.slice(1))), "Broken local anchor: " + href);
  checkedLinks += 1;
}
for (const [route, { html }] of routeFiles) {
  for (const match of html.matchAll(/\b(?:href|src)="([^"]+)"/g)) localLink(match[1], route);
}
const entries = JSON.parse(await checked("search.json"));
for (const entry of entries) localLink(entry.url, "docs/");
const favicon = assets.get("assets/favicon.png");
const share = assets.get("assets/share.png");
verify(favicon.readUInt32BE(16) === 64 && favicon.readUInt32BE(20) === 64, "Invalid favicon size");
verify(share.readUInt32BE(16) === 1200 && share.readUInt32BE(20) === 630, "Invalid social image size");
for (const name of [".nojekyll", "robots.txt", "sitemap.xml"]) await checked(name);
const pageBytes = (await stat(join(dist, "index.html"))).size + assets.get("assets/ui.css").length + assets.get("assets/ui.js").length;
verify(pageBytes < 70_000, "Home HTML, CSS and JS exceed 70 KB uncompressed");
console.log(JSON.stringify({ pages: routeFiles.size, localLinks: checkedLinks, externalLinks: external.size, searchEntries: entries.length, pageBytes, files: report }, null, 2));
