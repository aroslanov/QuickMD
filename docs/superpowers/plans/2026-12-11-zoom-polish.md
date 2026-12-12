# Zoom Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One scrollbar in every document (incl. math), Ctrl+wheel zoom pivoting on the cursor, topbar stepper order `− 100% +`, and diagram lightbox opening at the document zoom level.

**Architecture:** Four one-or-two-line frontend changes in `web/` (CSS containment for KaTeX's escaping abs layers; pivot formula in the existing wheel handler; DOM reorder; initial lightbox scale read from `content.style.zoom`). No Rust change, no CSP change, no new deps.

**Tech Stack:** Vanilla JS/CSS/HTML; browser harness with mocked `__TAURI__` + real bundled mermaid for tests; CDP probe on the real exe for the scrollbar ground truth.

**Spec:** `docs/superpowers/specs/2026-12-11-zoom-polish-design.md`

## Global Constraints

- Zoom clamp 0.5–3 and step 0.1 unchanged (`applyZoom`, web/app.js).
- Strict CSP untouched; vanilla only; release exe embeds `web/` (rebuild to ship).
- Commits LOCAL on `feat/mdview`; do not push (user directive).
- Harness: `C:\Users\user\AppData\Local\Temp\opencode\qmd-zoom-harness\web` served on 8768; after each web change re-copy `web/` over it, re-inject `harness-mock.js` before `renderers.js`, bump `?v=` on all subresources (Chromium caches per tab), then navigate with a fresh `?v=` on the document.
- Harness mock for this round (single file, used by all tasks):

```js
window.__MOCK__ = {
  theme: "light",
  rendered: {
    title: "Harness",
    html:
      "<h1>H</h1><p><a id='lnk' href='#x'>link</a></p>" + "<p>row</p>".repeat(80) +
      "<div id='leak' style='position:absolute;top:2000px;left:0;width:10px;height:10px'></div>" +
      "<pre><code data-lang='mermaid'>graph TD;\nA--&gt;B;</code></pre>",
    source: "# Harness\n\nbody\n",
  },
};
window.__TAURI__ = {
  core: { invoke: (cmd) => Promise.resolve(cmd === "get_theme" ? window.__MOCK__.theme : cmd === "get_rendered_html" ? window.__MOCK__.rendered : null) },
  event: { listen: () => Promise.resolve(() => {}) },
};
```

`#leak` is the harness proxy for KaTeX's escaping abs layers: without a positioned `#content` it leaks to the root scroller (`documentElement.scrollHeight > clientHeight`); with `position: relative` on `#content` it is clipped.

## Review Focus

- Wheel-zoom-out at `scrollTop = 0`: pivot formula must clamp, not fly to negative content. Pinned: task 2 step 4 (`wheel down at top → scrollTop stays 0`).
- Wheel at a zoom clamp (3.0 up / 0.5 down): level unchanged → scroll offsets must not jump. Pinned: task 2 step 4.
- Plain wheel (no Ctrl) must still scroll and must not pivot or preventDefault. Pinned: task 2 step 4.
- Button/`+`/`-` zoom paths must keep today's no-pivot behavior (only the wheel pivots). Pinned: task 2 step 4.
- Lightbox at default zoom must stay `scale(1)` (regression). Pinned: task 4 step 3.
- Real app with math: exactly one scroller and the topbar cannot be scrolled off-screen. Pinned: task 5 step 3 (CDP: `htmlSh === htmlCh`, `scrollTo(0,1000)` leaves `topbar` at top 0).

---

### Task 1: Scrollbar containment (`#content { position: relative }`)

**Files:**
- Modify: `web/style.css` (`#content` block, ~208-212)
- Test: harness eval (mock's `#leak` div)

**Interfaces:** none consumed/produced beyond DOM.

- [ ] **Step 1: Write the failing assertion** — eval: `document.documentElement.scrollHeight - document.documentElement.clientHeight` > 0 (leak present, `#content` still static).
- [ ] **Step 2: Run to verify it fails as designed** — expect leak delta > 0 (the bug).
- [ ] **Step 3: Add `position: relative;` to the `#content` rule** in `web/style.css`.
- [ ] **Step 4: Re-sync harness, navigate, assert delta === 0** and `#content` still scrolls (`content.scrollHeight > content.clientHeight`).
- [ ] **Step 5: Commit** — `git add web/style.css docs/superpowers/plans/2026-12-11-zoom-polish.md && git commit -m "fix: contain KaTeX abs layers so the page root stops scrolling"`

---

### Task 2: Cursor-anchored Ctrl+wheel zoom

**Files:**
- Modify: `web/app.js` (wheel listener added in `9084be0`)
- Test: harness eval

**Interfaces:**
- Consumes: `applyZoom(delta)`, `zoomLevel`, `content` (existing).
- Produces: none new; wheel handler keeps `{ passive: false }`.

Pivot formula (scroll offsets are pre-zoom local px, harness-measured): with `ox = clientX - rect.left`, `oy = clientY - rect.top`, `rect = content.getBoundingClientRect()` captured **before** `applyZoom`:
`content.scrollTop = top + oy/oldZoom - oy/newZoom`, same for Left; skip the re-anchor when `applyZoom` left the level unchanged (clamp).

- [ ] **Step 1: Write the failing assertions** — with `scrollTop = 300`, zoom 1: ctrl-wheel up at `clientY = rect.top + 200` → zoom 1.1 and `scrollTop ≈ 300 + 200/1 - 200/1.1` (318.18 ± 1); from there ctrl-wheel down at `clientY = rect.top + 100` → zoom 1.0 and `scrollTop ≈ 318.18 - 100/1.1 + 100/1` (309.09 ± 1).
- [ ] **Step 2: Run to verify it fails** — today zoom changes but scrollTop stays 300.
- [ ] **Step 3: Rewrite the wheel listener body** per the formula above.
- [ ] **Step 4: Run full battery** — two pivot cases pass; clamps: zoom 3.0 + wheel up → zoom 3, scrollTop untouched; scrollTop 0 at zoom 1.1 + wheel down → scrollTop 0; plain wheel → no preventDefault, no zoom change; `zoom-in-btn` click from scrollTop 300 → scrollTop stays 300.
- [ ] **Step 5: Commit** — `git add web/app.js && git commit -m "feat: ctrl+wheel zoom pivots on the cursor"`

---

### Task 3: Stepper order `− 100% +`

**Files:**
- Modify: `web/index.html` (topbar block, ~13-16)
- Test: harness eval

- [ ] **Step 1: Write the failing assertion** — `#topbar` children ids order: `doc-title, zoom-out-btn, zoom-reset-btn, zoom-in-btn, toc-toggle`.
- [ ] **Step 2: Run to verify it fails** (today `zoom-in-btn` is first).
- [ ] **Step 3: Move the `zoom-in-btn` markup after `zoom-reset-btn`.**
- [ ] **Step 4: Re-sync, assert order passes.**
- [ ] **Step 5: Commit** — `git add web/index.html && git commit -m "feat: zoom stepper order down-value-up"`

---

### Task 4: Lightbox opens at document zoom

**Files:**
- Modify: `web/renderers.js` (`openLightbox`, ~295-318: `let scale = 1, ...`)
- Test: harness eval (real bundled mermaid renders the mock diagram)

**Interfaces:**
- Consumes: `content.style.zoom` (string like `"1.5"` or `""`), existing lightbox DOM (`.lightbox`, `.lightbox-inner`).

- [ ] **Step 1: Write the failing assertion** — zoom to 1.5 (five `zoom-in-btn` clicks), wait for `.diagram-view svg`, click it, wait for `.lightbox`; assert `.lightbox-inner` style transform contains `scale(1.5)`.
- [ ] **Step 2: Run to verify it fails** (today `scale(1)`).
- [ ] **Step 3: Initial scale** — in `openLightbox`, `let scale = parseFloat(document.getElementById("content").style.zoom) || 1, ...`.
- [ ] **Step 4: Run battery** — 1.5 case passes; reset zoom to 100%, click diagram → transform contains `scale(1)`; Escape still closes.
- [ ] **Step 5: Commit** — `git add web/renderers.js && git commit -m "feat: diagram lightbox opens at the current document zoom"`

---

### Task 5: Ship check

**Files:** none modified (verification only)

- [ ] **Step 1:** `cargo test --lib` → 46 passed, 0 failed.
- [ ] **Step 2:** kill running mdview; `cargo build --release` → Finished.
- [ ] **Step 3:** CDP probe on the real exe with the showcase doc (has math): `documentElement.scrollHeight === documentElement.clientHeight`, and after `window.scrollTo(0,1000)`: `window.scrollY === 0` and topbar rect top 0. Also print topbar button order via DOM.
- [ ] **Step 4:** PrintWindow capture light+dark: single scrollbar at right edge; stepper reads `− 100% +`.
- [ ] **Step 5:** Restore `~/.configs/quickmd.ini` from `.bak-field`; stop harness server; close harness tabs; delete `qmd-zoom-harness`; append ledger line to `.superpowers/sdd/design-extensions/progress.md`.