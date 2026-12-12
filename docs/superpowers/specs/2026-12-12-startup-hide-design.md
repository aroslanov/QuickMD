# Hide the window until the UI is fully initialized

Date: 2026-12-12 · Status: approved in chat (2026-12-12, "go ahead")

## Intent

User report: on startup a default empty window appears first (no controls, no
theme), then "disappears" and the normal window appears. User suspects the
same window before/after GUI initialization — confirmed by code: one window,
created visible (no `visible` flag in `tauri.conf.json`), blank WebView2-host
phase until navigation, then un-awaited async boot (`initTheme()` +
`render(null)`) paints content hundreds of ms later on a cold start.

Goal: the window must not be visible until a themed, rendered first paint
exists (document, empty state, or error box all count).

Non-goals: waiting for lazy renderer upgrades (mermaid/katex transform in
place after the signal); changes to geometry persistence, watcher, or
multi-instance behavior.

## Approaches

- **Hide until frontend signals ready** (chosen): `"visible": false` in the
  window config + a `ui_ready` command that shows the window + boot-tail
  signal. Covers the blank host phase AND the unthemed pop-in. Rejected
  alternatives: show on webview page-load (backend-only; fires before the
  document renders, pop-in remains); CSS opacity trick (hides content but not
  the empty frame).
- Trade-off accepted: if boot JS crashes before signaling the window never
  appears. Mitigated: `initTheme`/`render` catch internally, so the promise
  always settles and the signal always fires.

## The how

- `src-tauri/tauri.conf.json`: add `"visible": false` to the `main` window.
- `src-tauri/src/lib.rs`: `#[tauri::command] fn ui_ready(app: tauri::AppHandle)`
  → `app.get_webview_window("main")` → `window.show()` (same pattern as the
  existing geometry code); register in `invoke_handler`.
- `web/app.js`: boot tail `initTheme(); render(null);` becomes
  `Promise.all([initTheme(), render(null)]).then(() => invoke("ui_ready").catch(...))`.

## Verification

- Harness: mock records invoke commands; assert `ui_ready` fires after
  `get_rendered_html` and the page is interactive.
- Real app: launch; capture at ~1 s shows the themed UI (window appeared);
  `cargo test --lib` stays 45/45; release rebuilt.