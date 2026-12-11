# Feature status — extension refactor

Maps the "Extended Markdown Rendering Support" spec (phases P0–P8, see
`design-extensions.md`) to what the tree actually implements. Branch `feat/mdview`,
latest commit includes P4 plus the context-menu "Open" addition.

Legend: ✅ done · 🟡 partial · ⬜ not started · ⛔ deferred (documented decision)

## Spec sections

### §2 Markdown syntax — ✅ (one nuance)

| Feature | Status | Notes |
|---|---|---|
| CommonMark + GFM (tables, tasklists, strikethrough, autolinks) | ✅ | comrak extensions |
| Aligned tables, nested tasklists | ✅ | `align` attrs preserved through sanitizer |
| Footnotes + backlinks | ✅ | |
| GitHub heading anchors | ✅ | |
| GitHub alerts (`> [!NOTE]` …) | ✅ | |
| Obsidian callouts | ✅ | |
| Definition lists | ✅ | |
| Superscript / subscript | ✅ | |
| Emoji shortcodes | ✅ | |
| YAML/TOML front matter → collapsible table | ✅ | |
| Safe inline HTML (details/summary/kbd/figure/caption) | ✅ | ammonia allow-list |
| Wiki links / local doc links | 🟡 | Render as links; clicking opens the OS default handler (QuickMD itself when registered → new instance) instead of in-app navigation |

No regex Markdown parsing anywhere — comrak only.

### §3 Images — ✅

- Local images: scoped `quickmd-asset` protocol, canonicalized to the document's folder; traversal blocked (tested).
- Data-URIs: ✅. Remote http(s): placeholder until `allow_remote = true` (default off).
- Missing/out-of-scope images: gray placeholder box (lib.rs).
- Click-to-enlarge zoom/pan lightbox: ✅.
- Audio/video: tags allowed by sanitizer, no autoplay; no dedicated UI.

### §4 Math (KaTeX) — ✅

`$…$`, `$$…$$`, `\(…\)`, `\[…\]`, ` ```math ` fences; theme-aware; `throwOnError:false`
with raw-source fallback; no false positives on code/escapes/currency (tested).

### §5 Diagrams — ✅

- Mermaid 10.9.1 (flowchart, sequence, class, state, ER, pie, gantt, …) and Graphviz DOT via viz.js 2.1.2, fully offline.
- Vector SVG output, theme-matched (dark inverts graphviz via CSS), zoom/pan, source toggle, copy, SVG/PNG export.
- Async with per-(kind, theme, source) cache, 50-block cap, readable errors with source fallback.
- CSP-safe inline styles re-applied via CSSOM + adoptedStyleSheets.

### §6 Tier-2 formats — ✅ for csv/tsv, rest deferred with documentation

- ` ```csv ` / ` ```tsv `: ✅ rendered as aligned tables by a comrak
  `codefence_renderers` plugin (RFC 4180 quoting; 4 unit tests).
- ⛔ Deferred, documented in README + design doc: wavedrom (WaveDrom 3.x parses
  via `new Function` — forbidden by the strict CSP; verified in a harness under
  the app CSP), vega, plotly, geojson, stl, drawio, excalidraw, abc, smiles
  (no offline viewer fits the constraints).

### §7 Code highlighting — ✅ (one partial)

- highlight.js 11.11 core+common eager-safe (lazy scripts), lazy glsl/dockerfile/powershell.
- Custom grammars: toml, batch, hlsl, wgsl (not in hljs).
- `cuda` → highlighted as C++ 🟡 (no CUDA grammar exists; documented).
- Copy button + language label on every block; unknown languages render as plain code; both themes; code never modified.

### §8 Renderer registry — ✅

Lazy script loading, per-document render token (stale async cannot paint),
pipeline Markdown → comrak → sanitize → placeholders → registry upgrade.

### §9 Viewer — 🟡

| Feature | Status |
|---|---|
| Find in page (Ctrl+F, prev/next, highlight) | ✅ |
| Theme toggle (button, Ctrl+Shift+T, system default) | ✅ |
| Open: CLI arg, association, drag-drop, empty-state click, context-menu picker (new instance) | ✅ |
| Context menu: Open / Copy | ✅ |
| Copy selection | ✅ |
| Window/config persistence | ✅ |
| Collapsible TOC | ⬜ P6 |
| Raw/rendered toggle | ⬜ P6 |
| Document zoom | ⬜ P6 |
| Local link navigation (in-app), back/forward history | ⬜ P6 (links currently open via OS handler) |
| Shortcuts Ctrl+O / R / F5 / Home / End | ⬜ P6 (only Ctrl+F, Esc, Ctrl+Shift+T exist) |
| Copy as plain / HTML / Markdown | ⬜ P6 |
| Print / PDF | ⬜ P6 |
| Standalone HTML export | ⬜ P6 |
| Live reload (debounced, scroll-preserving) | ⬜ P6 |
| Optional stats bar | ⬜ P6 |

### §10 Security — ✅

- ammonia allow-list sanitization; scripts, inline handlers, `javascript:` URLs, unsafe SVG, iframes stripped (unit-tested, incl. hostile fixtures inline in tests).
- Strict CSP not weakened; remote requests gated (`allow_remote` off by default).
- Local asset paths canonicalized and scoped to the document folder.
- 10 MB source cap; webview never navigates; external links only via user-initiated system handler.
- 🟡 note: per-image byte caps rely on the asset handler + WebView2; no explicit decompression-bomb budget beyond the source cap.

### §11 Performance — ✅ (final numbers at P8)

- Renderers lazy-init; no engine loads for documents that don't use it; no rerender on theme/search/resize (theme uses CSS + `retheme`).
- Benchmarks in README: exe 10.5 → 15.7 MB; startup 92/33 ms (cold/warm); ~376 MB tree on the showcase doc; ~0.6 ms/render sanitizer overhead. Release-mode render benches are the P8 task.

### §12 Tests — 🟡

- ✅ 37 Rust unit tests (sanitize, front matter, image scoping/traversal, remote gate, link resolution, emoji, prepare-pass regressions) + ignored render benches.
- ✅ `samples/rendering-showcase.md` verified visually in both themes (captures).
- ⬜ Hostile/large/malformed/unicode fixture files (P7) — hostile cases exist inline in unit tests; standalone fixtures not yet written.
- ⬜ No JS test runner (by design: vanilla, no Node); frontend verified by captures.

### §13 Phase order — P0–P4 done, P5–P8 pending

### §14 Deliverables

| Deliverable | Status |
|---|---|
| Source + release exe | ✅ |
| Showcase sample | ✅ |
| Test suite | 🟡 (Rust ✅, fixtures ⬜) |
| Docs (design + README) | ✅ |
| Dependency + license inventory | ✅ README table (per-crate verification at P8) |
| Compatibility matrix | 🟡 README features + known-limitations sections; formal matrix at P8 |
| Before/after performance | 🟡 README bench table (release-mode final at P8) |
| Known limitations | ✅ README |

## Known limitations (current)

1. `cuda` fences highlighted as C++.
2. Inline SVG stripped by the sanitizer.
3. Graphviz dark theme inverts via CSS filter — faint plate rectangle possible.
4. Remote images off by default; AVIF/animated GIF depend on the WebView2 runtime.
5. PlantUML/D2 and other external diagram engines unsupported (offline requirement).
6. `adoptedStyleSheets` accumulate per diagram render (id-scoped, bounded by the 50-diagram cap).
7. Diagram button interactions (copy/export/zoom) not click-tested — no input injection available in the harness.