document.documentElement.classList.add("js");

const menu = document.querySelector(".menu-toggle");
const nav = document.getElementById("site-nav");
menu?.addEventListener("click", () => {
  const opened = nav.toggleAttribute("data-open");
  menu.setAttribute("aria-expanded", String(opened));
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && nav.hasAttribute("data-open")) {
    nav.removeAttribute("data-open");
    menu.setAttribute("aria-expanded", "false");
    menu.focus();
  }
});

for (const widget of document.querySelectorAll("[data-tabs]")) {
  const tabs = Array.from(widget.querySelectorAll('[role="tab"]'));
  const select = (chosen, focus = false) => {
    for (const tab of tabs) {
      const active = chosen === tab;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
      document.getElementById(tab.getAttribute("aria-controls")).hidden = !active;
    }
    if (focus) chosen.focus();
  };
  for (const [index, tab] of tabs.entries()) {
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", (event) => {
      let target;
      if (event.key === "ArrowLeft") target = tabs[(index - 1 + tabs.length) % tabs.length];
      if (event.key === "ArrowRight") target = tabs[(index + 1) % tabs.length];
      if (event.key === "Home") target = tabs[0];
      if (event.key === "End") target = tabs.at(-1);
      if (target) {
        event.preventDefault();
        select(target, true);
      }
    });
  }
}

for (const widget of document.querySelectorAll("[data-pipeline]")) {
  const buttons = widget.querySelectorAll("button[data-detail]");
  const description = widget.querySelector("p");
  const title = widget.querySelector("[data-stage-title]");
  const values = widget.querySelector("[data-stage-values]");
  for (const button of buttons) {
    button.addEventListener("click", () => {
      for (const step of buttons) step.setAttribute("aria-pressed", String(step === button));
      description.textContent = button.dataset.detail;
      if (title && values) {
        const [caption, items] = JSON.parse(button.dataset.stage);
        title.textContent = caption;
        values.replaceChildren(...items.map((item) => {
          const code = document.createElement("code");
          code.textContent = item;
          return code;
        }));
      }
    });
  }
}

const playground = document.querySelector("[data-playground]");
if (playground) {
  const examples = new Map(JSON.parse(playground.querySelector("[data-examples]").textContent)
    .map((example) => [example.id, example]));
  const selector = playground.querySelector("select");
  const field = playground.querySelector("textarea");
  const notice = playground.querySelector("[data-edit-note]");
  const output = playground.querySelector("[data-output]");
  const label = playground.querySelector("[data-output-title]");
  function reconcile() {
    const example = examples.get(selector.value);
    const changed = field.value !== example.source;
    notice.hidden = !changed;
    label.hidden = changed;
    output.hidden = changed;
    output.textContent = changed ? "" : example.output;
  }
  function load() {
    field.value = examples.get(selector.value).source;
    reconcile();
  }
  selector.addEventListener("change", load);
  playground.querySelector("[data-reset]").addEventListener("click", load);
  field.addEventListener("input", reconcile);
  reconcile();
}

const search = document.getElementById("doc-search");
if (search) {
  const status = document.getElementById("search-status");
  const results = document.getElementById("search-results");
  let index;
  let request = 0;
  search.addEventListener("input", async () => {
    const inputNumber = ++request;
    const words = search.value.toLowerCase().trim().split(/\s+/).filter(Boolean);
    results.replaceChildren();
    results.hidden = true;
    status.textContent = "";
    if (!words.length) return;
    status.textContent = "Loading documentation index…";
    try {
      index ??= fetch("../search.json").then((response) => {
        if (!response.ok) throw new Error("search index unavailable");
        return response.json();
      });
      const entries = await index;
      if (inputNumber !== request) return;
      const matches = entries.filter(({ title, page, text }) => {
        const haystack = (title + " " + page + " " + text).toLowerCase();
        return words.every((word) => haystack.includes(word));
      });
      status.textContent = matches.length ? matches.length + " results. Showing up to 12." : "No matches. Try a different term.";
      for (const { title, page, url } of matches.slice(0, 12)) {
        const item = document.createElement("li");
        const destination = document.createElement("a");
        const category = document.createElement("span");
        destination.href = url;
        destination.textContent = title;
        category.textContent = page;
        item.append(destination, category);
        results.append(item);
      }
      results.hidden = !results.childElementCount;
    } catch {
      index = undefined;
      if (inputNumber === request) status.textContent = "Search is unavailable. The documentation links still work.";
    }
  });
}

if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches && "IntersectionObserver" in window) {
  const observer = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) {
        entry.target.removeAttribute("data-pending");
        observer.unobserve(entry.target);
      }
    }
  }, { threshold: .12 });
  document.documentElement.classList.add("motion");
  for (const section of document.querySelectorAll(".home-section .section-intro")) {
    section.setAttribute("data-pending", "");
    observer.observe(section);
  }
}
