# Startup Hide Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The QuickMD window stays hidden until the themed, rendered first paint exists (document, empty state, or error box).

**Architecture:** `"visible": false` in the window config; a `ui_ready` Tauri command shows the window; the frontend boot tail signals after `Promise.all([initTheme(), render(null)])` settles.

**Tech Stack:** Vanilla JS + Tauri v2 (Rust); browser harness with mocked `__TAURI__`; real-app CDP + PrintWindow capture for ship check.

**Spec:** `docs/superpowers/specs/2026-12-12-startup-hide-design.md`

## Global Constraints

- Strict CSP untouched; no new deps; commits LOCAL, do not push.
- `cargo test --lib` must stay green (45 passed); cargo needs `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`.
- Kill running `mdview.exe` before release builds (locked exe → os error 5).
- Harness: recreate via `sync-harness.ps1` (recreates dir, copies `web/`, bumps `?v=`), write `harness-mock.js` yourself, serve on 8768, bump `?v=` on every navigation.

## Review Focus

- **Window never appears (worst regression):** if the boot signal never fires the app is a phantom. Pinned: task 1 step 1/4 (signal fires on normal boot) and task 2 (real-app launch shows a captured, themed window).
- **Load-error path must still show:** `render()` catches invoke failures and paints an error box; the signal must fire there too. Pinned: task 1 step 1/4 (mock-failed `get_rendered_html` still fires `ui_ready`).
- **Empty-state path must still show:** no-document launch paints the empty state; signal fires. Pinned: task 1 step 4 (mock with empty `html`/`source` still fires `ui_ready`).
- **Geometry/maximize while hidden unaffected:** saved position/size/maximized still apply on show. Pinned: task 2 real-app capture at the restored geometry.

---

### Task 1: Hide + signal wiring (conf, command, boot tail)

**Files:**
- Modify: `src-tauri/tauri.conf.json` (windows[0]: add `"visible": false`)
- Modify: `src-tauri/src/lib.rs` (new `ui_ready` command near the other commands; add to `invoke_handler`)
- Modify: `web/app.js` (boot tail ~676-677)
- Test: harness eval (recording mock)

**Interfaces:**
- Produces: backend command `ui_ready()` (no args) → shows window `main`; frontend calls `invoke("ui_ready")` once after boot settles.

- [ ] **Step 1: Write the failing assertions** — extend `harness-mock.js` with `calls: []` and push every `cmd` in `invoke` plus flags `failRender`/`emptyDoc`. Eval after load: `window.__MOCK__.calls` contains `"ui_ready"` at an index after `"get_rendered_html"`. Also: set `failRender = true`, clear calls, `await render(null)` → `calls` contains `"ui_ready"`; set `emptyDoc = true` (mock returns `{title:"Harness", html:"", source:""}`), clear, `await render(null)` → `"ui_ready"` present.
- [ ] **Step 2: Run to verify it fails** (today `ui_ready` is never invoked).
- [ ] **Step 3: Implement** — `tauri.conf.json`: `"visible": false` in the window object. `lib.rs`: `#[tauri::command] fn ui_ready(app: tauri::AppHandle) { if let Some(window) = app.get_webview_window("main") { let _ = window.show(); } }` + register in `invoke_handler`. `app.js` tail: replace `initTheme(); render(null);` with `Promise.all([initTheme(), render(null)]).then(() => invoke("ui_ready").catch((e) => console.error(e)));` with a one-line why-comment.
- [ ] **Step 4: Re-sync, assert green** for all three paths (normal / failRender / emptyDoc).
- [ ] **Step 5:** `cargo test --lib` → 45 passed. Commit: `git add src-tauri web/ && git commit -m "feat: hide window until first paint (ui_ready signal)"`.

---

### Task 2: Ship check + docs

**Files:**
- Modify: `docs/feature-status.md` (one row: startup flash removed — window hidden until first paint)
- Test: real app

- [ ] **Step 1:** `cargo build --release` (kill mdview first). Launch with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223` on the showcase doc; wait ~1.5 s; CDP-eval: `#content` has children and `#doc-title` text is set; PrintWindow capture shows themed UI (window appeared).
- [ ] **Step 2:** restore `~/.configs/quickmd.ini` from `.bak-field`; stop server, close tabs, delete harness dir; ledger line; feature-status row; commit docs.