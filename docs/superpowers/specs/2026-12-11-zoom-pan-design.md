# Zoom & pan controls + export button feedback — design

Date: 2026-12-11 · Status: approved in chat (2026-12-11), short doc per brainstorming skill (small change)

## Intent

The viewer already has zoom (Ctrl+`=`/`-`/`0`, `applyZoom`, 50–300% in 0.1
steps via `content.style.zoom`) but no pointer-driven zoom or pan, which makes
large docs awkward to inspect. The user asked for:

1. zoom in/out via Ctrl+scroll wheel, three topbar buttons (`+`, `−`, `100%`),
   and bare `+` / `-` keys;
2. panning by dragging with the middle mouse button or while holding spacebar.

While field-verifying, the user also reported the topbar **Export standalone
HTML button does nothing**. Reproduction (real app, trusted clicks via
UIA+`mouse_event`): export works fine with a loaded doc (410 KB standalone
HTML landed in Downloads). The silent path is an empty `docSource` — empty
state, load error, or a click before the first render finishes: `exportHtml()`
starts with `if (!docSource) return;` and gives no feedback. The context-menu
Export item already disables itself in that state (`ctxExport.disabled =
!docSource`); the topbar button does not.

## Goals / non-goals

- Goals: wheel zoom, button zoom, bare-key zoom, middle-drag and space-armed
  drag panning; export button visibly disabled when there is nothing to export.
- Non-goals: pinch zoom, zoom-per-element, pan in raw view beyond scroll
  offsets, changing the existing zoom clamp/step, changing export contents.

## Constraints

- Vanilla JS, no dependencies; strict CSP untouched; `#content` is the scroll
  container (both axes scroll once zoomed); existing keyboard handler skips
  INPUT/TEXTAREA targets; release exe embeds `web/`, so a release rebuild is
  required for the change to ship.

## Approaches considered

- **CSS `transform: scale()` pan/zoom** — rejected: breaks scroll math, text
  layout and export cloning; the existing `style.zoom` mechanism already works
  and is what every zoom path shares.
- **Hijacking plain wheel for zoom** — rejected: kills ordinary scrolling.
- **Chosen:** extend the existing `applyZoom` with wheel/buttons/bare keys;
  pan = adjust `content.scrollTop/Left` by mouse delta divided by
  `zoomLevel` (so dragging feels 1:1 at any zoom); middle button starts pan
  immediately with `preventDefault` (kills the Windows autoscroll cursor);
  space held arms pan mode (`cursor: grab`), any drag then pans, release
  disarms. A drag that moves >4 px suppresses the next click so a pan never
  fires a link. Space on a focused button or inside an input keeps its normal
  meaning (keyboard accessibility).

## The how

- `web/app.js`
  - `window` `wheel` listener, `{ passive: false }`: when `ctrlKey`,
    `preventDefault()` (also blocks WebView2's own browser zoom, which would
    double-zoom) and `applyZoom(deltaY < 0 ? +0.1 : -0.1)`.
  - Bare-key branch of the existing keydown handler: `+`/`=` zoom in, `-` zoom
    out, `0` resets (same steps as Ctrl variants).
  - `applyZoom` also refreshes the reset button's label to the live percent
    (`100%`, `120%`, …) — the button doubles as the level readout.
  - Pan state machine on `#content`: `panning` flag + start coords;
    `mousedown` with button 1 (middle) or any button while space-armed starts
    a pan (`preventDefault`, `setPointerCapture`, class for cursor +
    `user-select: none`); `pointermove` adjusts `scrollTop/Left` by
    `-delta / zoomLevel`; `pointerup` ends; movement >4 px sets a one-shot
    click suppressor (capture-phase `click` listener on `#content`).
  - Space keydown (skipped for INPUT/TEXTAREA and BUTTON targets):
    `preventDefault`, add `pan-armed` class; keyup removes it.
  - `render()`: `exportBtn.disabled = !payload.source` (mirror of the ctx-menu
    rule) so the button cannot silently no-op; `exportHtml` guard kept.
- `web/index.html`: three buttons left of `☰`: `zoom-in-btn` (`+`),
  `zoom-out-btn` (`−`), `zoom-reset-btn` (`100%`), with `title`/`aria-label`.
- `web/style.css`: `.zoom-btn` sizing (reset button `width:auto`, smaller
  font); `#content.pan-armed { cursor: grab }`, `#content.panning { cursor:
  grabbing; user-select: none }`.

## Verification

- Browser harness (mocked `__TAURI__`, synthetic events): Ctrl+wheel changes
  zoom; `+`/`-`/`0` keys; button clicks; middle-drag and space-drag move
  scroll offsets by the right amount at zoom 1 and 1.5; pan-suppresses-click;
  export button disabled in empty state, enabled with a doc.
- Real app: capture shows the three new buttons; trusted-click export still
  produces a file; `cargo test --lib` stays 46/46; release exe rebuilt.

## Left to the builder

Exact DOM order of the new buttons, class names, and whether the suppressor
swallows one or two clicks.