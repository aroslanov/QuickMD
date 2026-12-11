# QuickMD extended rendering — design

Status: approved direction (spec of 2026-12-10). This document is the build record; phase status is updated as work lands.

## 1. Audit of the current tree

Already implemented and verified: CommonMark + GFM (tables with alignment, task lists, strikethrough, autolinks), footnotes, light/dark/system themes, Ctrl+F search with marks, select→copy context menu, drag & drop, native Open dialog remembering the last folder, window/theme/last-folder persistence, strict CSP, `--register` file association. Release exe 10,543,104 B.

Gaps versus the spec: no HTML sanitization (`render.unsafe = true` + `innerHTML`), no image path resolution (relative `src` is meaningless against the embedded origin), no syntax highlighting, no math, no diagrams, no front matter, no TOC/navigation/viewer features, remote images unrestricted, no resource limits.

## 2. Invariants

Single exe, offline, vanilla frontend, Rust + Tauri v2 + WebView2 + comrak. No Node/npm/Python on the user machine. Lazy-initialize specialized renderers. Viewer, not editor. Existing shortcuts and behavior preserved.

## 3. Rendering pipeline (target)

```
Markdown source
  → comrak (GFM + extensions, unsafe=true for tasklist checkboxes)
  → ammonia sanitize (explicit allowlist)            [Rust]
  → transforms: front matter table, image src scoping/remote gate,
    link rel/target, alignment style→class            [Rust]
  → RenderPayload → innerHTML of sanitized HTML      [frontend]
  → registry upgrade pass: fence-language placeholders,
    math spans (DOM walk), alerts/callouts            [frontend, lazy]
```

Sanitizing in Rust gives one choke point and unit-testable rules; frontend transforms only ever add nodes they construct themselves.

## 4. Security decisions

- **ammonia allowlist**: structural + formatting tags; `input[type=checkbox][disabled]` (task lists); `details/summary`, `kbd`, `mark`, `figure`, `figcaption`, `sup`, `sub`; `img` (src/alt/width/height/title); `a` (href/title). Strip: `script`, `style`, `iframe`, `object`, `embed`, `form`, all `on*` attributes, `javascript:`/`vbscript:` URLs, `style` attributes. comrak table alignment (`style="text-align:…"`) is rewritten to classes **before** sanitize so alignment survives without allowing `style`.
- **Inline SVG**: stripped. SVG reachable only through `<img src>`, where browsers disable scripting. Documented as a limitation.
- **External links**: anchor clicks intercepted in the frontend and handed to the system browser via the opener plugin; anchors get `target="_blank" rel="noopener noreferrer"`; in-webview navigation to http(s) blocked.
- **Remote resources**: new `[general] allow_remote` preference, default **off**. When off, remote `img src` is replaced with a placeholder at transform time. CSP is not weakened for renderers; remote img was already permitted by today's CSP and the gate lives in the pipeline.
- **Local assets**: custom `quickmd-asset://` protocol. Paths canonicalized; scope = parent directory of the opened document (recursive); traversal, UNC and symlink escapes rejected; percent-decoding applied; MIME by extension; missing file → frontend placeholder tile.
  Windows gotchas (verified in P2): `canonicalize` yields `\\?\`-prefixed backslash paths that must be stripped; and WebView2 only routes custom schemes via wry's workaround, so emitted URLs are `http://quickmd-asset.localhost/<pct-encoded>` and wry reverts them to `quickmd-asset://localhost/…` before the handler sees them.
- **IPC surface**: unchanged (`core:default` + own commands). Page scripts can only come from `'self'` under CSP, and sanitized documents cannot inject scripts, so the global Tauri bridge stays acceptable. Residual risk documented.
- **Resource limits**: source > 10 MB → refuse with in-window error; math input per span capped (20 kB) → raw text on overflow; mermaid blocks > 50 per document render the first 50 with a note; images capped by CSS `max-width` + `loading="lazy"`.
- **Build tracking**: tauri-build only emits `rerun-if-changed` for `tauri.conf.json` and `capabilities/`; `build.rs` now also emits it for `../web`, otherwise frontend edits are silently not re-embedded into release builds (cost several debugging cycles in P4).

## 5. Renderer registry (frontend)

`web/renderers.js`: a map `id → { aliases, script, render(el), theme?, cleanup?, export? }`. The upgrade pass walks `code.language-X` nodes and dispatches by alias; unknown languages keep today's plain-block behavior plus a label. Each renderer runs async and checks a per-document render token before painting, so a result for a closed/replaced document can never land. Zoom/pan lightbox shared by images and diagrams.

## 6. Per-feature decisions

- **Highlighting**: highlight.js (BSD-3), curated grammar bundle plus small custom grammars for WGSL/CUDA where missing. Copy button + language label per block; optional line numbers (CSS counters, off by default); horizontal scroll for long lines; original text untouched.
- **Math**: KaTeX (MIT), lazily loaded. DOM walk finds `$…$`, `$$…$$`, `\(…\)`, `\[…\]` outside `pre/code`; currency-safe heuristic (non-space at delimiters, closing `$` not followed by a digit). `throwOnError:false` → malformed expressions render as raw source in an error style. Theme colors via CSS variables.
- **Mermaid**: vendored bundle (10.9 UMD, single file), lazy. Theme mapped to app theme; source toggle, copy source, SVG/PNG export, zoom/pan lightbox; errors fall back to the source view with a message. The app CSP (`style-src 'self'`) drops parser-inserted style attributes and `<style>` blocks, which would strip mermaid's sizing and theme fills; `renderers.js` re-applies them through CSSOM and `adoptedStyleSheets` (CSP permits those — they are not markup-inserted styles). Verified in a browser harness with the same CSP: diagram renders 43x215 instead of stretching to 1187x5996.
- **Graphviz**: `dot`/`graphviz` fences via viz.js 2.1.2 (asm.js Graphviz 2.40.1). Chose viz.js core + `full.render.js` (~1.9 MB) over @hpcc-js/wasm: same fidelity, one less moving part, and the core/full split must be loaded in that order (full.render.js only patches an existing `window.Viz`). Same diagram UX as Mermaid; dark theme inverts the black-on-white SVG.
- **Alerts / callouts**: DOM transform of blockquotes starting `[!NOTE]…` and Obsidian `[!type]` with custom title and `+`/`-` collapsible body (rendered as `details`).
- **Definition lists / sup / sub / emoji / wiki links**: comrak extensions where they exist; otherwise narrow, escape-aware DOM post-processing (never regex over whole documents).
- **Front matter**: YAML/TOML block at document start detected in Rust, surfaced as a collapsible metadata table field on the payload.
- **Images**: asset protocol + `data:` + gated remote; click-to-enlarge lightbox with zoom/pan; copy/save via the existing context menu.
- **Audio/video**: native `<video>`/`<audio>` with `controls`, no autoplay, allowed in the allowlist — WebView2 handles them; marked optional.
- **Secondary formats**: CSV/TSV rendered by a comrak `codefence_renderers` plugin (RFC 4180 quoting). Evaluated and **deferred**: vega, vega-lite, plotly, geojson/topojson, stl, drawio, excalidraw, abc, smiles, plantuml (needs JVM or a remote service), d2. **WaveDrom also deferred** (decided at P5, after vendoring and CSP-harness testing): WaveDrom 3.x parses WaveJSON via `new Function`, which the strict CSP forbids; bypassing it needs a hand-rolled JSON5 parser for an out-of-§6 format, and strict JSON is too restrictive because WaveJSON uses unquoted keys. Recorded in the compatibility matrix, not silently dropped.
- **Viewer**: collapsible TOC sidebar from headings; raw/rendered toggle; document zoom (Ctrl+±); local markdown link navigation + back/forward history; Ctrl+O, Ctrl+R/F5, Ctrl+Home/End; copy as plain text / HTML / original Markdown; print stylesheet + PDF via system dialog; standalone HTML export; optional document statistics. Live file-change monitoring (debounced mtime poll) preserving scroll ratio.

## 7. Phases

| Phase | Content | Status |
|---|---|---|
| P0 | Audit + baseline benchmark | done (numbers in README bench section) |
| P1 | This design | done |
| P2 | Security: sanitizer, link policy, remote gate, asset scope, limits; comrak extensions, images, extended CSS | done (36 unit tests; both themes verified visually) |
| P3 | Highlighting (lazy grammars) + math (KaTeX) + renderer registry | done (vendored hljs 11 + KaTeX 0.16; custom grammars for toml/batch/hlsl/wgsl; cuda→cpp; both themes verified) |
| P4 | Mermaid + Graphviz + registry | done (mermaid 10.9 UMD + viz.js 2.1.2 asm.js; CSP-safe inline-style re-application via CSSOM/adoptedStyleSheets; both themes verified) |
| P5 | Secondary formats (csv/tsv via comrak plugin; wavedrom + rest deferred, documented) | done (4 unit tests; wavedrom deferred — parser needs unsafe-eval) |
| P6 | Viewer improvements | done (TOC, raw toggle, zoom, shortcuts, copy-as, print, standalone export, live reload; 44 unit tests + interactive harness + both-theme captures) |
| P7 | Showcase + hostile fixtures + test suite | done (malicious/broken/unicode fixtures + inertness invariant tests; both-theme captures) |
| P8 | Final benchmark, README, license + compatibility matrices | planned |

## 8. Testing

Rust unit tests for sanitize rules, front matter, image scoping/traversal, and the `allow_remote` preference. Ignored render benches (`cargo test --lib -- --ignored --nocapture`). Fixtures: `samples/rendering-showcase.md`, `malicious.md`, `large.md`, `broken.md` (invalid LaTeX, invalid mermaid, missing images), `unicode.md`. Frontend verified by captures in both themes plus the showcase document; no JS test runner is added (vanilla, no Node).

## 9. License inventory

Filled in at P8. Expected: tauri MIT/Apache-2.0, comrak MIT, ammonia MPL-2.0, KaTeX MIT, Mermaid MIT, highlight.js BSD-3-Clause, tauri-plugin-opener MIT/Apache-2.0 — each verified against its actual LICENSE before the final inventory. (WaveDrom dropped at P5.)

## 10. Known limitations to document

Inline SVG stripped; PlantUML/D2 unsupported offline; secondary formats above deferred; remote images off by default; AVIF/GIF animation depend on the installed WebView2 runtime; export embeds data/remote images but not arbitrary local files beyond the document scope.