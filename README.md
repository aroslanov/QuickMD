# QuickMD

A lightweight Markdown viewer for Windows. One small executable, opens in a blink, stays out of the way.

![Light theme](docs/screenshot-light.png)
![Dark theme](docs/screenshot-dark.png)

## Features

- **Small & fast** — a single ~10 MB exe. No installer, no Node toolchain, no runtime downloads (uses the WebView2 runtime built into Windows 10/11).
- **GitHub Flavored Markdown** — tables, task lists, strikethrough, code blocks, autolinks via [comrak](https://github.com/comrak-rs/comrak).
- **Dark / light themes** — follows your system setting by default; switch with the button or `Ctrl+Shift+T`.
- **Find in page** — `Ctrl+F` slides a search bar in from the top, with match highlighting and prev/next.
- **Copy selection** — select text, right-click, *Copy*.
- **Three ways to open a file** — command line, file association, or drag & drop. With no file loaded, click the empty area to get the native Open dialog, which starts in the last opened folder.
- **Remembers everything** — window position/size, theme, and last folder persist in `~/.configs/quickmd.ini`.

## Usage

```
mdview.exe path\to\file.md
```

- Drag a `.md` file onto the window.
- Launch with no arguments and click anywhere in the empty area.
- Make QuickMD your default `.md` opener (per-user, no admin needed):

  ```
  mdview.exe --register
  ```

  Undo with `reg delete "HKCU\Software\Classes\.md" /f`.

## Building from source

Requires Rust (stable) and the WebView2 runtime (ships with Windows 10/11).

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
```

## How it's built

Rust + [Tauri v2](https://tauri.app) with [comrak](https://github.com/comrak-rs/comrak) for Markdown, and a vanilla HTML/CSS/JS frontend with no build step — which is why the whole thing stays this small.