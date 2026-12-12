# Context menu as the full control surface; export removed

Date: 2026-12-12 · Status: approved in chat (2026-12-12, incl. "add print
selection"), short doc per brainstorming skill (small change)

## Intent

User directives:

1. Duplicate all topbar buttons into the right-click context menu.
2. Remove the Export standalone HTML button from toolbar and context menu —
   the functionality is not wanted (supersedes spec §9's export deliverable).
3. Add Print to the context menu (`Ctrl+P` already does `window.print()`).
4. Unify the menu look: every item in the same vertical full-width style as
   Open/Copy. Today only `#ctx-open, #ctx-copy` carry that CSS; the copy-as
   items render as raw default buttons.
5. Audit and delete leftover/unused code.
6. (Added on approval) Add a Print Selection menu item.

## Goals / non-goals

- Goals: one unified vertical menu carrying Open, Print, Print Selection,
  Copy (selection), Copy as HTML, Copy as Markdown, and mirrors of every
  topbar button (zoom in/out/reset with live %, TOC, raw, theme); export gone
  everywhere including its dead backend command; docs stop advertising export.
- Non-goals: separators/grouping lines between items, changing copy semantics,
  changing print fidelity beyond selection wrapping, new keyboard shortcuts.

## Constraints

- Vanilla JS/CSS; strict CSP untouched (iframe print document loads `style.css`
  and `vendor/katex/katex.min.css` via `<link>`, which `style-src 'self'`
  permits; no inline `<style>`); `read_asset` removal keeps `cargo test` green.
- Release exe embeds `web/`; rebuild to ship. Commits local only.

## Approaches

- **Menu styling:** generalize the existing block-item selectors to
  `#ctx-menu button` / `#ctx-menu button:hover` / `:focus-visible` instead of
  restyling each item — one selector list, same look Open/Copy already have.
- **Mirroring topbar buttons:** menu handlers call the same code paths the
  topbar uses (`applyZoom`, `cycleTheme`) or re-dispatch the topbar button's
  `.click()` (TOC, raw) so there is a single source of behavior; the reset
  item's label mirrors the live percentage inside `applyZoom`.
- **Print Selection:** offscreen iframe; selection's `cloneContents()` wrapped
  in `<main id="content">` (the typography selectors are `#content`-scoped),
  theme attribute from `effectiveTheme()`, the two stylesheets linked, then
  `contentWindow.print()`. Rejected: `window.open` (popup-blocked in WebView2),
  inline `<style>` (CSP), printing the main document with a selection filter
  (WebView2 print has no such API).
- **Export removal scope:** `exportHtml`, `bytesToBase64`, `exportBtn`,
  `ctxExport`, both markup buttons, the now-dead `#topbar button:disabled`
  CSS, and the backend `read_asset` command — its single call site was
  `exportHtml` (document images use the Rust-side `quickmd-asset` protocol),
  so command + registration + its scope test go with it. Docs: README viewer
  tools/context-menu bullets and feature-status.md export row updated.

## The how

- `web/index.html`: drop `#export-btn`; context menu becomes twelve items in
  order: Open, Print, Print Selection, Copy, Copy as HTML, Copy as Markdown,
  Zoom in, Zoom out, Reset zoom, Toggle Table of Contents, Toggle Raw
  Markdown, Cycle Theme.
- `web/app.js`: delete export block (306-370) and `exportBtn.disabled` in
  `render()`; add consts/handlers for the new items; `showContextMenu` also
  sets `ctxPrintSel.disabled = !hasSel`; `applyZoom` updates both reset labels.
- `web/style.css`: selectors as above; delete `#topbar button:disabled`.
- `src-tauri/src/lib.rs`: delete `read_asset`, its `invoke_handler` entry, and
  its test (46 → 45 tests).
- `README.md`, `docs/feature-status.md`: reflect removal + new menu.

## Verification

- Harness: menu opens on synthetic `contextmenu`; twelve items in order; all
  `#ctx-menu button` computed `display: block`; no `#export-btn`/`#ctx-export`;
  Print Selection disabled without selection, enabled with one, and clicking
  it creates an iframe whose `#content` holds the selection markup; whole-doc
  Print calls `window.print` (stubbed in harness); mirror items drive zoom/toc.
- Real app: right-click capture shows the unified menu; topbar loses ⭳;
  `cargo test --lib` 45/45; release rebuilt.

## Left to the builder

None open.