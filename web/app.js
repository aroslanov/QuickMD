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
const THEME_CYCLE = ["system", "light", "dark"];
let theme = "system";

function applyTheme() {
  document.documentElement.setAttribute("data-theme", theme);
  themeToggle.textContent = THEME_ICONS[theme] || "◐";
  themeToggle.title = "Theme: " + theme + " (click to cycle)";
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

async function cycleTheme() {
  const i = THEME_CYCLE.indexOf(theme);
  theme = THEME_CYCLE[(i + 1) % THEME_CYCLE.length];
  applyTheme();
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
    showError(payload.error);
    return;
  }

  if (payload.html && payload.html.trim().length > 0) {
    emptyState.hidden = true;
    content.innerHTML = payload.html;
  } else {
    // No file opened: minimal empty state with a hint.
    content.innerHTML = "";
    emptyState.hidden = false;
  }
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