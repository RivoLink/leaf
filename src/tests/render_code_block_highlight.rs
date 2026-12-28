use super::{lock_theme_test_state, test_assets, test_md_theme};
use crate::markdown::parse_markdown_with_width;
use crate::render::apply_code_block_highlight;
use ratatui::style::Color;

const SRC: &str = "```rust\nlet a = 1;\nlet b = 2;\nlet c = 3;\n```\n\nafter\n";

fn md_theme() -> crate::theme::MarkdownTheme {
    let mut theme = test_md_theme();
    theme.code_frame = Color::Rgb(4, 5, 6);
    theme.code_gutter = Color::Rgb(1, 2, 3);
    theme.link_hover = Color::Rgb(7, 8, 9);
    theme
}

fn highlighted(md_theme: &crate::theme::MarkdownTheme) -> Vec<ratatui::text::Line<'static>> {
    let (ss, syntect_theme) = test_assets();
    let mut parsed =
        parse_markdown_with_width(SRC, &ss, &syntect_theme, 60, md_theme, false, true, false);
    let block = &parsed.code_blocks[0];
    let end = parsed.lines.len();
    apply_code_block_highlight(&mut parsed.lines, block, 0, end, md_theme);
    parsed.lines
}

fn has_fg(line: &ratatui::text::Line<'_>, fg: Color) -> bool {
    line.spans.iter().any(|s| s.style.fg == Some(fg))
}

fn text(line: &ratatui::text::Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn focused_framed_block_lights_footer_and_every_line_number() {
    let _guard = lock_theme_test_state();
    let theme = md_theme();
    let lines = highlighted(&theme);
    assert!(text(&lines[4]).starts_with('└'));
    assert!(has_fg(&lines[0], theme.link_hover), "header");
    assert!(!has_fg(&lines[4], theme.code_frame), "footer must be lit");
    for (i, line) in lines.iter().enumerate().take(4).skip(1) {
        assert!(
            text(line).starts_with(&format!("│{i}│")),
            "line number on row {i}"
        );
        assert!(!has_fg(line, theme.code_gutter), "line number on row {i}");
        assert!(has_fg(line, theme.link_hover), "row {i} has a lit span");
    }
}
