# QuickMD

A lightweight Markdown viewer for Windows. One small executable, opens in a blink, stays out of the way.

![Light theme](docs/screenshot-light.png)
![Dark theme](docs/screenshot-dark.png)

## Features

- **Small & fast** — a single ~15 MB exe with every rendering engine bundled: no installer, no Node toolchain, no runtime downloads, works fully offline (uses the WebView2 runtime built into Windows 10/11).
- **Extended Markdown** — GitHub Flavored Markdown plus heading anchors, footnotes with backlinks, GitHub alerts (`> [!NOTE]`), Obsidian callouts, definition lists, sup/sub, emoji shortcodes (`:smile:`), `[[wiki links]]`, and YAML/TOML front matter shown as a collapsible table. Rendering is done by [comrak](https://github.com/comrak-rs/comrak) extensions — no regex Markdown parsing.
- **Safe HTML** — a curated subset of inline HTML passes through a strict allow-list sanitizer ([ammonia](https://github.com/rust-ammonia/ammonia)): `details`, `summary`, `kbd`, `figure`, `caption`, and friends. Scripts, inline handlers and `javascript:` URLs are stripped.
- **Code highlighting** — syntax highlighting for ~40 common languages plus TOML, batch, GLSL/HLSL/WGSL, with a language label and a copy button on every block. Grammars load lazily; nothing is highlighted before first paint.
- **Math** — KaTeX renders `$…$`, `$$…$$`, `\(…\)`, `\[…\]` and ` ```math ` fences offline, in both themes. Malformed input falls back to readable source instead of breaking the page.
- **Diagrams** — ` ```mermaid ` and ` ```dot ` fences render to vector SVG with Source/Copy/SVG/PNG/Zoom controls, theme matching, and an error fallback that shows the source. Mermaid covers flowcharts, sequence, class, state, ER, pie, and more; Graphviz covers DOT.
- **CSV / TSV tables** — ` ```csv ` and ` ```tsv ` fences render as aligned tables, with RFC 4180 quoting (embedded commas and newlines) for CSV.
- **Images** — local images resolve relative to the document (scoped to its folder); data-URIs work; remote images are placeholders until you opt in with `allow_remote = true`. Click any image to zoom and pan.
- **Dark / light themes** — follows your system setting by default; switch with the button or `Ctrl+Shift+T`. Diagrams and highlighting follow the theme.
- **Find in page** — `Ctrl+F` slides a search bar in from the top, with match highlighting and prev/next.
- **Viewer tools** — collapsible table of contents (☰) from GitHub-style heading anchors, raw/rendered toggle (`{ }`), document zoom (`Ctrl+=` / `Ctrl+-` / `Ctrl+0`), print or save as PDF (`Ctrl+P`), and live reload that preserves your scroll position when the file changes on disk. Shortcuts: `Ctrl+O`, `Ctrl+R` / `F5`, `Ctrl+Home` / `Ctrl+End`.
- **Context menu** — right-click anywhere for the full control surface: *Open* (native picker, chosen document opens in a **new instance** so your window keeps its place), *Print* and *Print Selection* (selection needs highlighting first), *Copy* / *Copy as HTML* / *Copy as Markdown*, plus mirrors of every topbar control — zoom in/out/reset (live %), table of contents, raw toggle and theme cycling.
- **Links leave the app** — `http(s)`/`mailto` links open in your system browser; local file links open with whatever the OS associates with them. The webview itself never navigates.
- **Multiple ways to open a file** — command line, file association, drag & drop, the empty-state click, or the context menu. The picker starts in the last opened folder.
- **Remembers everything** — window position/size, theme, and last folder persist in `~/.configs/quickmd.ini`.

See [`samples/rendering-showcase.md`](samples/rendering-showcase.md) for a live tour of every supported feature.

## Usage

```
mdview.exe path\to\file.md
```

- Drag a `.md` file onto the window.
- Launch with no arguments and click anywhere in the empty area.
- Right-click → *Open* to pick a file for a new instance.
- Make QuickMD your default `.md` opener (per-user, no admin needed):

  ```
  mdview.exe --register
  ```

  Undo with `reg delete "HKCU\Software\Classes\.md" /f`.

## Building from source

Requires Rust (stable) and the WebView2 runtime (ships with Windows 10/11). No network access is needed: all frontend assets (highlighting grammars, KaTeX, Mermaid, Graphviz) are vendored under `web/vendor/` and embedded into the binary at build time.

```
cd src-tauri
cargo build --release
```

The binary lands at `src-tauri/target/release/mdview.exe`.

## Configuration

`~/.configs/quickmd.ini` (plain INI, created on first run):

```ini
[window]
x = 100
y = 100
width = 900
height = 700
maximized = false

[general]
theme = system        ; system | light | dark
last_folder = C:\notes
allow_remote = false  ; true to load remote (http/https) images
```

## Bundled assets & licenses

Everything below ships inside the exe; no component phones home. The full
inventory with verified license texts lives in
[`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md).

| Component | Version | License | Role |
|---|---|---|---|
| [Tauri](https://tauri.app) (+ dialog, opener plugins) | 2.13 / 2.9 / 2.7 | MIT or Apache-2.0 (MIT chosen) | App shell |
| [comrak](https://github.com/comrak-rs/comrak) | 1.4 | BSD-2-Clause (+ MIT/BSD derived parts) | Markdown → HTML |
| [ammonia](https://github.com/rust-ammonia/ammonia) | 4.2 | MIT or Apache-2.0 (MIT chosen) | HTML sanitizer |
| [highlight.js](https://highlightjs.org) | 11.11 | BSD-3-Clause | Code highlighting |
| [KaTeX](https://katex.org) | 0.16.11 | MIT | Math rendering |
| [Mermaid](https://mermaid.js.org) | 10.9.1 | MIT | Diagrams |
| [viz.js](https://github.com/mdaines/viz.js) | 2.1.2 | MIT (embeds Graphviz 2.40.1 EPL-2.0, Expat 2.2.5 and Emscripten 1.37.36 as object code; source pointers in the inventory) | Graphviz DOT |

## Compatibility

| Environment | Status |
|---|---|
| Windows 10 (1809+) / Windows 11, x86_64 | ✅ tested |
| WebView2 Evergreen runtime | required; preinstalled on Windows 11, installed with Edge on Windows 10 |
| Offline | ✅ no network at runtime; remote images only if `allow_remote = true` |
| Feature-by-feature support (Markdown syntax, formats, viewer) | see [`docs/feature-status.md`](docs/feature-status.md) |

## Benchmarks

Measured on a typical dev machine; "beta" is the pre-extension release, "current" includes the full rendering pipeline (P8 release build).

| Metric | Beta | Current |
|---|---|---|
| Executable size | 10.5 MB | 15.8 MB (+ Mermaid, Graphviz, KaTeX, highlighting) |
| Startup to window (cold / warm) | 72 / 48 ms | 246 / 32 ms (cold = first launch of a fresh build, includes one-time AV scan; warm is steady-state) |
| Memory, process tree | ~336 MB | ~408 MB (showcase document, 7 processes) |
| Markdown render, 395 KB doc | — | ~1.2 ms per render (release) |
| Full-pipeline overhead (sanitize + anchors + asset rewrite) | — | ~0.04 ms per render (release) |
| Small doc (0.5 KB) / 300 code fences | — | ~0.03 / ~0.26 ms per render (release) |

Renderers initialize lazily: a document with no math, diagrams, or unknown languages never loads those engines.

## How it's built

Rust + [Tauri v2](https://tauri.app) with a vanilla HTML/CSS/JS frontend and no build step — which is why the whole thing stays this small. The render pipeline is a single Rust choke point: comrak parses and extends Markdown, a prepare pass normalizes code fences and math markers, ammonia sanitizes, and local images are rewritten onto a scoped custom protocol. The frontend then upgrades placeholders (highlighting, math, diagrams) through a small renderer registry that guards against stale async results. Design notes live in [`docs/design-extensions.md`](docs/design-extensions.md).

## Known limitations

See [`ROADMAP.md`](ROADMAP.md) for the full list of unimplemented features,
deferral reasons, and candidate next work. Summary of current rough edges:

- `cuda` fences are highlighted as C++ (no CUDA grammar in highlight.js).
- Inline SVG in Markdown is stripped by the sanitizer; use ` ```dot ` fences or image files instead.
- Graphviz diagrams in dark theme are inverted via CSS, which can show a faint plate rectangle.
- Remote images are off by default; AVIF and animated GIF support depends on the installed WebView2 runtime.
- PlantUML, D2, and other external diagram engines are not supported (offline requirement).
- WaveDrom timing diagrams are not rendered: WaveDrom 3.x compiles its source with `new Function`, which the strict CSP forbids, and weakening it globally is not an option. ` ```wavedrom ` fences show as plain code.
- Other tier-2 formats (vega, plotly, geojson, stl, drawio, excalidraw, abc, smiles) are unsupported offline: each needs an eval-based parser, remote map tiles, or a full interactive editor. See [`docs/design-extensions.md`](docs/design-extensions.md).