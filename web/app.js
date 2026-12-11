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

async function render(path) {
  clearMatches();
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

  if (payload.error) {
    emptyState.hidden = true;
    content.hidden = false;
    showError(payload.error);
    return;
  }

  if (payload.html && payload.html.trim().length > 0) {
    emptyState.hidden = true;
    content.hidden = false;
    content.innerHTML = payload.html;
    // Keep an active search consistent with a re-rendered document.
    if (searchbar.classList.contains("open")) highlightQuery(searchInput.value);
    // Lazy renderers (highlighting, math) upgrade the document asynchronously;
    // the render token inside guarantees stale results cannot paint.
    QuickRenderers.upgrade(content).then(() => {
      if (searchbar.classList.contains("open")) highlightQuery(searchInput.value);
    });
  } else {
    // No file opened: minimal empty state with a hint; clicking it opens the
    // native file picker.
    content.hidden = true;
    content.innerHTML = "";
    emptyState.hidden = false;
  }
}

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

function hideContextMenu() {
  ctxMenu.classList.remove("open");
}

document.addEventListener("contextmenu", (e) => {
  // The menu replaces the native one everywhere: "Open" (picker -> new
  // instance) must be reachable without selecting text first.
  e.preventDefault();
  const selection = window.getSelection();
  const hasSel = !!selection && !selection.isCollapsed && !!selection.toString().trim();
  ctxCopy.disabled = !hasSel;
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