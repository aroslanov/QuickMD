use ammonia::Builder;
use comrak::adapters::{CodefenceMeta, CodefenceRendererAdapter};
use comrak::options::Plugins;
use comrak::{markdown_to_html_with_plugins, Options};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::mem;
use std::path::Path;
use std::sync::OnceLock;

/// Documents larger than this are refused instead of rendered (resource limit).
pub const MAX_SOURCE_BYTES: usize = 10 * 1024 * 1024;

/// Render Markdown (CommonMark + GFM + the extensions QuickMD supports) to HTML.
pub fn render(markdown: &str) -> String {
    let mut options = Options::default();
    let ext = &mut options.extension;
    ext.strikethrough = true;
    ext.table = true;
    ext.autolink = true;
    ext.tasklist = true;
    ext.footnotes = true;
    ext.superscript = true;
    ext.subscript = true;
    ext.description_lists = true;
    ext.alerts = true; // GitHub-style > [!NOTE]
    ext.ofm_callouts = true; // Obsidian > [!tip] callouts
    ext.math_dollars = true;
    ext.math_dollars_block = true;
    ext.math_latex = true;
    ext.math_code = true;
    ext.shortcodes = true; // :emoji:
    ext.wikilinks_title_after_pipe = true;
    ext.wikilinks_title_before_pipe = true;
    // comrak emits tasklist checkboxes as raw <input> HTML; without this they render as literal text.
    // Sanitization happens downstream in `sanitize`, so unsafe rendering stays scoped to our own output.
    options.render.r#unsafe = true;
    let mut plugins = Plugins::default();
    for lang in ["csv", "tsv"] {
        plugins.render.codefence_renderers.insert(lang.to_string(), &TIER2);
    }
    markdown_to_html_with_plugins(markdown, &options, &plugins)
}

/// P5 tier-2 fences: `csv`/`tsv` become aligned tables.
/// (WaveDrom was evaluated and deferred: its 3.x parser compiles source with
/// `new Function`, which the strict CSP forbids; see README limitations.)
struct Tier2Fences;

impl CodefenceRendererAdapter for Tier2Fences {
    fn write(&self, out: &mut dyn fmt::Write, fence: &CodefenceMeta<'_>) -> fmt::Result {
        match fence.lang {
            "csv" | "tsv" => write_table(out, fence.code, fence.lang == "tsv"),
            _ => Ok(()),
        }
    }
}

static TIER2: Tier2Fences = Tier2Fences;

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// First row becomes the header. Quoted fields (RFC 4180) may contain the
/// delimiter and newlines; an unquoted quote mid-field stays literal.
fn write_table(out: &mut dyn fmt::Write, code: &str, tsv: bool) -> fmt::Result {
    let delim = if tsv { '\t' } else { ',' };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut it = code.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' if quoted => {
                if it.peek() == Some(&'"') {
                    it.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            }
            '"' if !quoted && field.is_empty() => quoted = true,
            '\r' => {}
            '\n' if quoted => field.push('\n'),
            '\n' => {
                row.push(mem::take(&mut field));
                rows.push(mem::take(&mut row));
            }
            c if c == delim && !quoted => row.push(mem::take(&mut field)),
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    if rows.is_empty() {
        return Ok(());
    }
    writeln!(out, "<table>")?;
    for (i, row) in rows.iter().enumerate() {
        writeln!(out, "<{}>", if i == 0 { "thead><tr" } else { "tr" })?;
        for cell in row {
            write!(out, "<{0}>{1}</{0}>", if i == 0 { "th" } else { "td" }, escape(cell))?;
        }
        if i == 0 {
            writeln!(out, "</tr></thead><tbody>")?;
        } else {
            writeln!(out, "</tr>")?;
        }
    }
    writeln!(out, "</tbody></table>")
}

/// ammonia default tag set plus the tags QuickMD needs beyond it
/// (`input` for task lists, `video`/`audio` for optional media).
const TAGS: &[&str] = &[
    "a", "abbr", "acronym", "area", "article", "aside", "b", "bdi", "bdo", "blockquote", "br",
    "caption", "center", "cite", "code", "col", "colgroup", "data", "dd", "del", "details", "dfn",
    "div", "dl", "dt", "em", "figcaption", "figure", "footer", "h1", "h2", "h3", "h4", "h5", "h6",
    "header", "hgroup", "hr", "i", "img", "ins", "kbd", "li", "map", "mark", "nav", "ol", "p",
    "pre", "q", "rp", "rt", "rtc", "ruby", "s", "samp", "small", "span", "strike", "strong", "sub",
    "summary", "sup", "table", "tbody", "td", "th", "thead", "time", "tr", "tt", "u", "ul", "var",
    "wbr", "input", "video", "audio",
];

/// Attribute allowlist: ammonia's defaults for the tags that carry them, plus
/// the additions QuickMD needs. Setting this map replaces the defaults, so the
/// defaults are restated here.
fn tag_attributes() -> HashMap<&'static str, HashSet<&'static str>> {
    let mut m: HashMap<&'static str, HashSet<&'static str>> = HashMap::new();
    let mut put = |k: &'static str, v: &'static [&'static str]| {
        m.insert(k, v.iter().copied().collect());
    };
    put("a", &["href", "hreflang"]);
    put("bdo", &["dir"]);
    put("blockquote", &["cite"]);
    put("col", &["align", "char", "charoff", "span"]);
    put("colgroup", &["align", "char", "charoff", "span"]);
    put("del", &["cite", "datetime"]);
    put("hr", &["align", "size", "width"]);
    put("img", &["align", "alt", "height", "src", "width"]);
    put("ins", &["cite", "datetime"]);
    put("ol", &["start"]);
    put("q", &["cite"]);
    put("table", &["align", "char", "charoff", "summary"]);
    put("tbody", &["align", "char", "charoff"]);
    put("td", &["align", "char", "charoff", "colspan", "headers", "rowspan"]);
    put("tfoot", &["align", "char", "charoff"]);
    put(
        "th",
        &["align", "char", "charoff", "colspan", "headers", "rowspan", "scope"],
    );
    put("thead", &["align", "char", "charoff"]);
    put("tr", &["align", "char", "charoff"]);
    put("input", &["type", "checked", "disabled"]);
    put("video", &["src", "controls", "muted", "loop", "preload"]);
    put("audio", &["src", "controls", "muted", "loop", "preload"]);
    m
}

/// Classes comrak emits for footnotes, task lists, alerts and callouts.
/// `allowed_classes` replaces the default (empty) map, so listing a tag here
/// is what enables its `class` attribute — and only these exact names survive.
fn allowed_classes() -> HashMap<&'static str, HashSet<&'static str>> {
    let mut m: HashMap<&'static str, HashSet<&'static str>> = HashMap::new();
    let mut put = |k: &'static str, v: &'static [&'static str]| {
        m.insert(k, v.iter().copied().collect());
    };
    put("section", &["footnotes"]);
    put("sup", &["footnote-ref"]);
    put("a", &["footnote-backref"]);
    put("ul", &["contains-task-list"]);
    put("li", &["task-list-item"]);
    put("input", &["task-list-item-checkbox"]);
    put(
        "div",
        &[
            "markdown-alert",
            "markdown-alert-note",
            "markdown-alert-tip",
            "markdown-alert-important",
            "markdown-alert-warning",
            "markdown-alert-caution",
            "callout",
            "callout-title",
            "callout-content",
        ],
    );
    put("p", &["markdown-alert-title"]);
    m
}

fn sanitizer() -> &'static Builder<'static> {
    static B: OnceLock<Builder<'static>> = OnceLock::new();
    B.get_or_init(|| {
        let mut builder = Builder::new();
        builder.tags(TAGS.iter().copied().collect());
        builder.tag_attributes(tag_attributes());
        builder.allowed_classes(allowed_classes());
        // `id` keeps heading anchors and footnote backlinks working.
        builder.generic_attributes(["title", "lang", "id"].iter().copied().collect());
        // All data-* attributes (comrak's data-math-style/data-callout/data-footnote-*,
        // our own data-lang). data-* cannot execute script, so a prefix is safe
        // where arbitrary attributes would not be.
        builder.generic_attribute_prefixes(["data-"].iter().copied().collect());
        // `data` is needed for inline images/audio/video; anchors with data: hrefs
        // are blocked in the frontend click handler (nothing but http(s)/mailto/
        // fragments may navigate), and iframes/objects/forms are not in TAGS.
        builder.url_schemes(
            ["http", "https", "mailto", "data"]
                .iter()
                .copied()
                .collect(),
        );
        builder
    })
}

/// Strip everything the allowlist does not cover: scripts, event handlers,
/// javascript: URLs, iframes, style attributes, inline SVG, unknown tags.
pub fn sanitize(html: &str) -> String {
    sanitizer().clean(html).to_string()
}

/// Pre-sanitize rewrite over comrak's own output: fence languages must survive
/// sanitization without allowing `class` (arbitrary `language-*` names cannot be
/// enumerated in the class allowlist). Table alignment needs no rewrite — comrak
/// emits `align="left|right|center"` attributes, which are in the allowlist.
pub fn prepare(html: &str) -> String {
    static CODE_LANG: OnceLock<Regex> = OnceLock::new();
    let code_lang =
        // The trailing `>` must be part of the match: the replacement emits its
        // own, and leaving the original would prefix the code with `>`.
        CODE_LANG.get_or_init(|| Regex::new(r#"<code class="language-([^"\s>]+)">"#).unwrap());
    code_lang.replace_all(html, "<code data-lang=\"$1\">").into_owned()
}

/// GitHub-style anchor ids for headings: lowercase, punctuation dropped,
/// spaces → hyphens, duplicates suffixed `-1`, `-2`, … Applied to comrak's
/// output (headings are always bare `<h1>`…`<h6>` there, so the regex cannot
/// match user HTML — that only exists after sanitization, which runs later).
pub fn heading_ids(html: &str) -> String {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    let open = OPEN.get_or_init(|| Regex::new(r"<h([1-6])>").unwrap());
    let mut out = String::with_capacity(html.len() + 64);
    let mut last = 0;
    let mut seen: HashMap<String, usize> = HashMap::new();
    for caps in open.captures_iter(html) {
        let m = caps.get(0).unwrap();
        let lvl = &caps[1];
        let close = format!("</h{lvl}>");
        // Headings are block-level and cannot nest, so the first matching
        // close tag ends this heading.
        let Some(end) = html[m.end()..].find(&close) else {
            continue;
        };
        let inner = &html[m.end()..m.end() + end];
        out.push_str(&html[last..m.start()]);
        let base = slug(&strip_tags(inner));
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        let id = if *n == 1 { base } else { format!("{base}-{}", *n - 1) };
        out.push_str(&format!("<h{lvl} id=\"{id}\">{inner}</h{lvl}>"));
        last = m.end() + end + close.len();
    }
    out.push_str(&html[last..]);
    out
}

/// Heading text → slug: drop markup, unescape entities, keep Unicode
/// letters/digits/spaces/hyphens/underscores, lowercase, spaces → hyphens.
fn slug(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
            out.push(if c == ' ' { '-' } else { c });
        }
    }
    if out.is_empty() {
        out.push_str("heading");
    }
    out
}

/// Remove tags and unescape the five basic entities (enough for slugs).
fn strip_tags(html: &str) -> String {
    static TAG: OnceLock<Regex> = OnceLock::new();
    let tag = TAG.get_or_init(|| Regex::new(r"<[^>]*>").unwrap());
    let text = tag.replace_all(html, "");
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// Split a leading YAML/TOML front matter block delimited by `---` lines.
pub fn split_front_matter(src: &str) -> (Option<String>, String) {
    let mut iter = src.lines();
    if iter.next().map(|l| l.trim_end_matches('\r')) != Some("---") {
        return (None, src.to_string());
    }
    let mut pos = match src.find('\n') {
        Some(n) => n + 1,
        None => return (None, src.to_string()),
    };
    let mut block = String::new();
    loop {
        let line_end = src[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(src.len());
        let line = src[pos..line_end].trim_end_matches('\r');
        if line == "---" {
            let rest_start = if line_end == src.len() { src.len() } else { line_end + 1 };
            return (Some(block), src[rest_start..].to_string());
        }
        block.push_str(line);
        block.push('\n');
        if line_end == src.len() {
            break;
        }
        pos = line_end + 1;
    }
    (None, src.to_string())
}

/// Render front matter as a collapsible metadata table. Values are HTML-escaped
/// here; the result only ever passes through our own markup.
fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn front_matter_html(raw: &str) -> String {
    let mut rows = String::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = match line.split_once(':') {
            Some((k, v)) => (k, v.trim()),
            None => match line.split_once('=') {
                Some((k, v)) => (k, v.trim()),
                None => (line, ""),
            },
        };
        if key.is_empty() {
            rows.push_str(&format!("<tr><td colspan=\"2\"><code>{}</code></td></tr>\n", html_escape(line)));
        } else {
            rows.push_str(&format!(
                "<tr><th>{}</th><td>{}</td></tr>\n",
                html_escape(key),
                html_escape(value)
            ));
        }
    }
    format!(
        "<details class=\"frontmatter\"><summary>Document metadata</summary><table>{rows}</table></details>\n",
        rows = rows
    )
}

/// Read a Markdown source file. UTF-8, tolerant of a leading BOM.
/// Maps IO errors to human-readable messages.
pub fn read_source(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map(|s| s.strip_prefix('\u{FEFF}').unwrap_or(&s).to_string())
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_renders_h1() {
        assert!(render("# Hello").contains("<h1"));
    }

    #[test]
    fn heading_ids_are_github_style_and_deduped() {
        let html = heading_ids(&render("# Hello World\n\n## Hello World\n\n## Café `code` here\n\n## 100% done"));
        assert!(html.contains("<h1 id=\"hello-world\">"), "{html}");
        assert!(html.contains("<h2 id=\"hello-world-1\">"), "{html}");
        assert!(html.contains("<h2 id=\"café-code-here\">"), "{html}");
        assert!(html.contains("<h2 id=\"100-done\">"), "{html}");
    }

    #[test]
    fn heading_ids_survive_sanitizer() {
        let html = sanitize(&heading_ids(&render("# Anchors\n\nsee [top](#anchors)")));
        assert!(html.contains("<h1 id=\"anchors\">"), "{html}");
        assert!(html.contains("href=\"#anchors\""), "{html}");
    }

    /// The committed sample fixtures (samples/*.md) must pass the same
    /// pipeline the app runs and stay inert: no scripts, handlers, unsafe
    /// URLs or layout takeover survive sanitization.
    #[test]
    fn sample_fixtures_render_inert() {
        for name in [
            "malicious.md",
            "broken.md",
            "unicode.md",
            "rendering-showcase.md",
        ] {
            let path = format!("../samples/{name}");
            let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let (front, body) = split_front_matter(&src);
            let mut html = heading_ids(&sanitize(&prepare(&render(&body))));
            if let Some(raw) = front {
                html.insert_str(0, &front_matter_html(&raw));
            }
            let lower = html.to_lowercase();
            for bad in [
                "<script",
                "<iframe",
                "<object",
                "<embed",
                "<form",
                "<style",
                "<base",
                "<marquee",
                "onerror=",
                "ontoggle=",
                "onload=",
                "onfocus=",
                "onstart=",
                "javascript:",
                "autofocus",
                "background=",
            ] {
                assert!(!lower.contains(bad), "{name}: {bad:?} survived");
            }
            assert!(html.contains("<h1"), "{name}: no headings rendered");
        }
    }

    #[test]
    fn unicode_fixture_keeps_scripts_readable() {
        let src = std::fs::read_to_string("../samples/unicode.md").unwrap();
        let html = sanitize(&prepare(&render(&split_front_matter(&src).1)));
        for keep in ["中文文档测试", "日本語のテスト", "שלום עולם", "👨‍👩‍👧‍", "42"] {
            assert!(html.contains(keep), "lost {keep:?}: {html}");
        }
    }

    #[test]
    fn bold_and_italic() {
        let html = render("**b** and *i*");
        assert!(html.contains("<strong>b</strong>"));
        assert!(html.contains("<em>i</em>"));
    }

    #[test]
    fn unordered_list() {
        let html = render("- a\n- b");
        assert!(html.contains("<ul>"));
        assert!(html.contains("<li>a</li>"));
    }

    #[test]
    fn gfm_table() {
        let html = render("| a | b |\n|---|---|\n| 1 | 2 |");
        assert!(html.contains("<table>"));
        assert!(html.contains("<th>a</th>"));
        assert!(html.contains("<td>1</td>"));
    }

    #[test]
    fn fenced_code_block() {
        let html = render("```\ncode\n```");
        assert!(html.contains("<pre>"));
        assert!(html.contains("<code"));
        assert!(html.contains("code"));
    }

    #[test]
    fn link_renders_anchor() {
        let html = render("[text](https://example.com)");
        assert!(html.contains("<a href=\"https://example.com\">text</a>"));
    }

    #[test]
    fn strikethrough() {
        assert!(render("~~gone~~").contains("<del>gone</del>"));
    }

    #[test]
    fn tasklist_renders_checkboxes() {
        let html = render("- [x] done\n- [ ] todo");
        assert!(html.contains("checkbox"));
        assert!(html.contains("checked"));
    }

    #[test]
    fn footnotes_render_section() {
        let html = render("text[^1]\n\n[^1]: the note");
        assert!(html.to_lowercase().contains("footnote"));
    }

    // ---- Tier-2 fence renderers (P5) ----

    #[test]
    fn csv_fence_renders_table_with_escaped_cells() {
        let html = render("```csv\nname,qty\n<a>&b,2\n```");
        assert!(html.contains("<table>"), "no table: {html}");
        assert!(html.contains("<th>name</th>"), "header row: {html}");
        assert!(html.contains("<td>&lt;a&gt;&amp;b</td>"), "escaped cell: {html}");
        assert!(html.contains("<td>2</td>"));
        assert!(!html.contains("<code"), "fence leaked as code: {html}");
    }

    #[test]
    fn csv_quoted_fields_keep_commas_and_newlines() {
        let html = render("```csv\n\"a,b\",\"line1\nline2\"\nx,y\n```");
        assert!(html.contains("<th>a,b</th>"), "{html}");
        assert!(html.contains("line1\nline2"), "quoted newline lost: {html}");
    }

    #[test]
    fn tsv_fence_splits_on_tabs() {
        let html = render("```tsv\nh1\th2\nv1\tv2\n```");
        assert!(html.contains("<th>h1</th>"), "{html}");
        assert!(html.contains("<td>v2</td>"), "{html}");
    }

    #[test]
    fn other_fences_still_render_as_code() {
        let html = prepare(&render("```python\nprint(1)\n```"));
        assert!(html.contains("<code data-lang=\"python\">"), "{html}");
    }

    // ---- Security / sanitization ----

    #[test]
    fn sanitize_strips_scripts_handlers_iframes_and_js_urls() {
        let html = render(
            "# t\n\n<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n\
             <iframe src=\"http://evil\"></iframe>\n\n[a](javascript:alert(1))\n\n\
             <p style=\"color:red\">x</p>",
        );
        let clean = sanitize(&html);
        assert!(!clean.contains("<script"), "script survived");
        assert!(!clean.contains("onerror"), "event handler survived");
        assert!(!clean.contains("<iframe"), "iframe survived");
        assert!(!clean.contains("javascript:"), "javascript URL survived");
        assert!(!clean.contains("style="), "style attribute survived");
    }

    #[test]
    fn sanitize_keeps_tasklist_checkboxes() {
        let clean = sanitize(&render("- [x] done\n- [ ] todo"));
        assert!(clean.contains("<input"), "checkbox input stripped");
        assert!(clean.contains("checkbox"));
        assert!(clean.contains("disabled"));
    }

    #[test]
    fn sanitize_keeps_safe_html_formatting() {
        let clean = sanitize(
            "<details><summary>s</summary><p>b</p></details><kbd>ctrl</kbd>\
             <figure><figcaption>c</figcaption></figure><mark>m</mark><sup>2</sup>",
        );
        assert!(clean.contains("<details>"));
        assert!(clean.contains("<summary>"));
        assert!(clean.contains("<kbd>"));
        assert!(clean.contains("<figcaption>"));
        assert!(clean.contains("<mark>"));
        assert!(clean.contains("<sup>"));
    }

    #[test]
    fn prepare_then_sanitize_keeps_language_and_alignment() {
        let clean = sanitize(&prepare(&render(
            "| a | b |\n|:--|--:|\n| 1 | 2 |\n\n```rust\nx\n```",
        )));
        assert!(
            clean.contains("data-lang=\"rust\""),
            "language lost: {clean}"
        );
        // The rewritten tag must not leave the original `>` in front of the code.
        assert!(
            clean.contains("data-lang=\"rust\">x"),
            "stray '>' after data-lang rewrite: {clean}"
        );
        assert!(clean.contains("align=\"left\""), "align left lost: {clean}");
        assert!(clean.contains("align=\"right\""), "align right lost: {clean}");
    }

    #[test]
    fn data_uri_images_survive_sanitization() {
        let clean = sanitize("<img src=\"data:image/png;base64,AAAA\" alt=\"x\">");
        assert!(clean.contains("data:image/png;base64,AAAA"), "data-uri image stripped");
    }

    #[test]
    fn sanitize_keeps_ids_for_footnote_anchors() {
        let clean = sanitize(&render("text[^1]\n\n[^1]: the note"));
        assert!(clean.contains("id="), "anchor ids stripped");
        assert!(clean.to_lowercase().contains("footnote"));
    }

    // ---- Front matter ----

    #[test]
    fn front_matter_split_and_escaped_table() {
        let (fm, rest) = split_front_matter("---\ntitle: My <Doc>\ntags = a, b\n---\n# Body\n");
        let fm = fm.expect("front matter not detected");
        assert!(fm.contains("title: My <Doc>"));
        assert!(rest.contains("# Body"));
        let table = front_matter_html(&fm);
        assert!(table.contains("&lt;Doc&gt;"), "value not escaped");
        assert!(!table.contains("<Doc>"));
        assert!(table.contains("<details"));
        assert!(table.contains("tags"));
    }

    #[test]
    fn front_matter_absent_passes_through() {
        let (fm, rest) = split_front_matter("# Just a doc\n");
        assert!(fm.is_none());
        assert_eq!(rest, "# Just a doc\n");
    }

    #[test]
    fn front_matter_unclosed_is_not_front_matter() {
        let (fm, rest) = split_front_matter("---\nno closing fence here\n");
        assert!(fm.is_none());
        assert!(rest.contains("no closing fence"));
    }

    // ---- Extended syntax (comrak 1.4 extensions) ----

    #[test]
    fn github_alerts_render_as_callouts() {
        // With both extensions enabled comrak routes GitHub-style > [!NOTE]
        // through the Obsidian callout pipeline — one styling target for both.
        let clean = sanitize(&prepare(&render("> [!NOTE]\n> heads up\n")));
        assert!(clean.contains("class=\"callout\""), "alert lost: {clean}");
        assert!(clean.contains("data-callout=\"note\""), "alert type lost: {clean}");
        assert!(clean.contains("heads up"));
    }

    #[test]
    fn obsidian_callouts_render_and_survive() {
        let clean = sanitize(&prepare(&render("> [!tip] Custom title\n> body text\n")));
        assert!(clean.contains("class=\"callout\""), "callout lost: {clean}");
        assert!(clean.contains("data-callout=\"tip\""), "callout type lost");
        assert!(clean.contains("Custom title"), "custom title lost");
    }

    #[test]
    fn description_lists_render() {
        let clean = sanitize(&prepare(&render("Term\n: Definition\n")));
        assert!(clean.contains("<dl>"), "dl lost: {clean}");
        assert!(clean.contains("<dt>Term</dt>"));
        assert!(clean.contains("<dd>Definition</dd>"));
    }

    #[test]
    fn wikilinks_render_as_links() {
        let clean = sanitize(&prepare(&render("See [[Other Note]] ok.")));
        // comrak percent-encodes the href; data-wikilink marks it for the frontend.
        assert!(
            clean.contains("href=\"Other%20Note\""),
            "wikilink lost: {clean}"
        );
        assert!(clean.contains("data-wikilink"), "wikilink marker lost");
    }

    #[test]
    fn math_renders_with_data_style_markers() {
        let clean = sanitize(&prepare(&render(
            "Inline $x^2$ here.\n\n$$\\int_0^1 x\\,dx$$\n\n\\(y=mx+b\\)\n",
        )));
        assert!(
            clean.contains("data-math-style=\"inline\""),
            "inline math lost: {clean}"
        );
        assert!(
            clean.contains("data-math-style=\"display\""),
            "block math lost: {clean}"
        );
        assert!(clean.contains("x^2"), "math literal lost");
        assert!(clean.contains("y=mx+b"), "latex paren math lost");
    }

    #[test]
    fn math_outside_code_is_not_touched_and_code_stays_code() {
        let clean = sanitize(&prepare(&render("Cost is $5 and $10.\n\n`$x^2$`\n")));
        // Currency dollars must not become math; code spans keep their text.
        assert!(!clean.contains("data-math-style"), "false-positive math: {clean}");
        assert!(clean.contains("$5") && clean.contains("$10"), "currency lost");
        assert!(clean.contains("<code>$x^2$</code>"), "code span changed");
    }

    #[test]
    fn emoji_shortcodes_render() {
        let clean = sanitize(&prepare(&render("hello :smile: world")));
        assert!(!clean.contains(":smile:"), "shortcode not replaced: {clean}");
        assert!(clean.chars().any(|c| c == '\u{1F604}'), "emoji missing: {clean}");
    }

    #[test]
    fn superscript_and_subscript_render() {
        let clean = sanitize(&prepare(&render("x^2^ and H~2~O")));
        assert!(clean.contains("<sup>2</sup>"), "sup lost: {clean}");
        assert!(clean.contains("<sub>2</sub>"), "sub lost: {clean}");
    }

    #[test]
    fn autolinks_render() {
        let clean = sanitize(&prepare(&render("visit www.rust-lang.org today")));
        assert!(clean.contains("href=\"http://www.rust-lang.org\""), "autolink lost: {clean}");
    }

    #[test]
    fn sanitize_allows_data_attrs_but_not_arbitrary_ones() {
        let clean = sanitize(
            "<div data-anything=\"1\" onclick=\"alert(1)\" foo=\"bar\" class=\"whatever\">x</div>",
        );
        assert!(clean.contains("data-anything=\"1\""), "data attr lost: {clean}");
        assert!(!clean.contains("onclick"), "handler survived");
        assert!(!clean.contains("foo="), "arbitrary attr survived");
        assert!(!clean.contains("class=\"whatever\""), "unlisted class survived");
    }

    // ---- Render benchmarks (run: cargo test --lib -- --ignored --nocapture) ----

    fn sample_path() -> String {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/sample.md").to_string()
    }

    #[test]
    #[ignore]
    fn bench_render_small_doc() {
        let src = std::fs::read_to_string(sample_path()).expect("sample.md");
        let t = std::time::Instant::now();
        for _ in 0..50 {
            std::hint::black_box(render(&src));
        }
        println!("BENCH small_doc ({} B) 50 renders: {:.3} ms total", src.len(), t.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    #[ignore]
    fn bench_render_large_doc() {
        // ~0.5 MB synthetic technical document: headings, lists, tables, code.
        let mut src = String::with_capacity(600_000);
        for i in 0..2000 {
            src.push_str(&format!(
                "# Section {i}\n\nParagraph with **bold**, *italic*, `code` and a [link](https://example.com/{i}).\n\n- item a\n- item b\n- item c\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {{ println!(\"{i}\"); }}\n\n"
            ));
        }
        let t = std::time::Instant::now();
        for _ in 0..5 {
            std::hint::black_box(render(&src));
        }
        println!("BENCH large_doc ({} B) 5 renders: {:.3} ms total", src.len(), t.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    #[ignore]
    fn bench_render_many_fenced_blocks() {
        // 300 fenced blocks across languages — worst case for placeholder upgrades.
        let langs = ["rust", "python", "js", "ts", "c", "cpp", "csharp", "java", "go", "bash", "sql", "json", "yaml", "mermaid", "csv", "katex"];
        let mut src = String::new();
        for i in 0..300 {
            src.push_str(&format!("```{}\nline {i} with some content here\nline 2\n```\n\n", langs[i % langs.len()]));
        }
        let t = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(render(&src));
        }
        println!("BENCH 300 fences 10 renders: {:.3} ms total", t.elapsed().as_secs_f64() * 1000.0);
    }

    #[test]
    #[ignore]
    fn bench_full_pipeline_vs_raw() {
        // Quantifies the security pipeline: raw comrak vs render+prepare+sanitize.
        let src = std::fs::read_to_string(sample_path()).expect("sample.md");
        let t_raw = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(render(&src));
        }
        let raw = t_raw.elapsed().as_secs_f64() * 1000.0;
        let t_full = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(sanitize(&prepare(&render(&src))));
        }
        let full = t_full.elapsed().as_secs_f64() * 1000.0;
        println!(
            "BENCH pipeline ({} B) 200x raw={:.2}ms full={:.2}ms overhead={:.2}ms/render",
            src.len(),
            raw,
            full,
            (full - raw) / 200.0
        );
    }

    #[test]
    fn read_source_missing_path_is_err() {
        let missing = std::env::temp_dir().join("quickmd_test_no_such_file.md");
        let _ = std::fs::remove_file(&missing);
        let r = read_source(&missing);
        assert!(r.is_err());
        // Error message must be human-readable (mentions the path).
        assert!(r.unwrap_err().contains("quickmd_test_no_such_file.md"));
    }

    #[test]
    fn read_source_strips_bom() {
        let path = std::env::temp_dir().join("quickmd_test_bom.md");
        std::fs::write(&path, "\u{FEFF}# Title\n").unwrap();
        let content = read_source(&path).expect("read failed");
        let _ = std::fs::remove_file(&path);
        assert!(!content.contains('\u{FEFF}'));
        assert!(render(&content).contains("<h1"));
    }
}