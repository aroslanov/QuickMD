# Zoom polish: scrollbar fix, cursor-anchored wheel, stepper order, zoom-aware lightbox

Date: 2026-12-11 · Status: approved in chat (2026-12-11), short doc per brainstorming skill (small change)

## Intent

Four field observations on the zoom/pan build:

1. **Two vertical scrollbars.** Diagnosed via CDP on the real app: the root
   scroller has a phantom 2261px range while `body` is exactly viewport height.
   Cause: KaTeX emits absolutely-positioned layers (`.katex-mathml`, an inner
   `svg`) whose nearest positioned ancestor is none, so their containing block
   is above `#content`; `#content`'s `overflow: auto` does not clip them and
   they extend the *document* scrollable overflow to the math section's y.
   Consequence: a second (outer) scrollbar that can drag the topbar off-screen.
   Pre-existing (any doc with math triggers it), not introduced by the
   zoom/pan commits; the browser harness missed it because its mock doc has
   no math.
2. **Wheel zoom should pivot on the cursor.** Today every zoom path anchors to
   the scroll position, so Ctrl+wheel zooming jumps the content away from the
   cursor.
3. **Topbar stepper order.** The zoom cluster should read `− 100% +` (down,
   value, up) like a standard stepper; today `+` sits left of `−`.
4. **Diagram lightbox ignores document zoom.** Clicking a mermaid/dot diagram
   opens the lightbox at `scale = 1` even when the document is zoomed to 150%,
   so the diagram visually halves on click.

## Goals / non-goals

- Goals: one scrollbar in all docs (incl. math); Ctrl+wheel keeps the content
  point under the cursor fixed; stepper order; lightbox opens at the document
  zoom level.
- Non-goals: changing zoom clamp/step, button/key zoom anchoring (they keep
  today's behavior), lightbox UX beyond the initial scale, raw-view or export
  layout.

## Constraints

- Vanilla JS/CSS; strict CSP untouched; `#content` stays the single intended
  scroller; no new deps; release exe embeds `web/` (rebuild required).

## Approaches

- **Scrollbar:** considered (a) `.katex-mathml { position: static }` — breaks
  KaTeX's screen-reader layer; (b) `overflow` juggling on body/html — fights
  the print media query; (c) `#content { position: relative }` — gives KaTeX's
  abs layers a containing block inside the scroller so its clip applies.
  Chosen (c): one line, no side effects (no other abs descendants rely on the
  initial containing block; lightbox/TOC/searchbar are fixed, outside `#content`).
- **Wheel pivot:** harness measurement showed scroll offsets are pre-zoom
  local px (100 local px = 150 screen px at zoom 1.5). Keep the point under
  the cursor fixed: `newScroll = oldScroll + offset/oldZoom − offset/newZoom`
  per axis, `offset = clientXY − contentRect`. Rejected: re-anchoring by
  element hit-test (fragile, layout-dependent).
- **Stepper order:** DOM reorder of two buttons; no CSS change.
- **Lightbox:** read `content.style.zoom` (parseFloat, fallback 1) at open and
  use it as the initial `scale`; rejected: passing zoom through
  `QuickRenderers.upgrade` API (couples modules for one value the DOM already
  carries).

## The how

- `web/style.css`: `#content { position: relative; }`.
- `web/app.js`: wheel handler captures `contentRect`, cursor offsets, and
  current scroll before `applyZoom`; after, re-sets `scrollTop/Left` with the
  pivot formula (skip when zoom clamped, i.e. level unchanged).
- `web/index.html`: move `zoom-in-btn` after `zoom-reset-btn`.
- `web/renderers.js`: `openLightbox` starts `scale` at the current document
  zoom instead of 1.

## Verification

- Harness (mocked `__TAURI__`, real vendor mermaid): wheel pivot exact at
  1→1.1 with cursor at two positions; clamp case leaves scroll untouched;
  topbar order `− 100% +`; lightbox `scale(1.5)` after zooming to 150% and
  clicking a diagram, `scale(1)` at default zoom.
- Real app after rebuild: CDP probe shows `documentElement.scrollHeight ===
  clientHeight` and `window.scrollTo(0,1000)` no longer moves the topbar;
  capture shows one scrollbar and the new stepper order.
- `cargo test --lib` 46/46.

## Left to the builder

Nothing open; formula and test values above are fixed.