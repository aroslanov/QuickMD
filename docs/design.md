# QuickMD — Design

A lightweight, read-only Markdown viewer for Windows, built with **Rust + Tauri v2**.

## Intent

Double-click a `.md` file (or pass it as an argument) and see it rendered cleanly. Minimal
chrome, native window feel, remembers where you left it. It is a **viewer, not an editor**.

## Goals

- Open local `.md` files: command-line argument, drag-and-drop, and optional `.md` file association.
- Render CommonMark + GitHub-flavored Markdown: tables, strikethrough, task lists, footnotes,
  fenced code blocks, and images.
- Read-only display with **text selection + copy** (native browser behavior + context menu).
- **Sliding search** (Ctrl+F): a search bar that drops from the top, finds matches, highlights
  them, and steps through them (next/prev).
- **Dark & light themes**: follow the system setting by default, with a manual toggle; choice persists.
- Native window: resizable, movable, standard min/max/close controls.
- Persist window position/size (and theme) to `~/.configs/quickmd.ini`.
- Keep the `.exe` small; avoid a heavy runtime or a Node.js toolchain.

## Non-goals

- Not an editor — no editing or saving of Markdown.
- No cloud/sync, no plugin system, no LaTeX/math rendering (out of scope unless asked).
- No IDE-grade syntax highlighting — best-effort highlighting of code blocks only.
- Not targeting Windows 7 (Tauri v2 requires Windows 10+).

## Constraints

- Windows, Rust, Tauri v2.
- Requires the **WebView2 runtime** (Edge Chromium). Detected on this workstation: v158.0.4370.61.
  It is a system component and is **not** bundled into the `.exe`.
- Single small `.exe`; prefer no Node.js build step.

## Approach (chosen: Tauri v2)

- **Backend (Rust):** a Tauri v2 app. It reads the `.md` from `argv`, converts it to HTML with
  **comrak** (GFM features; optional **syntect** highlighting for code blocks), and exposes the
  HTML to the frontend through a command. It also owns window geometry and INI persistence.
- **Frontend:** static **vanilla HTML/CSS/JS** — no framework, no bundler, no Node. One
  `index.html` plus CSS (theme variables, slide animation, content typography) and JS (render,
  search, theme toggle).
- **Why Tauri (over egui):** select/copy and search work perfectly because the content lives in a
  real browser engine; themes and the slide animation are trivial; the `.exe` stays small (~3–8 MB).
  Tradeoff accepted: it needs the WebView2 runtime (already present).
- **Alternatives considered:** egui (truly self-contained tiny exe, but weak cross-widget
  select/copy and search highlighting); Qt6 (heavier, larger deploy folder); native Win32
  (tiny exe but hand-rolled themes/search/rich text).

## Feature → implementation map

| Requirement | How |
|---|---|
| Open local MD | `argv` path; drag-and-drop; optional `.md` association via HKCU registry (no admin) |
| Render Markdown | comrak → HTML, injected into the page |
| Select + copy | native browser selection + right-click context menu |
| Sliding search | top search bar (CSS slide-in), JS find + `<mark>` highlight + next/prev |
| Dark / light | CSS variables; `prefers-color-scheme` + manual toggle; persisted in INI |
| Window controls | native Tauri window decorations (standard title bar) |
| Resizable / draggable | native window |
| Persist state | INI at `~/.configs/quickmd.ini` (`x,y,width,height,maximized,theme`); saved on move/resize |
| Small exe | `cargo build --release`; no Node; WebView2 stays external |

## Key decisions (made — correct me if wrong)

- **Markdown lib:** `comrak` (CommonMark + GFM tables/strikethrough/tasklists/footnotes).
- **Code highlighting:** `syntect` via comrak, **on by default** (nice code blocks; small size
  cost). Easy to trim if the exe size becomes a concern.
- **Frontend:** static vanilla HTML/CSS/JS — **no Node toolchain**.
- **Window chrome:** native decorations (standard controls), no custom title bar.
- **Config path:** honor `~/.configs/quickmd.ini` exactly; create the `.configs` folder if missing.
- **Images:** remote URLs load directly; local relative paths are resolved by the backend
  (inlined as data URLs / asset protocol) so they render inside the sandboxed webview.
- **Launch with no file:** show a minimal empty state with a drag-and-drop hint (plus an Open
  dialog as a fallback).

## Open items (builder-level, I'll settle these unless you object)

- Exact comrak feature set and whether syntect ships on by default.
- Tauri v2 capability file needed to authorize the render command.
- Whether `.md` file-association registration ships in v1 or as a follow-up flag.
- Drag-and-drop wiring (Tauri webview drag-drop config).

## Build & run

- Build: `cargo build --release` → `target\release\mdview.exe` (no Node required).
- Run: `mdview.exe "path\to\file.md"`.
- Requires the WebView2 runtime (installed on this machine).