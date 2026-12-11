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
      addChrome(code);
      if (code.hasAttribute("data-math-style")) continue; // math fences: KaTeX pass
      const lang = canonicalLang(code.getAttribute("data-lang"));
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

  async function upgrade(root) {
    const tok = ++token;
    await upgradeCode(root, tok);
    if (tok !== token) return;
    await upgradeMath(root, tok);
  }

  return { upgrade };
})();