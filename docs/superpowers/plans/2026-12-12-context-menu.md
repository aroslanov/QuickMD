# Context Menu Control Surface Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One unified vertical context menu carrying Open, Print, Print Selection, the three copy items and mirrors of every topbar button; export removed everywhere including its dead backend command.

**Architecture:** Pure frontend restructure in `web/` (markup, one CSS selector generalization, handler wiring that reuses existing code paths), a `srcdoc` iframe print document for selection printing, and a Rust dead-code deletion. No CSP change, no new deps.

**Tech Stack:** Vanilla JS/CSS/HTML; browser harness with mocked `__TAURI__`; `cargo test --lib` for the Rust side.

**Spec:** `docs/superpowers/specs/2026-12-12-context-menu-design.md`

## Global Constraints

- Strict CSP untouched: the print iframe may only load styles via `<link>` to `style.css` / `vendor/katex/katex.min.css` (`style-src 'self'`), never inline `<style>`.
- Vanilla only; release exe embeds `web/` (rebuild to ship); commits LOCAL, do not push.
- Menu item ids fixed by this plan: `ctx-open`, `ctx-print`, `ctx-print-sel`, `ctx-copy`, `ctx-copy-html`, `ctx-copy-md`, `ctx-zoom-in`, `ctx-zoom-out`, `ctx-zoom-reset`, `ctx-toc`, `ctx-raw`, `ctx-theme` — in that DOM order.
- Harness: `C:\Users\user\AppData\Local\Temp\opencode\qmd-zoom-harness\web` on port 8768; re-copy `web/`, re-inject `harness-mock.js` before `renderers.js`, bump `?v=` on subresources and the document after every web change. Mock (same as zoom-polish round): mock doc with 80 rows, a `#leak` abs div and one mermaid block; `get_rendered_html` returns `{title, html, source}`.

## Review Focus

- Right-click with vs without a text selection: `Print Selection` and `Copy` disable correctly while the menu still opens and focuses Open. Pinned: task 2 step 3 and task 3 step 2.
- A 12-item menu is taller than short viewports: the existing clamp must keep it fully on-screen. Pinned: task 2 step 3 (open near the bottom edge, assert `top >= 4` and `top + height <= innerHeight`).
- Export removal must not starve Copy as Markdown or the raw view (`docSource` stays live). Pinned: task 1 step 2 (`ctx-copy-md` enabled with a doc; raw toggle still shows source).
- Print-selection document must wrap the whole selection (spanning block elements), carry the theme attribute and both stylesheet links. Pinned: task 3 step 2.
- The print iframe's `load` → `print()` → remove glue runs in the real app only; harness never clicks the enabled Print Selection item (a real `print()` would open the user's print preview). Pinned: task 3 (builder tested; glue is six reviewable lines).

---

### Task 1: Remove export (frontend + markup + dead CSS)

**Files:**
- Modify: `web/index.html` (delete `#export-btn` line ~18 and `#ctx-export` line ~42)
- Modify: `web/app.js` (delete `exportBtn` const ~126; `exportBtn.disabled` + comment ~79-81; whole export block 306-370 incl. `bytesToBase64`, `exportHtml`, its listener; `ctxExport` const ~552; `ctxExport.disabled` ~570; `ctxExport` click handler ~621-624)
- Modify: `web/style.css` (delete `#topbar button:disabled` rule — no topbar button disables anymore)
- Test: harness eval

**Interfaces:**
- Consumes: nothing.
- Produces: `window.exportHtml` undefined; `docSource` still set in `render()` for raw view / Copy as Markdown.

- [ ] **Step 1: Write the failing assertions** — eval: `!document.getElementById("export-btn")`, `!document.getElementById("ctx-export")`, `typeof window.exportHtml === "undefined"`, topbar children ids contain no `export-btn`.
- [ ] **Step 2: Run to verify it fails** (all four false today).
- [ ] **Step 3: Delete the code above** (pure deletion; no replacements).
- [ ] **Step 4: Re-sync, assert green, and regression-check** — `ctx-copy-md` not disabled after opening the menu with a doc; `{ }` raw toggle still swaps to source.
- [ ] **Step 5: Commit** — `git add web/ docs/superpowers/plans/2026-12-12-context-menu.md && git commit -m "feat!: remove standalone HTML export from toolbar and context menu"`

---

### Task 2: Unified menu markup, style, mirrors, Print

**Files:**
- Modify: `web/index.html` (`#ctx-menu` block → the twelve fixed-id items)
- Modify: `web/style.css` (`#ctx-open, #ctx-copy` → `#ctx-menu button`; hover/focus selector list likewise)
- Modify: `web/app.js` (ctx consts block ~547-552: drop `ctxExport`, add the ten new consts; contextmenu handler ~561-581: replace `ctxExport.disabled` with `ctxPrintSel.disabled = !hasSel`; add handlers; `applyZoom` also sets `ctxZoomReset.textContent`)
- Test: harness eval

**Interfaces:**
- Consumes: `applyZoom`, `cycleTheme`, `hideContextMenu` (existing); topbar buttons `#toc-toggle`, `#raw-toggle` via `.click()`.
- Produces: menu ids above; `ctxZoomReset` label mirrors `zoomResetBtn`.

Handler bodies (each: `hideContextMenu()` first, then):
- `ctx-print` → `window.print()`
- `ctx-zoom-in` / `ctx-zoom-out` / `ctx-zoom-reset` → `applyZoom(0.1)` / `applyZoom(-0.1)` / `applyZoom(0)`
- `ctx-toc` → `document.getElementById("toc-toggle").click()`; `ctx-raw` → `document.getElementById("raw-toggle").click()`
- `ctx-theme` → `cycleTheme()`
- `ctx-print-sel` wired in task 3.

- [ ] **Step 1: Write the failing assertions** — menu item ids in the fixed order; every `#ctx-menu button` computed `display: block`; opening via synthetic `contextmenu` at `(innerWidth-10, innerHeight-10)` keeps the menu clamped on-screen.
- [ ] **Step 2: Run to verify it fails.**
- [ ] **Step 3: Implement markup, CSS selector generalization, consts, disabled rule, handlers, and the `applyZoom` label mirror.**
- [ ] **Step 4: Re-sync, assert green** — order + block style + clamp; `ctx-zoom-in` click → zoom 1.1 and `ctx-zoom-reset` reads `110%`; `ctx-toc` click toggles `#toc` hidden; `ctx-print` click calls `window.print` (stub `window.print` in harness first); with no selection `ctx-print-sel` and `ctx-copy` disabled, `ctx-open` focused.
- [ ] **Step 5: Commit** — `git add web/ && git commit -m "feat: context menu mirrors topbar controls, unified vertical style, adds Print"`

---

### Task 3: Print Selection

**Files:**
- Modify: `web/app.js` (new `selectionPrintDocumentHtml()` builder + `printSelection()` glue; `ctx-print-sel` handler)
- Test: harness eval

**Interfaces:**
- Produces: `window.selectionPrintDocumentHtml()` (classic script → global) returning the `srcdoc` string: `<!doctype html><html data-theme="…"><head>` with `<link rel="stylesheet" href="style.css">` and `<link rel="stylesheet" href="vendor/katex/katex.min.css">`, `</head><body><main id="content">` + escaped selection HTML + `</main></body></html>`; theme from `effectiveTheme() === "dark" ? "dark" : ""`; escape `&` then `"` in the payload.
- `printSelection()`: bail when no non-collapsed selection; build the string; create `<iframe>` (offscreen, `border:0`, 0×0), set `srcdoc`, one-shot `load` listener → `iframe.contentWindow.print()` then `iframe.remove()`; append to body. Handler: `hideContextMenu(); printSelection();`.

- [ ] **Step 1: Write the failing assertion** — select a range spanning two block children of `#content` via `document.createRange()` + `selection.addRange`; eval `window.selectionPrintDocumentHtml()`; assert it contains `<main id="content">`, the first and last selected element's tag, `href="style.css"`, `href="vendor/katex/katex.min.css"`, and `data-theme=""` in light theme.
- [ ] **Step 2: Run to verify it fails** (function undefined).
- [ ] **Step 3: Implement builder + glue + handler.**
- [ ] **Step 4: Re-sync, assert green**; also assert menu with a selection enables `ctx-print-sel` and with no selection disables it (no click on the enabled item).
- [ ] **Step 5: Commit** — `git add web/app.js && git commit -m "feat: print selection from the context menu"`

---

### Task 4: Delete dead Rust (`read_asset` path)

**Files:**
- Modify: `src-tauri/src/lib.rs` (delete `read_asset` fn ~247-263, `AssetData` struct ~265-269, `resolve_scoped_asset` fn ~271-…, its `invoke_handler` entry ~504, and test `read_asset_is_scoped_to_the_document_folder` ~652-675; keep `mime_for` — the protocol uses it)
- Test: `cargo test --lib`

- [ ] **Step 1:** delete the four items.
- [ ] **Step 2:** `cargo test --lib` → 45 passed, 0 failed; `cargo build --release` → Finished.
- [ ] **Step 3: Commit** — `git add src-tauri && git commit -m "chore: remove read_asset command and helpers (export was its only caller)"`

---

### Task 5: Docs stop advertising export

**Files:**
- Modify: `README.md` (viewer-tools bullet ~20: drop the export clause, mention the context menu mirroring topbar controls + Print/Print Selection; context-menu bullet ~21: new item list, no Export HTML)
- Modify: `docs/feature-status.md` (export row ~89 → removed per 2026-12-12 user directive; context-menu row updated)
- Test: `grep -ri "export standalone\|Export HTML" README.md docs/feature-status.md` → no matches.
- Commit together with task 4 or alone: `git commit -m "docs: drop export, document new context menu"`

---

### Task 6: Ship check

**Files:** none modified (verification only)

- [ ] **Step 1:** real-app capture: right-click injection (RIGHTDOWN/RIGHTUP after per-click activation) over the showcase doc → menu shows all twelve items in unified style on one column; topbar capture shows `− 100% + ☰ { } ◐` (no ⭳).
- [ ] **Step 2:** restore `~/.configs/quickmd.ini` from `.bak-field`; stop harness server; close harness tabs; delete harness dir; ledger line to `.superpowers/sdd/design-extensions/progress.md`.