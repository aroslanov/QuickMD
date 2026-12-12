// QuickMD frontend: render markdown, manage theme. No build step, vanilla JS.
"use strict";

// Lazy accessor so we never touch __TAURI__ before Tauri injects it.
function invoke(cmd, args) {
  return window.__TAURI__.core.invoke(cmd, args);
}

const content = document.getElementById("content");
const emptyState = document.getElementById("empty-state");
const docTitle = document.getElementById("doc-title");
const themeToggle = document.getElementById("theme-toggle");

const THEME_ICONS = { system: "◐", light: "☀", dark: "☾" };
let theme = "system";

function applyTheme() {
  document.documentElement.setAttribute("data-theme", theme);
  themeToggle.textContent = THEME_ICONS[theme] || "◐";
  themeToggle.title = "Theme: " + theme + " (click to switch)";
}

async function initTheme() {
  try {
    theme = await invoke("get_theme");
    if (!THEME_ICONS[theme]) theme = "system";
  } catch (e) {
    theme = "system";
  }
  applyTheme();
}

function effectiveTheme() {
  if (theme !== "system") return theme;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

async function cycleTheme() {
  // Direct light/dark toggle. Stepping through "system" would waste a click
  // whenever system's appearance matches the current one (dark OS + dark).
  theme = effectiveTheme() === "dark" ? "light" : "dark";
  applyTheme();
  QuickRenderers.retheme();
  try {
    await invoke("set_theme", { theme });
  } catch (e) {
    console.error("set_theme failed", e);
  }
}

function showError(message) {
  content.innerHTML = "";
  const box = document.createElement("div");
  box.className = "error";
  box.textContent = message;
  content.appendChild(box);
}

// Document state for the viewer extras: raw view, TOC, reload, export.
let lastLoadedPath = null; // null → backend falls back to the CLI argument
let docSource = ""; // original Markdown (raw view / copy / export)
let renderedHtml = ""; // last rendered payload (restore after raw view)

async function render(path) {
  clearMatches();
  lastLoadedPath = path;
  let payload;
  try {
    payload = await invoke("get_rendered_html", { path: path == null ? null : path });
  } catch (e) {
    showError("Failed to load document: " + e);
    return;
  }

  const title = payload.title || "QuickMD";
  document.title = title;
  docTitle.textContent = title === "QuickMD" ? "" : title;
  docSource = payload.source || "";
  // Nothing to export (empty state, load error, pre-render): disable instead
  // of silently no-opping on click, mirroring the ctx-menu rule.
  exportBtn.disabled = !docSource;

  if (payload.error) {
    renderedHtml = "";
    emptyState.hidden = true;
    content.hidden = false;
    showError(payload.error);
    buildToc();
    return;
  }

  if (payload.html && payload.html.trim().length > 0) {
    renderedHtml = payload.html;
    emptyState.hidden = true;
    content.hidden = false;
    if (rawOn) {
      setRaw(true); // stay in raw view across reloads
    } else {
      content.innerHTML = payload.html;
    }
    // Keep an active search consistent with a re-rendered document.
    if (searchbar.classList.contains("open")) highlightQuery(searchInput.value);
    // Lazy renderers (highlighting, math) upgrade the document asynchronously;
    // the render token inside guarantees stale results cannot paint.
    QuickRenderers.upgrade(content).then(() => {
      if (searchbar.classList.contains("open")) highlightQuery(searchInput.value);
      buildToc();
    });
    buildToc();
  } else {
    // No file opened: minimal empty state with a hint; clicking it opens the
    // native file picker.
    renderedHtml = "";
    content.hidden = true;
    content.innerHTML = "";
    emptyState.hidden = false;
    buildToc();
  }
}

// ===== Viewer extras: TOC, raw view, zoom, export, live reload =====
const toc = document.getElementById("toc");
const tocList = document.getElementById("toc-list");
const tocToggle = document.getElementById("toc-toggle");
const rawToggle = document.getElementById("raw-toggle");
const exportBtn = document.getElementById("export-btn");
const zoomInBtn = document.getElementById("zoom-in-btn");
const zoomOutBtn = document.getElementById("zoom-out-btn");
const zoomResetBtn = document.getElementById("zoom-reset-btn");
let tocOpen = false;
let rawOn = false;
let zoomLevel = 1;

function buildToc() {
  tocList.innerHTML = "";
  const heads = rawOn
    ? []
    : Array.from(content.querySelectorAll("h1,h2,h3,h4,h5,h6")).filter((h) => h.id);
  toc.hidden = !tocOpen || heads.length === 0;
  for (const h of heads) {
    const a = document.createElement("a");
    a.href = "#" + h.id;
    a.textContent = h.textContent.trim() || h.id;
    a.style.paddingLeft = 8 + (Number(h.tagName[1]) - 1) * 14 + "px";
    a.addEventListener("click", (e) => {
      e.preventDefault();
      h.scrollIntoView({ behavior: "smooth", block: "start" });
    });
    tocList.appendChild(a);
  }
}

tocToggle.addEventListener("click", () => {
  tocOpen = !tocOpen;
  buildToc();
});

function setRaw(on) {
  if (on && !docSource) return;
  rawOn = on;
  rawToggle.classList.toggle("active", on);
  rawToggle.title = on ? "Show rendered document" : "Show raw Markdown";
  if (on) {
    content.innerHTML = "";
    const pre = document.createElement("pre");
    pre.className = "raw-source";
    pre.textContent = docSource;
    content.appendChild(pre);
    clearMatches();
  } else {
    content.innerHTML = renderedHtml;
    QuickRenderers.upgrade(content);
  }
  buildToc();
}

rawToggle.addEventListener("click", () => setRaw(!rawOn));

function applyZoom(delta) {
  zoomLevel = delta === 0 ? 1 : Math.min(3, Math.max(0.5, +(zoomLevel + delta).toFixed(2)));
  content.style.zoom = zoomLevel === 1 ? "" : String(zoomLevel);
  // The reset button doubles as the level readout.
  zoomResetBtn.textContent = Math.round(zoomLevel * 100) + "%";
}

zoomInBtn.addEventListener("click", () => applyZoom(0.1));
zoomOutBtn.addEventListener("click", () => applyZoom(-0.1));
zoomResetBtn.addEventListener("click", () => applyZoom(0));

// Ctrl+wheel zooms; preventDefault also stops WebView2's own page zoom,
// which would otherwise stack on top of ours.
window.addEventListener(
  "wheel",
  (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    // Pivot on the cursor: keep the content point under the pointer fixed.
    // Scroll offsets are pre-zoom local px, so scale by the zoom ratio.
    const rect = content.getBoundingClientRect();
    const ox = e.clientX - rect.left;
    const oy = e.clientY - rect.top;
    const top = content.scrollTop;
    const left = content.scrollLeft;
    const before = zoomLevel;
    applyZoom(e.deltaY < 0 ? 0.1 : -0.1);
    if (zoomLevel === before) return; // clamped at the limit
    content.scrollTop = top + oy / before - oy / zoomLevel;
    content.scrollLeft = left + ox / before - ox / zoomLevel;
  },
  { passive: false }
);

// ===== Pan: middle-button drag, or any drag while space is held =====
// Pan adjusts scroll offsets by the cursor delta divided by zoomLevel so the
// view tracks the cursor 1:1 at any zoom. A drag that moved more than a few
// pixels suppresses the click that follows it, so a pan ending over a link
// never opens that link.
let panArmed = false;
let panState = null;
let panSuppress = false;

function onPanMove(e) {
  if (!panState) return;
  const dx = e.clientX - panState.x;
  const dy = e.clientY - panState.y;
  panState.moved = Math.max(panState.moved, Math.abs(dx) + Math.abs(dy));
  content.scrollTop = panState.top - dy / zoomLevel;
  content.scrollLeft = panState.left - dx / zoomLevel;
}

function endPan() {
  if (!panState) return;
  panSuppress = panState.moved > 4;
  panState = null;
  content.classList.remove("panning");
  window.removeEventListener("pointermove", onPanMove);
  window.removeEventListener("pointerup", endPan);
  window.removeEventListener("pointercancel", endPan);
}

content.addEventListener("mousedown", (e) => {
  panSuppress = false;
  if (e.button !== 1 && !(panArmed && e.button === 0)) return;
  e.preventDefault(); // middle-click autoscroll / text selection
  panState = {
    x: e.clientX,
    y: e.clientY,
    top: content.scrollTop,
    left: content.scrollLeft,
    moved: 0,
  };
  content.classList.add("panning");
  window.addEventListener("pointermove", onPanMove);
  window.addEventListener("pointerup", endPan);
  window.addEventListener("pointercancel", endPan);
});

content.addEventListener(
  "click",
  (e) => {
    if (!panSuppress) return;
    panSuppress = false;
    e.preventDefault();
    e.stopPropagation();
  },
  true
);

document.addEventListener("keydown", (e) => {
  if (e.key !== " ") return;
  const t = e.target;
  // Inputs keep typing spaces; buttons keep their native activation.
  if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "BUTTON")) return;
  e.preventDefault();
  panArmed = true;
  content.classList.add("pan-armed");
});
document.addEventListener("keyup", (e) => {
  if (e.key !== " ") return;
  panArmed = false;
  content.classList.remove("pan-armed");
});

function reloadDoc() {
  render(lastLoadedPath);
}

// Live reload: the backend polls the file's mtime and emits `md-changed`;
// re-render after a short debounce (editors flush in bursts) and restore the
// scroll position proportionally.
let reloadTimer = null;
if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen("md-changed", () => {
    clearTimeout(reloadTimer);
    reloadTimer = setTimeout(() => {
      const max = content.scrollHeight - content.clientHeight;
      const ratio = max > 0 ? content.scrollTop / max : 0;
      render(lastLoadedPath).then(() => {
        const max2 = content.scrollHeight - content.clientHeight;
        if (max2 > 0) content.scrollTop = ratio * max2;
      });
    }, 300);
  });
}

// ===== Export: standalone HTML (CSS + KaTeX fonts + local images inlined) =====
function bytesToBase64(bytes) {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
  }
  return btoa(bin);
}

async function exportHtml() {
  if (!docSource) return;
  try {
    const [appCss, katexCss] = await Promise.all([
      fetch("style.css").then((r) => r.text()),
      fetch("vendor/katex/katex.min.css").then((r) => r.text()),
    ]);
    // Inline the KaTeX fonts referenced by its CSS so the export needs
    // nothing. The vendored set ships woff2 only; src entries for other
    // formats are dropped so the export has no dangling urls.
    let fontsCss = katexCss;
    const refs = Array.from(new Set(katexCss.match(/url\((["']?)[^)"']+\1\)/g) || []));
    for (const ref of refs) {
      const m = ref.match(/url\((["']?)([^)"']+)\1\)/);
      if (!m || !m[2].endsWith(".woff2")) continue;
      const resp = await fetch("vendor/katex/" + m[2]);
      if (!resp.ok) continue;
      const buf = new Uint8Array(await resp.arrayBuffer());
      fontsCss = fontsCss.split(ref).join("url(data:font/woff2;base64," + bytesToBase64(buf) + ")");
    }
    fontsCss = fontsCss.replace(/,\s*url\([^)]*\)\s*format\("(?:woff|ttf)"\)/g, "");
    const clone = content.cloneNode(true);
    clone.querySelectorAll(".diagram-btns, .copybtn").forEach((n) => n.remove());
    // Swap scoped-asset images for inline data URIs (backend enforces scope).
    for (const img of Array.from(clone.querySelectorAll("img"))) {
      const src = img.getAttribute("src") || "";
      const m =
        src.match(/^https?:\/\/quickmd-asset\.localhost\/(.*)$/) ||
        src.match(/^quickmd-asset:\/\/localhost\/(.*)$/);
      if (!m) continue;
      try {
        const asset = await invoke("read_asset", { path: decodeURIComponent(m[1]) });
        img.setAttribute("src", "data:" + asset.mime + ";base64," + bytesToBase64(new Uint8Array(asset.bytes)));
      } catch (e) {
        console.warn("export: asset not inlined", e);
      }
    }
    const themeAttr = effectiveTheme() === "dark" ? ' data-theme="dark"' : "";
    const name = (docTitle.textContent || "document").replace(/[\\/:*?"<>|]/g, "_");
    const doc =
      '<!doctype html>\n<html lang="en"' + themeAttr + '>\n<head>\n<meta charset="utf-8">\n' +
      "<title>" + (docTitle.textContent || "QuickMD").replace(/&/g, "&amp;").replace(/</g, "&lt;") + "</title>\n" +
      "<style>\n" + appCss + "\n" + fontsCss + "\n</style>\n</head>\n<body>\n" +
      '<main id="content">' + clone.innerHTML + "</main>\n</body>\n</html>";
    const url = URL.createObjectURL(new Blob([doc], { type: "text/html" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = name + ".html";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 2000);
  } catch (e) {
    console.error("export failed", e);
  }
}

exportBtn.addEventListener("click", exportHtml);

// Viewer keyboard shortcuts (Ctrl+F / Esc / Ctrl+T live near their features).
document.addEventListener("keydown", (e) => {
  const t = e.target;
  if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA")) return;
  if (!e.ctrlKey) {
    if (e.key === "F5") {
      e.preventDefault();
      reloadDoc();
    } else if (e.key === "Home") {
      content.scrollTop = 0;
    } else if (e.key === "End") {
      content.scrollTop = content.scrollHeight;
    } else if (e.key === "+" || e.key === "=") {
      e.preventDefault();
      applyZoom(0.1);
    } else if (e.key === "-") {
      e.preventDefault();
      applyZoom(-0.1);
    } else if (e.key === "0") {
      e.preventDefault();
      applyZoom(0);
    }
    return;
  }
  const k = e.key.toLowerCase();
  if (k === "o") {
    e.preventDefault();
    invoke("open_dialog_new_instance").catch((err) => console.error(err));
  } else if (k === "r") {
    e.preventDefault();
    reloadDoc();
  } else if (k === "p") {
    e.preventDefault();
    window.print();
  } else if (k === "home") {
    e.preventDefault();
    content.scrollTop = 0;
  } else if (k === "end") {
    e.preventDefault();
    content.scrollTop = content.scrollHeight;
  } else if (k === "=" || k === "+") {
    e.preventDefault();
    applyZoom(0.1);
  } else if (k === "-") {
    e.preventDefault();
    applyZoom(-0.1);
  } else if (k === "0") {
    e.preventDefault();
    applyZoom(0);
  }
});

// ===== Search (Task 6) =====
const searchbar = document.getElementById("searchbar");
const searchInput = document.getElementById("search-input");
const searchCount = document.getElementById("search-count");
const searchPrev = document.getElementById("search-prev");
const searchNext = document.getElementById("search-next");
const searchClose = document.getElementById("search-close");

let matchElements = [];
let currentMatchIndex = -1;

function updateSearchCount() {
  searchCount.textContent = matchElements.length
    ? `${currentMatchIndex + 1}/${matchElements.length}`
    : "0/0";
}

function clearMatches() {
  for (const mark of Array.from(content.querySelectorAll("mark.quickmd-match"))) {
    const parent = mark.parentNode;
    while (mark.firstChild) parent.insertBefore(mark.firstChild, mark);
    parent.removeChild(mark);
  }
  content.normalize();
  matchElements = [];
  currentMatchIndex = -1;
  updateSearchCount();
}

function applyCurrentMatch(scroll = true) {
  for (const [i, el] of matchElements.entries()) {
    el.classList.toggle("quickmd-current", i === currentMatchIndex);
  }
  if (scroll && currentMatchIndex >= 0) {
    matchElements[currentMatchIndex].scrollIntoView({ block: "center" });
  }
}

function highlightQuery(query) {
  clearMatches();
  const q = query.trim().toLowerCase();
  if (!q) return;
  const walker = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
  const textNodes = [];
  while (walker.nextNode()) textNodes.push(walker.currentNode);
  for (const node of textNodes) {
    const text = node.nodeValue;
    const lower = text.toLowerCase();
    let i = lower.indexOf(q);
    if (i === -1) continue;
    const frag = document.createDocumentFragment();
    let last = 0;
    while (i !== -1) {
      frag.appendChild(document.createTextNode(text.slice(last, i)));
      const mark = document.createElement("mark");
      mark.className = "quickmd-match";
      mark.textContent = text.slice(i, i + q.length);
      frag.appendChild(mark);
      matchElements.push(mark);
      last = i + q.length;
      i = lower.indexOf(q, last);
    }
    frag.appendChild(document.createTextNode(text.slice(last)));
    node.parentNode.replaceChild(frag, node);
  }
  if (matchElements.length) {
    currentMatchIndex = 0;
    applyCurrentMatch(false);
  }
  updateSearchCount();
}

function moveMatch(delta) {
  if (!matchElements.length) return;
  currentMatchIndex =
    (currentMatchIndex + delta + matchElements.length) % matchElements.length;
  applyCurrentMatch();
  updateSearchCount();
}

function openSearch() {
  searchbar.classList.add("open");
  searchbar.setAttribute("aria-hidden", "false");
  searchInput.focus();
  searchInput.select();
}

function closeSearch() {
  searchbar.classList.remove("open");
  searchbar.setAttribute("aria-hidden", "true");
  searchInput.value = "";
  clearMatches();
  // The bar hides via opacity, not display:none, so the input would keep
  // focus and swallow every document shortcut; hand focus back to the
  // scroll container.
  content.focus();
}

searchInput.addEventListener("input", () => highlightQuery(searchInput.value));
searchInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    moveMatch(e.shiftKey ? -1 : 1);
  } else if (e.key === "Escape") {
    e.preventDefault();
    closeSearch();
  }
});
searchPrev.addEventListener("click", () => moveMatch(-1));
searchNext.addEventListener("click", () => moveMatch(1));
searchClose.addEventListener("click", closeSearch);

document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && (e.key === "f" || e.key === "F")) {
    e.preventDefault();
    openSearch();
  } else if (e.key === "Escape" && searchbar.classList.contains("open")) {
    e.preventDefault();
    closeSearch();
  }
});

// ===== Context menu (Task 7) =====
const ctxMenu = document.getElementById("ctx-menu");
const ctxOpen = document.getElementById("ctx-open");
const ctxCopy = document.getElementById("ctx-copy");
const ctxCopyHtml = document.getElementById("ctx-copy-html");
const ctxCopyMd = document.getElementById("ctx-copy-md");
const ctxExport = document.getElementById("ctx-export");

function hideContextMenu() {
  ctxMenu.classList.remove("open");
  // Same opacity-hidden pattern: a focused menu button would re-trigger on
  // Enter/Space after the menu is gone.
  if (ctxMenu.contains(document.activeElement)) document.activeElement.blur();
}

document.addEventListener("contextmenu", (e) => {
  // The menu replaces the native one everywhere: "Open" (picker -> new
  // instance) must be reachable without selecting text first.
  e.preventDefault();
  const selection = window.getSelection();
  const hasSel = !!selection && !selection.isCollapsed && !!selection.toString().trim();
  ctxCopy.disabled = !hasSel;
  ctxCopyHtml.disabled = !content.innerHTML.trim() || rawOn;
  ctxCopyMd.disabled = !docSource;
  ctxExport.disabled = !docSource;
  ctxMenu.classList.add("open");
  ctxMenu.style.left = "0px";
  ctxMenu.style.top = "0px";
  const mw = ctxMenu.offsetWidth;
  const mh = ctxMenu.offsetHeight;
  ctxMenu.style.left =
    Math.min(Math.max(4, e.clientX), window.innerWidth - mw - 4) + "px";
  ctxMenu.style.top =
    Math.min(Math.max(4, e.clientY), window.innerHeight - mh - 4) + "px";
  (hasSel ? ctxCopy : ctxOpen).focus();
});

// Open = native picker; the picked document opens in a separate QuickMD
// instance so the current window keeps its place.
ctxOpen.addEventListener("click", () => {
  hideContextMenu();
  invoke("open_dialog_new_instance").catch((err) => console.error(err));
});

async function copySelection() {
  const text = window.getSelection() ? window.getSelection().toString() : "";
  if (text) {
    try {
      await navigator.clipboard.writeText(text);
    } catch (e) {
      document.execCommand("copy"); // clipboard API may be unavailable in some webview configs
    }
  }
  hideContextMenu();
}

ctxCopy.addEventListener("click", copySelection);

async function copyString(text) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
  } catch (e) {
    const ta = document.createElement("textarea");
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
  }
  hideContextMenu();
}

ctxCopyHtml.addEventListener("click", () => copyString(content.innerHTML));
ctxCopyMd.addEventListener("click", () => copyString(docSource));
ctxExport.addEventListener("click", () => {
  hideContextMenu();
  exportHtml();
});
document.addEventListener("click", (e) => {
  if (ctxMenu.classList.contains("open") && !ctxMenu.contains(e.target)) {
    hideContextMenu();
  }
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") hideContextMenu();
});
window.addEventListener("blur", hideContextMenu);
window.addEventListener("resize", hideContextMenu);

// ===== Open File dialog (click empty state) =====
async function openFilePicker() {
  try {
    await invoke("pick_md_file");
  } catch (e) {
    console.error("pick_md_file failed", e);
  }
}

emptyState.addEventListener("click", openFilePicker);

if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen("quickmd://file-picked", (e) => {
    if (typeof e.payload === "string" && e.payload) render(e.payload);
  });
}

// ===== Links (security) =====
// The webview never navigates. http(s)/mailto anchors go to the system
// browser; every other non-fragment href goes to the OS default handler for
// the target (open_link), user-initiated only — the sanitizer already strips
// javascript: URLs and hostile markup. In-page fragments keep working.
document.addEventListener(
  "click",
  (e) => {
    const a = e.target.closest && e.target.closest("a[href]");
    if (!a) return;
    if (a.hasAttribute("download")) return; // renderer export buttons
    const href = a.getAttribute("href") || "";
    if (/^(https?:|mailto:)/i.test(href)) {
      e.preventDefault();
      invoke("open_external", { url: href }).catch((err) => console.error(err));
    } else if (!href.startsWith("#")) {
      e.preventDefault();
      invoke("open_link", { href }).catch((err) => console.error(err));
    }
  },
  true
);
// Document content must never spawn windows or navigate away.
window.open = () => null;

// ===== Drag & drop (Task 8) =====
// Tauri forwards OS drags onto the webview as `tauri://drag-drop`; open the
// first .md in the drop list (anything else renders its error gracefully).
if (window.__TAURI__ && window.__TAURI__.event) {
  window.__TAURI__.event.listen("tauri://drag-drop", (e) => {
    const paths = (e.payload && e.payload.paths) || [];
    if (!paths.length) return;
    const md = paths.find((p) => p.toLowerCase().endsWith(".md"));
    render(md || paths[0]);
  });
}

themeToggle.addEventListener("click", cycleTheme);
document.addEventListener("keydown", (e) => {
  if (e.ctrlKey && e.shiftKey && (e.key === "T" || e.key === "t")) {
    e.preventDefault();
    cycleTheme();
  }
});

initTheme();
render(null); // null → backend falls back to the file passed on the command line