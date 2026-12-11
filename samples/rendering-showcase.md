---
title: Rendering Showcase
tags: demo, markdown, quickmd
---

# Rendering Showcase

This document exercises every rendering feature QuickMD supports. Open it in
both themes and check each section.

## Text basics

**bold**, *italic*, ***bold italic***, ~~strikethrough~~, ==highlight== is not
standard but <mark>mark</mark> works, `inline code`, and autolinks:
www.rust-lang.org — plus emoji :smile: :tada: :crystal_ball:.

Superscript x^2^ and subscript H~2~O. Keyboard keys: <kbd>Ctrl</kbd>+<kbd>S</kbd>.

## Tables with alignment

| Left | Center | Right |
|:-----|:------:|------:|
| a    | b      | c     |
| longer text here | mid | 12345 |

## Task lists

- [x] shipped feature
- [ ] planned feature
  - [x] nested item

## Footnotes

QuickMD is offline first[^1]. See also the spec[^2].

[^1]: No network required for core rendering.
[^2]: Extended Markdown Rendering Support spec.

## Definition lists

QuickMD
: A lightweight Markdown viewer.

WebView2
: The rendering runtime on Windows.

## Alerts and callouts

> [!NOTE]
> This is a GitHub-style note alert.

> [!TIP]
> Tips render as callouts too.

> [!warning] Obsidian-style with custom title
> Lowercase type, custom title, and collapsible body below.

## Safe HTML

<details>
<summary>Click to expand</summary>

Hidden content inside a details element.

</details>

<figure>
<img src="assets/pixel.png" alt="An 8x8 red pixel" width="64" height="64">
<figcaption>A local image, scoped to the document folder.</figcaption>
</figure>

Data URI image: <img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==" alt="data uri pixel" width="32" height="32">

Remote image (placeholder while remote images are disabled):
<img src="https://example.com/remote.png" alt="remote">

## Wikilinks

Related note: [[Other Note]] and [[Some Page|aliased]].

## Math

Inline: $e^{i\pi} + 1 = 0$ and LaTeX style \( \sqrt{4} \).

Display:

$$\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}$$

Currency is not math: it costs $5 and $10, but `code $x^2$ stays literal`.

Malformed stays readable and red: $\notacommand{x}$

## Code

```rust
fn main() {
    println!("Hello, QuickMD!");
}
```

```python
def greet(name: str) -> str:
    # comment
    return f"Hello, {name}!"
```

```toml
[package]
name = "quickmd"
deps = ["comrak", "ammonia"]
```

```wgsl
@fragment
fn main() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}
```

```powershell
if ($true) { Write-Host "Hi" }
```

```diff
- old line
+ new line
```

```mermaid
graph TD;
    A-->B;
    B-->C;
```

```dot
digraph G {
    rankdir=LR;
    a -> b -> c;
    b -> d;
}
```

## Hostile input (must be inert)

<script>alert('xss')</script>

<img src="x" onerror="alert('xss')">

[javascript link](javascript:alert('xss'))

<iframe src="https://evil.example"></iframe>

<div style="color:red" onclick="alert('xss')">styled and handlered</div>

The four blocks above must render as inert text or stripped markup: no dialogs,
no iframes, no script execution.
## CSV / TSV (P5)

```csv
name,qty,note
"<commas, ""quotes""",2,"multi
line"
plain,3,simple
```

```tsv
host	status	count
web	 up 	42
db	 down	0
```
