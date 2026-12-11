# QuickMD roadmap

Everything below is **not implemented** today. Items are grouped by why they
are out, with what would unblock each. See [`docs/feature-status.md`](docs/feature-status.md)
for what *is* implemented and [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md)
for what ships in the binary.

## A. Deferred by a hard constraint (offline / strict CSP / viewer-not-editor)

| Feature | Blocker | What would unblock it |
|---|---|---|
| WaveDrom timing diagrams | WaveDrom 3.x compiles source with `new Function`; the app's strict CSP (`script-src 'self'`) forbids it and must not be weakened globally | Upstream JSON-only parse mode, or a hand-rolled WaveJSON parser (~few hundred lines, no eval) |
| vega / vega-lite charts | Parser/validator stack expects eval or a Node runtime; bundle is huge for a viewer | A pre-compiled, eval-free bundle if one ever exists; otherwise stays out |
| plotly | Full interactive charting runtime, ~3 MB+ minified, wants its own event loop | Same as vega; low priority for a read-only viewer |
| geojson maps | Meaningful maps need remote tile servers (network) | An offline rasterizer for simple GeoJSON (no basemap) — feasible, unstarted |
| drawio / excalidraw | These are editors, not renderers; embedding means shipping their whole app | Out of scope for a viewer; revisit only if a static-export mode appears |
| SMILES chemical structures | Needs a chemistry rendering library; none is small + offline + license-clean | svgjs-chem or similar if it ever packages cleanly |
| PlantUML / D2 / external diagram engines | Require a Java/binary/remote backend | Never under the offline requirement |
| Back/forward in-app history | Superseded by design decision: external links open in the OS handler, and "Open" spawns a new instance | A preference to keep navigation in-window (undecided) |

## B. Feasible, not started (candidate next work)

| Feature | Effort | Notes |
|---|---|---|
| ABC notation (sheet music) | S–M | abcjs is MIT and eval-free; would fit the existing lazy-renderer registry |
| STL mesh preview | M | A minimal offline STL rasterizer (no three.js needed) or three.js as an ES module; zoom/pan already exists for images |
| CUDA syntax highlighting | S | No hljs grammar exists; a small hand-written grammar (~50 rules) would cover the common cases |
| Safe inline SVG subset | M | Currently stripped entirely; a dedicated SVG sanitizer (no scripts, no external refs, no animation) could admit simple diagrams |
| Stats bar (word/char/reading time) | S | Spec-optional; was deliberately skipped |
| Graphviz dark-theme plate artifact | S | The CSS invert filter can show a faint rectangle; needs a background-aware theme pass in the dot renderer |
| `adoptedStyleSheets` recycling | S | Sheets accumulate per diagram render (bounded by the 50-diagram cap); recycle on document reload |
| AVIF / animated GIF guarantees | S | Depends on the installed WebView2 runtime; could detect and warn |
| Huge-document memory guard | M | Field test: a 5.5 MB doc renders and stays responsive, but the WebView2 process tree peaks at ~2.3 GB RAM (DOM size, not the Rust pipeline, which is ms-scale). A soft warning above ~2 MB, or chunked rendering, would bound this |

## C. Process / distribution

| Item | Status | Notes |
|---|---|---|
| Code signing | Not done | Unsigned exe triggers SmartScreen on first run; needs a certificate + signing step in the release flow |
| Automated release artifacts | Not done | Release exe is built manually (`cargo build --release`); no CI, no installer, no update channel — by design for now |
| JS test runner | Never (by design) | Vanilla frontend, no Node; frontend is verified via the browser harness with a mocked Tauri API + real-app captures instead |
| Linux / macOS | Never (by design) | Windows-only: INI config, HKCU file association, WebView2 assumption |

## D. Known cosmetic limitations (tracked, low priority)

- `cuda` fences highlight as C++ (see B).
- Inline SVG stripped (see B).
- Graphviz dark theme faint plate (see B).
- Remote images off by default (`allow_remote = true` to opt in); placeholder shown otherwise.