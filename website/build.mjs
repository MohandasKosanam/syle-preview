import { execFileSync } from "node:child_process";
import { cp, mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { examples } from "./examples.mjs";
import { pages } from "./content.mjs";

const dir = dirname(fileURLToPath(import.meta.url));
const repo = join(dir, "..");
const dist = join(dir, "dist");
const originalGitHub = "https://github.com/MohandasKosanam/syle-preview";
const github = process.env.SYLE_PUBLIC_REPOSITORY ?? originalGitHub;
if (!/^https:\/\/github\.com\/[A-Za-z0-9-]+\/[A-Za-z0-9_.-]+$/.test(github)) {
  throw new Error("The Syle publication repository must be an HTTPS GitHub repository URL.");
}
const [, owner, repository] = new URL(github).pathname.split("/");
const origin = "https://" + owner.toLowerCase() + ".github.io/" + repository + "/";
const brand = "Syle — Development Preview";
const h = (value) => String(value).replace(/[&<>"']/g, (char) =>
  ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char]);

const code = (source) => source.split("\n").map((line) =>
  line.split(/("(?:[^"\\]|\\.)*"|\b(?:Let|Yield|Function|Return|If|End|Set|Display|While|Import|Read|borrow|returns|then|else|if|exceeds|plus|times|minus|be|Int|Text|Decimal)\b|\b\d+(?:\.\d+)?\b|[+*=>])/
  ).map((part, index) => index % 2 === 0 ? h(part) :
    '<span class="syntax-' + (/^\d/.test(part) ? "number" : /^"/.test(part) ? "string" : "word") + '">' + h(part) + "</span>"
  ).join("")
).join("\n");
const glyph = (value) => '<span aria-hidden="true" class="glyph">' + value + "</span>";
const link = (href, label, css = "") =>
  '<a class="' + h(css) + '" href="' + h(href) + '">' + h(label) + "</a>";
const external = (href, label) =>
  '<a class="text-link" href="' + h(href) + '">' + h(label) + glyph("↗") + "</a>";

const history = (await readFile(join(repo, "docs/progress/SYLE-PROGRESS-HISTORY.tsv"), "utf8"))
  .trim().split(/\r?\n/).slice(1).map((row) => row.split("\t"));
const official = await readFile(join(repo, "docs/progress/SYLE-PROJECT-PROGRESS.md"), "utf8");
const latest = history.at(-1);
const mission = official.match(/\b(\d+)\/100\b/);
const open = official.match(/\b(\d+)\s+open weighted criteria\b|\b(\d+)\s+weighted criteria open\b/);
if (!latest || !mission || !open || !/^\d+$/.test(latest[5]) || !/^\d+$/.test(latest[6])) {
  throw new Error("The approved progress records need review before publication.");
}
const milestones = [...new Map(history.filter((row) => row[4] === "100").map((row) => [row[1], row])).values()].reverse();
const commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim();
const figures = [
  [latest[6] + "%", "Original vision coverage"],
  [latest[5] + "%", "v0.1.0 product readiness"],
  [mission[1] + "/100", "Provisional Mission readiness"],
];
const routes = new Map(pages.map((page) => [page.slug, page]));
const topNav = ["language", "docs", "architecture", "playground", "progress"];

function shell(slug, title, description, inner) {
  const prefix = slug ? "../" : "./";
  const route = slug ? slug + "/" : "";
  const nav = topNav.map((target) =>
    '<a href="' + prefix + target + '/"' + (slug === target ? ' aria-current="page"' : "") + ">" + h(routes.get(target).title) + "</a>"
  ).join("");
  const footer = ["get-started", "docs", "roadmap", "releases", "community"]
    .map((target) => link(prefix + target + "/", routes.get(target).title)).join("");
  return '<!doctype html><html lang="en"><head><meta charset="utf-8">' +
    '<meta name="viewport" content="width=device-width,initial-scale=1">' +
    '<meta name="theme-color" content="#080808"><meta name="description" content="' + h(description) + '">' +
    "<title>" + h(title) + "</title>" +
    '<link rel="canonical" href="' + origin + route + '">' +
    '<link rel="icon" href="' + prefix + 'assets/favicon.png" type="image/png">' +
    '<meta property="og:type" content="website"><meta property="og:site_name" content="Syle">' +
    '<meta property="og:title" content="' + h(title) + '"><meta property="og:description" content="' + h(description) + '">' +
    '<meta property="og:url" content="' + origin + route + '"><meta property="og:image" content="' + origin + 'assets/share.png">' +
    '<meta name="twitter:card" content="summary_large_image">' +
    '<link rel="stylesheet" href="' + prefix + 'assets/ui.css"><script src="' + prefix + 'assets/ui.js" defer></script>' +
    (slug === "playground" ? '<link rel="stylesheet" href="' + prefix + 'assets/playground.css">' +
      '<script type="module" src="' + prefix + 'assets/playground.js?protocol=3"></script>' : "") +
    '</head><body><a class="skip" href="#main">Skip to content</a><header class="site-header">' +
    '<div class="wrap masthead"><a class="wordmark" href="' + prefix + '" aria-label="Syle home">syle.</a>' +
    '<button class="menu-toggle" type="button" aria-controls="site-nav" aria-expanded="false">Menu</button>' +
    '<nav class="site-nav" id="site-nav" aria-label="Primary">' + nav +
    '<a class="nav-source" href="' + github + '">GitHub' + glyph("↗") + "</a></nav></div></header>" +
    '<main id="main">' + inner + '</main><footer class="site-footer"><div class="wrap footer-layout">' +
    '<div><a class="wordmark" href="' + prefix + '" aria-label="Syle home">syle.</a><p>Human expression. Machine precision.</p></div>' +
    '<nav aria-label="Footer">' + footer + '</nav></div><div class="wrap footer-bottom">' +
    "<span>Development Preview</span>" + external(github, "Source on GitHub") + "</div></footer></body></html>";
}

function proofCards() {
  return '<div class="figures">' + figures.map(([value, label]) =>
    '<div class="figure"><strong>' + h(value) + "</strong><span>" + h(label) + "</span></div>").join("") + "</div>";
}

function codeDemo() {
  const pair = examples.slice(0, 2);
  const tabs = pair.map(({ id, title }, index) =>
    '<button id="tab-' + id + '" type="button" role="tab" aria-controls="code-' + id +
    '" aria-selected="' + (index === 0) + '"' + (index ? ' tabindex="-1"' : "") + ">" + h(title) + "</button>"
  ).join("");
  const panels = pair.map(({ id, source, output }, index) =>
    '<div class="code-pane" id="code-' + id + '" role="tabpanel" aria-labelledby="tab-' + id + '"' +
    (index ? " hidden" : "") + ' tabindex="0"><div class="code-lines">' +
    '<span class="line-numbers" aria-hidden="true">' + source.trimEnd().split("\n").map((_, i) => i + 1).join("\n") +
    '</span><pre><code>' + code(source.trimEnd()) + '</code></pre></div><div class="code-output">' +
    '<span><i class="status-dot" aria-hidden="true"></i> Recorded Windows output</span><output>' + h(output.trimEnd()) +
    '</output></div></div>').join("");
  return '<div class="demo" data-tabs><div class="demo-head"><span class="file-icon" aria-hidden="true">◆</span>' +
    '<span>first-program.syl</span><span class="demo-edition">Genesis</span></div>' +
    '<div class="demo-tabs" role="tablist" aria-label="Equivalent source forms">' + tabs + "</div>" + panels + "</div>";
}

const pipeline = [
  ["Source", "Choose an edition. Approved English phrases and symbols follow explicit grammar rules."],
  ["Parse", "Scan source into tokens and assemble expressions with original byte spans."],
  ["Analyze", "Resolve names and check types, ownership, borrowing, and explicit authority."],
  ["Canonical IR", "Translate each supported spelling into the same typed operations where the rules define equivalence."],
  ["Native", "Validate the IR, generate machine code with Cranelift, and link the Windows x64 runtime."],
];

const stageExamples = [
  ["Source", ["Yield 7 plus 5"]],
  ["Tokens and source byte ranges", ["Yield 0–5", "7 6–7", "plus 8–12", "5 13–14"]],
  ["Checked types", ["7 : Int", "5 : Int", "7 plus 5 : Int"]],
  ["Canonical operations", ["Int(7)", "Int(5)", "Add", "Yield"]],
  ["Recorded Windows P64 observation", ["stdout: 12 + LF", "stderr: empty", "exit: 0"]],
];
const generations = [
  ["G0", "The frozen starting toolchain produced the first scoped successor.", ["Starting cohort", ["G0 compiler", "G1 typed IR"]]],
  ["G1", "Fresh G1 executables processed the compiler sources to produce G2 inputs.", ["First successor", ["G1 compiler", "G2 typed IR"]]],
  ["G2", "Fresh G2 executables produced the scoped G3 inputs.", ["Second successor", ["G2 compiler", "G3 typed IR"]]],
  ["G3", "G3 reprocessed the complete scoped compiler sources and reproduced its own typed IR at both semantic widths.", ["Verified fixed point", ["G3 compiler", "Exact typed IR", "P32 and P64"]]],
];

function pipelineDiagram({ steps = pipeline, id = "pipeline", details } = {}) {
  const first = details?.[0];
  return '<div class="pipeline" data-pipeline><ol>' + steps.map(([name, detail], index) =>
    '<li><button type="button" aria-controls="' + id + '-detail" aria-pressed="' + (index === 0) +
    '" data-detail="' + h(detail) + '"' + (details ? ' data-stage="' + h(JSON.stringify(details[index])) + '"' : "") +
    '><span class="pipeline-mark" aria-hidden="true"></span>' +
    h(name) + "</button></li>"
  ).join("") + '</ol><p id="' + id + '-detail" aria-live="polite">' + h(steps[0][1]) + "</p>" +
    (first ? '<div class="stage-preview" aria-live="polite"><span data-stage-title>' + h(first[0]) +
      '</span><div data-stage-values>' + first[1].map((item) => "<code>" + h(item) + "</code>").join("") + "</div></div>" : "") + "</div>";
}

function architectureDemos() {
  return pipelineDiagram({ details: stageExamples }) +
    '<section class="generations" aria-labelledby="generation-title"><h2 id="generation-title">Successive self-rebuilds</h2>' +
    '<p>Step through the bounded SYL-045 generation chain. Each successor used the preceding compiler cohort.</p>' +
    pipelineDiagram({ steps: generations, id: "generations", details: generations.map((stage) => stage[2]) }) + "</section>";
}

function home() {
  const columns = [
    ["Formally defined English", "Use readable phrases where they clarify intent. The selected grammar gives each expression a precise interpretation.", "language/"],
    ["Checks before execution", "Static typing, explicit ownership, and checked borrowing help catch invalid operations before code runs.", "docs/"],
    ["Offline native compilation", "Build for Windows x64 with the supported toolchain. Core execution uses no AI model, cloud API, or network connection.", "architecture/"],
  ];
  return '<section class="hero"><div class="hero-field" aria-hidden="true"></div><div class="wrap hero-layout">' +
    '<div class="hero-text"><div class="preview"><i class="status-dot" aria-hidden="true"></i> Development Preview</div>' +
    '<h1>Write what <br>you mean.<br><span>Compile it.</span></h1><p>' +
    'Syle is a deterministic programming language for controlled English, mathematical expressions, and conventional code.</p>' +
    '<div class="hero-actions"><a class="button primary" href="./get-started/">Get started ' + glyph("↗") +
    '</a><a class="button secondary" href="./language/">Explore the language ' + glyph("→") + '</a></div></div>' +
    '<div class="hero-demo">' + codeDemo() + '</div></div><div class="wrap hero-note">' +
    '<span>Windows x64 native target</span><span>Offline compiler and runtime</span><span>Open development</span>' +
    '</div></section><section class="light"><div class="wrap feature-section">' +
    '<div class="section-intro"><span class="eyebrow">THE LANGUAGE</span><h2>One meaning.<br>More ways to express it.</h2>' +
    '<p>Choose the spelling that fits the job. Where the grammar defines equivalent forms, the compiler gives them the same meaning.</p></div>' +
    '<div class="feature-grid">' + columns.map(([heading, detail, url], index) =>
      '<article><span class="feature-icon mark-' + index + '" aria-hidden="true"></span><h3>' + h(heading) + '</h3><p>' +
      h(detail) + '</p><a class="text-link" href="./' + url + '">Learn more ' + glyph("→") + "</a></article>"
    ).join("") + "</div></div></section>" +
    '<section class="wrap home-section"><div class="section-intro"><span class="eyebrow">ARCHITECTURE</span>' +
    '<h2>A compiler with<br>visible boundaries.</h2><p>Follow the path from source text to a native executable.</p></div>' +
    pipelineDiagram() + '<a class="text-link" href="./architecture/">Explore the compiler ' + glyph("→") + "</a></section>" +
    '<section class="wrap home-section progress-section"><div class="section-intro"><span class="eyebrow">PROJECT PROGRESS</span>' +
    '<h2>Development in the open.</h2><p>Readiness follows the project’s weighted evidence ledger.</p></div>' +
    proofCards() + '<a class="text-link" href="./progress/">Review milestones and blockers ' + glyph("→") + "</a></section>";
}

function playground() {
  const first = examples[0];
  const data = JSON.stringify(examples.map(({ id, title, edition, source, stdin = "" }) =>
    ({ id, title, profile: edition, source, stdin }))).replace(/</g, "\\u003c");
  return '<section class="playground" data-playground aria-label="Browser workspace">' +
    '<div class="playground-toolbar"><div class="playground-options">' +
    '<label for="example-choice">Example<select id="example-choice">' +
    examples.map(({ id, title }) => '<option value="' + h(id) + '">' + h(title) + "</option>").join("") +
    '</select></label><label for="playground-profile">Edition<select id="playground-profile">' +
    '<option value="genesis"' + (first.edition === "genesis" ? ' selected' : "") + '>Genesis</option>' +
    '<option value="evolution"' + (first.edition === "evolution" ? ' selected' : "") + '>Evolution</option>' +
    '</select></label></div><div class="playground-actions">' +
    '<button class="button primary" type="button" data-run disabled aria-keyshortcuts="Control+Enter Meta+Enter">Run</button>' +
    '<button class="button secondary" type="button" data-check disabled aria-keyshortcuts="Control+Shift+Enter Meta+Shift+Enter">Check</button>' +
    '<button class="button secondary" type="button" data-format disabled aria-keyshortcuts="Control+Alt+Enter Meta+Alt+Enter">Format</button>' +
    '<button class="button secondary" type="button" data-stop disabled aria-keyshortcuts="Escape">Stop</button>' +
    '</div></div><div class="playground-panels">' +
    '<section class="playground-pane source-pane" id="source-pane" aria-labelledby="source-heading">' +
    '<div class="playground-pane-head"><h2 id="source-heading"><label for="example-source">Source</label></h2>' +
    '<div class="playground-source-actions"><button type="button" data-reset disabled>Reset example</button>' +
    '<button type="button" data-download disabled>Download .syl</button></div></div>' +
    '<div class="playground-editor"><pre data-line-numbers aria-hidden="true"></pre><div class="playground-editable">' +
    '<pre data-highlight aria-hidden="true"></pre><textarea id="example-source" spellcheck="false" autocapitalize="off" ' +
    'autocomplete="off" autocorrect="off" wrap="off" aria-describedby="playground-shortcuts">\n' + h(first.source) +
    '</textarea></div></div></section>' +
    '<div class="playground-divider" data-divider role="separator" tabindex="0" aria-label="Resize source pane" ' +
    'aria-controls="source-pane" aria-orientation="vertical" aria-valuemin="30" aria-valuemax="70" aria-valuenow="56"></div>' +
    '<section class="playground-pane console-pane" aria-labelledby="console-heading">' +
    '<div class="playground-pane-head"><h2 id="console-heading">Console</h2>' +
    '<p data-status role="status">Loading browser workspace…</p></div>' +
    '<div class="playground-terminal"><div class="playground-diagnostic" data-diagnostic hidden>' +
    '<p><code data-diagnostic-code></code> <span data-diagnostic-message></span></p>' +
    '<button type="button" data-diagnostic-jump></button><p class="playground-byte-span" data-diagnostic-bytes></p></div>' +
    '<div class="playground-stream"><h3 id="stdout-heading">Standard output <span>stdout</span></h3>' +
    '<pre data-stdout aria-labelledby="stdout-heading" tabindex="0"></pre></div>' +
    '<div class="playground-stream"><h3 id="stderr-heading">Standard error <span>stderr</span></h3>' +
    '<pre data-stderr aria-labelledby="stderr-heading" tabindex="0"></pre></div></div>' +
    '<div class="playground-input"><label for="playground-stdin">Standard input <span>stdin</span></label>' +
    '<textarea id="playground-stdin" rows="2" spellcheck="false" autocapitalize="off" autocomplete="off" ' +
    'autocorrect="off" aria-describedby="playground-input-note">\n' + h(first.stdin ?? "") + '</textarea>' +
    '<p id="playground-input-note">Enter any input before running. Evolution supports console reads.</p></div></section></div>' +
    '<div class="playground-footer"><p id="playground-shortcuts"><kbd>Ctrl</kbd> or <kbd>⌘</kbd> + <kbd>Enter</kbd> to run, ' +
    'add <kbd>Shift</kbd> to check or <kbd>Alt</kbd> to format. <kbd>Esc</kbd> stops an active job.</p><p data-timings></p></div>' +
    '<noscript><p>Enable JavaScript to format, check or run code in this workspace.</p></noscript>' +
    '<script type="application/json" data-examples>' + data + "</script></section>";
}

const key = (heading) => heading.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
function sectionPaths(page) {
  return page.sections.map(({ heading }) => [key(heading), heading]);
}
function docsSearch() {
  return '<div class="docs-search"><label for="doc-search">Search documentation</label>' +
    '<input type="search" id="doc-search" placeholder="Try ownership, Decimal, or diagnostics" autocomplete="off">' +
    '<p id="search-status" aria-live="polite"></p><ul id="search-results" aria-label="Search results" hidden></ul></div>';
}
function progressDetails() {
  return '<section class="progress-details" aria-label="Official progress">' + proofCards() +
    '<p class="muted">' + h(open[1] ?? open[2]) + ' weighted criteria remain open. Snapshot dated ' + h(latest[0]) +
    ' UTC. Website publication does not change the engineering score.</p><h2>Verified engineering milestones</h2><ol class="timeline">' +
    milestones.slice(0, 8).map((row) => '<li><span>' + h(row[1]) + '</span><strong>' +
      h(row[7].toLowerCase().replaceAll("_", " ")) + '</strong><time datetime="' + h(row[0]) + '">' +
      h(row[0]) + '</time></li>').join("") + "</ol></section>";
}
function article(page) {
  const extras = ({ architecture: architectureDemos, playground, docs: docsSearch, progress: progressDetails })[page.slug];
  const paths = sectionPaths(page);
  const body = page.sections.map((section, index) =>
    '<section id="' + h(paths[index][0]) + '" class="article-section"><h2>' + h(section.heading) + "</h2>" +
    String(section.text).split(/\n\n/).map((paragraph) => "<p>" + h(paragraph) + "</p>").join("") +
    (section.code ? '<pre class="standalone-code"><code>' + code(section.code) + "</code></pre>" : "") +
    (section.links?.length ? '<ul class="article-links">' + section.links.map(({ label, href }) => {
      const destination = href === originalGitHub || href.startsWith(originalGitHub + "/")
        ? github + href.slice(originalGitHub.length) : href;
      return "<li>" + (destination.startsWith("https:") ? external(destination, label) : link(destination, label, "text-link")) + "</li>";
    }).join("") + "</ul>" : "") + "</section>"
  ).join("");
  return '<div class="wrap article"><div class="article-hero"><a class="breadcrumb" href="../">Syle</a>' +
    '<span class="breadcrumb-separator" aria-hidden="true">/</span><span class="breadcrumb">' + h(page.kicker || "Development Preview") +
    '</span><h1>' + h(page.heading) + '</h1><p>' + h(page.intro) + '</p></div>' + (extras ? extras() : "") +
    '<div class="article-layout"><nav class="article-toc" aria-label="On this page"><strong>On this page</strong><ul>' +
    paths.map(([id, name]) => '<li>' + link("#" + id, name) + "</li>").join("") + "</ul></nav><div>" + body +
    (page.slug === "releases" ? '<p class="muted release-sha">Site source: <a href="' + github + '/commit/' + commit + '">' + commit.slice(0, 12) + "</a></p>" : "") +
    "</div></div></div>";
}

const browserWasm = process.env.SYLE_BROWSER_WASM_PATH;
if (!browserWasm || !isAbsolute(browserWasm)) {
  throw new Error("SYLE_BROWSER_WASM_PATH must be the absolute path to the built browser compiler.");
}
await mkdir(join(dist, "assets"), { recursive: true });
for (const asset of ["ui.css", "ui.js", "favicon.png", "share.png", "playground.js", "playground.css", "playground-worker.js"]) {
  await cp(join(dir, "assets", asset), join(dist, "assets", asset));
}
await cp(browserWasm, join(dist, "assets", "syle-browser.wasm"));
const description = "Syle is a deterministic programming language for controlled English, mathematical expressions, and conventional code.";
await writeFile(join(dist, "index.html"), shell("", brand, description, home()));
const search = [];
for (const page of pages) {
  await mkdir(join(dist, page.slug), { recursive: true });
  await writeFile(join(dist, page.slug, "index.html"), shell(page.slug, page.title + " | Syle", page.description, article(page)));
  for (const [index, section] of page.sections.entries()) {
    search.push({ title: section.heading, page: page.title, text: section.text, url: "../" + page.slug + "/#" + sectionPaths(page)[index][0] });
  }
}
await writeFile(join(dist, "search.json"), JSON.stringify(search) + "\n");
await writeFile(join(dist, ".nojekyll"), "");
await writeFile(join(dist, "robots.txt"), "User-agent: *\nAllow: /\nSitemap: " + origin + "sitemap.xml\n");
await writeFile(join(dist, "sitemap.xml"), '<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">' +
  ["", ...pages.map(({ slug }) => slug + "/")].map((route) => "<url><loc>" + origin + route + "</loc></url>").join("") + "</urlset>\n");
console.log("Built " + (pages.length + 1) + " Syle pages from " + commit.slice(0, 12));
