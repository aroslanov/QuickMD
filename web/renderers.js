// QuickMD renderer registry. Engines (KaTeX, highlight.js) are vendored locally
// and loaded lazily: a document only pays for the renderers it actually uses.
// Every async pass carries the document render token, so results for a
// replaced document can never paint.
"use strict";

const QuickRenderers = (() => {
  let token = 0;
  const loadedScripts = new Set();
  let katexPromise = null;
  let hljsPromise = null;

  // Languages bundled inside highlight.min.js (the v11 "common" set).
  const CORE_LANGS = new Set([
    "bash", "c", "cpp", "csharp", "css", "diff", "go", "graphql", "ini", "java",
    "javascript", "json", "kotlin", "less", "lua", "makefile", "markdown",
    "objectivec", "perl", "php", "php-template", "plaintext", "python",
    "python-repl", "r", "ruby", "rust", "scss", "shell", "sql", "swift",
    "typescript", "vbnet", "wasm", "xml", "yaml",
  ]);
  // Extra grammar scripts, keyed by canonical id (loaded on first use).
  const LANG_SCRIPTS = {
    glsl: "vendor/hljs/glsl.min.js",
    powershell: "vendor/hljs/powershell.min.js",
    dockerfile: "vendor/hljs/dockerfile.min.js",
    toml: "vendor/hljs/quickmd-extra.js",
    batch: "vendor/hljs/quickmd-extra.js",
    hlsl: "vendor/hljs/quickmd-extra.js",
    wgsl: "vendor/hljs/quickmd-extra.js",
  };
  const ALIASES = {
    js: "javascript", mjs: "javascript", jsx: "javascript",
    ts: "typescript", tsx: "typescript",
    py: "python", rs: "rust", cs: "csharp", cxx: "cpp", "c++": "cpp",
    sh: "bash", shell: "bash", zsh: "bash",
    ps1: "powershell", pwsh: "powershell",
    yml: "yaml", html: "xml", htm: "xml",
    md: "markdown", patch: "diff", udiff: "diff",
    docker: "dockerfile", bat: "batch", cmd: "batch",
    cuda: "cpp", // nvcc kernels are C++; partial, documented
  };

  function loadScript(src) {
    if (loadedScripts.has(src)) return Promise.resolve();
    loadedScripts.add(src);
    return new Promise((resolve, reject) => {
      const s = document.createElement("script");
      s.src = src;
      s.onload = () => resolve();
      s.onerror = () => {
        loadedScripts.delete(src);
        reject(new Error("failed to load " + src));
      };
      document.head.appendChild(s);
    });
  }

  function ensureHighlight() {
    if (!hljsPromise) hljsPromise = loadScript("vendor/hljs/highlight.min.js");
    return hljsPromise;
  }

  function ensureLanguage(lang) {
    const script = LANG_SCRIPTS[lang];
    return script ? loadScript(script) : Promise.resolve();
  }

  function ensureKatex() {
    if (!katexPromise) katexPromise = loadScript("vendor/katex/katex.min.js");
    return katexPromise.then(() => window.katex);
  }

  function canonicalLang(raw) {
    const l = (raw || "").toLowerCase().trim();
    if (!l) return null;
    return ALIASES[l] || l;
  }

  function knownLanguage(lang) {
    return CORE_LANGS.has(lang) || Object.prototype.hasOwnProperty.call(LANG_SCRIPTS, lang);
  }

  // Wrap a fenced block in a chrome bar with language label + copy button.
  // Copy uses the text captured here, before any renderer mutates the node.
  function addChrome(code) {
    const pre = code.parentElement;
    if (!pre || !pre.parentElement || pre.parentElement.classList.contains("quickmd-codeblock")) return;
    const original = code.textContent;
    const wrap = document.createElement("div");
    wrap.className = "quickmd-codeblock";
    const bar = document.createElement("div");
    bar.className = "codebar";
    const label = document.createElement("span");
    label.className = "codelang";
    label.textContent = code.getAttribute("data-lang") || "code";
    const copy = document.createElement("button");
    copy.type = "button";
    copy.className = "copybtn";
    copy.textContent = "Copy";
    copy.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(original);
        copy.textContent = "Copied";
      } catch (e) {
        copy.textContent = "Use Ctrl+C";
      }
      setTimeout(() => { copy.textContent = "Copy"; }, 1200);
    });
    bar.append(label, copy);
    pre.replaceWith(wrap);
    wrap.append(bar, pre);
  }

  async function upgradeCode(root, tok) {
    const codes = Array.from(root.querySelectorAll("pre > code[data-lang]"));
    const toHighlight = [];
    for (const code of codes) {
      const lang = canonicalLang(code.getAttribute("data-lang"));
      if (lang && DIAGRAM_LANGS[lang]) continue; // diagrams get their own card
      addChrome(code);
      if (code.hasAttribute("data-math-style")) continue; // math fences: KaTeX pass
      if (lang && knownLanguage(lang)) toHighlight.push([code, lang]);
    }
    if (!toHighlight.length) return;
    try {
      await ensureHighlight();
      for (const lang of new Set(toHighlight.map(([, l]) => l))) await ensureLanguage(lang);
    } catch (e) {
      return; // engine unavailable: blocks stay plain, chrome remains
    }
    if (tok !== token) return;
    for (const [code, lang] of toHighlight) {
      try {
        const res = window.hljs.highlight(code.textContent, { language: lang, ignoreIllegals: true });
        code.innerHTML = res.value;
        code.classList.add("hljs");
      } catch (e) {
        /* leave plain */
      }
    }
  }

  async function upgradeMath(root, tok) {
    const els = Array.from(root.querySelectorAll("[data-math-style]"));
    if (!els.length) return;
    let katex;
    try {
      katex = await ensureKatex();
    } catch (e) {
      return; // KaTeX unavailable: raw TeX stays visible (pre-styled monospace)
    }
    if (tok !== token) return;
    for (const el of els) {
      try {
        katex.render(el.textContent, el, {
          displayMode: el.getAttribute("data-math-style") === "display",
          throwOnError: false,
        });
        el.classList.add("math-rendered");
      } catch (e) {
        /* malformed TeX: raw source stays */
      }
    }
  }

  // ===== Diagrams: Mermaid (v10 UMD) + Graphviz (viz.js full asm.js) =====
  const DIAGRAM_LANGS = { mermaid: "mermaid", dot: "graphviz", graphviz: "graphviz" };
  const MAX_DIAGRAMS = 50;
  const diagramCache = new Map();
  let mermaidPromise = null;
  let vizPromise = null;

  function ensureMermaid() {
    if (!mermaidPromise) mermaidPromise = loadScript("vendor/mermaid/mermaid.min.js");
    return mermaidPromise.then(() => window.mermaid);
  }

  function ensureViz() {
    if (!vizPromise) {
      // viz.js defines the Viz constructor; full.render.js attaches the
      // Graphviz renderer to it. Both files are required.
      vizPromise = loadScript("vendor/graphviz/viz.js").then(() =>
        loadScript("vendor/graphviz/full.render.js")
      );
    }
    return vizPromise.then(() => window.Viz);
  }

  function isDark() {
    const t = document.documentElement.getAttribute("data-theme");
    if (t === "dark") return true;
    if (t === "light") return false;
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  }

  async function renderMermaid(src, tok) {
    const m = await ensureMermaid();
    if (tok !== token) return null;
    // strict: labels are sanitized and clicks inside diagrams are disabled
    m.initialize({ startOnLoad: false, securityLevel: "strict", theme: isDark() ? "dark" : "default" });
    const id = "qmd-mmd-" + Math.random().toString(36).slice(2);
    const { svg } = await m.render(id, src);
    return svg;
  }

  async function renderGraphviz(src, tok) {
    const Viz = await ensureViz();
    if (tok !== token) return null;
    const viz = new Viz();
    const el = await viz.renderSVGElement(src, { engine: "dot" });
    return el.outerHTML;
  }

  function renderDiagram(kind, src, tok) {
    if (kind === "mermaid") return renderMermaid(src, tok);
    return renderGraphviz(src, tok);
  }

  // mermaid.render() returns an SVG whose width is 100% and whose intrinsic
  // size lives in inline styles; as a replaced element it would fill the
  // card and scale up. Pin intrinsic size from the viewBox so CSS max-width
  // can only shrink it.
  function fixSvgSize(svg) {
    const vb = svg && svg.viewBox && svg.viewBox.baseVal;
    if (!vb || !vb.width) return;
    if (!svg.getAttribute("width")) svg.setAttribute("width", vb.width);
    if (!svg.getAttribute("height")) svg.setAttribute("height", vb.height);
  }

  // The app CSP (style-src 'self') drops parser-inserted style attributes and
  // <style> blocks, which would strip mermaid's sizing and theme fills.
  // Re-apply them through CSSOM and adopted stylesheets — CSP permits those
  // because they are not markup-inserted styles. Verified in a harness with
  // the same CSP: diagram renders 43x215 instead of stretching to 1187x5996.
  function decsp(root) {
    if (!root) return;
    const els = root.matches("[style]")
      ? [root].concat(Array.prototype.slice.call(root.querySelectorAll("[style]")))
      : root.querySelectorAll("[style]");
    for (const el of els) el.style.cssText = el.getAttribute("style");
    for (const st of document.querySelectorAll("style")) {
      try {
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(st.textContent);
        document.adoptedStyleSheets = document.adoptedStyleSheets.concat([sheet]);
        st.remove();
      } catch (e) {
        /* unparseable style: drop it, diagram keeps default colors */
      }
    }
  }

  function downloadDataUri(dataUri, name) {
    const a = document.createElement("a");
    a.href = dataUri;
    a.download = name;
    document.body.appendChild(a);
    a.click();
    a.remove();
  }

  function exportSvg(svg, name) {
    if (!svg) return;
    const clone = svg.cloneNode(true);
    clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    downloadDataUri("data:image/svg+xml;utf8," + encodeURIComponent(clone.outerHTML), name + ".svg");
  }

  function exportPng(svg, name) {
    if (!svg) return;
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement("canvas");
      const w = svg.viewBox && svg.viewBox.baseVal ? svg.viewBox.baseVal.width : img.width;
      const h = svg.viewBox && svg.viewBox.baseVal ? svg.viewBox.baseVal.height : img.height;
      canvas.width = Math.max(1, Math.round(w)) * 2;
      canvas.height = Math.max(1, Math.round(h)) * 2;
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = isDark() ? "#0d1117" : "#ffffff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      downloadDataUri(canvas.toDataURL("image/png"), name + ".png");
    };
    img.src = "data:image/svg+xml;utf8," + encodeURIComponent(svg.outerHTML);
  }

  // ===== Lightbox: wheel zoom + drag pan, shared by diagrams =====
  let lightboxEl = null;
  function closeLightbox() {
    if (lightboxEl) {
      lightboxEl.remove();
      lightboxEl = null;
    }
  }
  function openLightbox(svg) {
    closeLightbox();
    const overlay = document.createElement("div");
    overlay.className = "lightbox";
    const inner = document.createElement("div");
    inner.className = "lightbox-inner";
    inner.appendChild(svg);
    overlay.appendChild(inner);
    // Start at the document zoom so a clicked diagram does not visually
    // shrink to half size while the document is zoomed in.
    let scale = parseFloat(document.getElementById("content").style.zoom) || 1,
      tx = 0,
      ty = 0,
      dragging = false,
      sx = 0,
      sy = 0;
    const apply = () => { inner.style.transform = `translate(${tx}px, ${ty}px) scale(${scale})`; };
    apply();
    overlay.addEventListener("wheel", (e) => {
      e.preventDefault();
      scale = Math.min(8, Math.max(0.2, scale * (e.deltaY < 0 ? 1.15 : 0.87)));
      apply();
    });
    overlay.addEventListener("pointerdown", (e) => { dragging = true; sx = e.clientX - tx; sy = e.clientY - ty; });
    overlay.addEventListener("pointermove", (e) => { if (dragging) { tx = e.clientX - sx; ty = e.clientY - sy; apply(); } });
    overlay.addEventListener("pointerup", () => { dragging = false; });
    overlay.addEventListener("click", (e) => { if (e.target === overlay) closeLightbox(); });
    const onKey = (e) => { if (e.key === "Escape") { closeLightbox(); document.removeEventListener("keydown", onKey); } };
    document.addEventListener("keydown", onKey);
    lightboxEl = overlay;
    document.body.appendChild(overlay);
  }

  // Replace a fenced diagram block with a card: bar (label + buttons), view,
  // hidden source. Rendering is async and token-guarded; failures fall back
  // to the visible source with a readable error.
  function buildDiagramCard(host, kind, src) {
    const wrap = document.createElement("div");
    wrap.className = "quickmd-diagram";
    wrap.dataset.kind = kind;
    const bar = document.createElement("div");
    bar.className = "codebar";
    const label = document.createElement("span");
    label.className = "codelang";
    label.textContent = kind;
    const btns = document.createElement("span");
    btns.className = "diagram-btns";
    const mk = (text, fn) => {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = text;
      b.addEventListener("click", fn);
      btns.appendChild(b);
    };
    const view = document.createElement("div");
    view.className = "diagram-view";
    const sourcePre = document.createElement("pre");
    sourcePre.className = "diagram-source";
    sourcePre.hidden = true;
    sourcePre.textContent = src;
    let showingSource = false;
    const svgOf = () => view.querySelector("svg");
    mk("Source", () => {
      showingSource = !showingSource;
      sourcePre.hidden = !showingSource;
      view.hidden = showingSource;
    });
    mk("Copy", () => navigator.clipboard.writeText(src).catch(() => {}));
    mk("SVG", () => exportSvg(svgOf(), kind));
    mk("PNG", () => exportPng(svgOf(), kind));
    mk("Zoom", () => { const s = svgOf(); if (s) openLightbox(s.cloneNode(true)); });
    bar.append(label, btns);
    wrap.append(bar, view, sourcePre);
    host.replaceWith(wrap);
    return { wrap, view, sourcePre };
  }

  function showDiagramError(view, sourcePre) {
    const err = document.createElement("div");
    err.className = "diagram-error";
    err.textContent = "Diagram failed to render; showing source.";
    view.innerHTML = "";
    view.appendChild(err);
    sourcePre.hidden = false;
    view.hidden = true;
  }

  async function upgradeDiagrams(root, tok) {
    const targets = [];
    for (const code of Array.from(root.querySelectorAll("pre > code[data-lang]"))) {
      const kind = DIAGRAM_LANGS[canonicalLang(code.getAttribute("data-lang"))];
      if (kind) targets.push([code, kind, code.textContent]);
    }
    if (!targets.length) return;
    const limited = targets.slice(0, MAX_DIAGRAMS);
    for (const [el, kind, src] of limited) {
      const host = el.closest(".quickmd-codeblock") || el.parentElement;
      const { wrap, view, sourcePre } = buildDiagramCard(host, kind, src);
      const key = kind + "|" + (isDark() ? "d" : "l") + "|" + src;
      let svgStr = diagramCache.get(key);
      if (svgStr === undefined) {
        try {
          svgStr = await renderDiagram(kind, src, tok);
        } catch (e) {
          svgStr = null;
        }
        if (tok !== token) return;
        if (svgStr) diagramCache.set(key, svgStr);
      }
      if (tok !== token) return;
      if (svgStr) {
        view.innerHTML = svgStr;
        const svgEl = view.querySelector("svg");
        decsp(svgEl);
        fixSvgSize(svgEl);
        view.addEventListener("click", (e) => {
          if (e.target.closest("svg")) openLightbox(e.target.closest("svg").cloneNode(true));
        });
      } else {
        showDiagramError(view, sourcePre);
      }
    }
    if (targets.length > MAX_DIAGRAMS) {
      const note = document.createElement("div");
      note.className = "diagram-note";
      note.textContent = `${targets.length - MAX_DIAGRAMS} diagram block(s) skipped (limit ${MAX_DIAGRAMS} per document).`;
      limited[limited.length - 1][0].parentElement.after(note);
    }
  }

  // Theme switch re-renders diagram cards only (cheap, user-initiated);
  // the document pipeline itself never re-renders on theme change.
  async function retheme() {
    const cards = Array.from(document.querySelectorAll("#content .quickmd-diagram"));
    if (!cards.length) return;
    const tok = ++token;
    for (const card of cards) {
      const kind = card.dataset.kind;
      const src = card.querySelector(".diagram-source").textContent;
      const view = card.querySelector(".diagram-view");
      const key = kind + "|" + (isDark() ? "d" : "l") + "|" + src;
      if (diagramCache.has(key)) {
        view.innerHTML = diagramCache.get(key);
        const c = view.querySelector("svg");
        decsp(c);
        fixSvgSize(c);
        continue;
      }
      try {
        const svgStr = await renderDiagram(kind, src, tok);
        if (tok !== token) return;
        if (svgStr) {
          diagramCache.set(key, svgStr);
          view.innerHTML = svgStr;
          const c = view.querySelector("svg");
          decsp(c);
          fixSvgSize(c);
        }
      } catch (e) {
        /* keep previous rendering */
      }
    }
  }

  async function upgrade(root) {
    const tok = ++token;
    await upgradeCode(root, tok);
    if (tok !== token) return;
    await upgradeDiagrams(root, tok);
    if (tok !== token) return;
    await upgradeMath(root, tok);
  }

  return { upgrade, retheme, closeLightbox };
})();