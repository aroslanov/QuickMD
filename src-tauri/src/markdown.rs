use comrak::{markdown_to_html, Options};
use std::path::Path;

/// Render Markdown (CommonMark + GFM) to HTML.
pub fn render(markdown: &str) -> String {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    // comrak emits tasklist checkboxes as raw <input> HTML; without this they render as literal text.
    options.render.r#unsafe = true;
    markdown_to_html(markdown, &options)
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