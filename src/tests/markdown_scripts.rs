use super::{test_assets, test_md_theme};
use crate::markdown::{line_plain_text, parse_markdown};
use ratatui::style::Modifier;

fn render(md: &str) -> Vec<String> {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(md, &ss, &theme, &test_md_theme(), false, true).into();
    lines.iter().map(line_plain_text).collect()
}

fn assert_rendered(md: &str, expected: &str) {
    let rendered = render(md);
    assert!(
        rendered.iter().any(|line| line.contains(expected)),
        "expected {expected:?} in {rendered:?}"
    );
}

#[test]
fn superscript_renders_unicode() {
    assert_rendered("x ^2^ y\n", "x ² y");
}

#[test]
fn subscript_renders_unicode() {
    assert_rendered("a ~n+1~ b\n", "a ₙ₊₁ b");
}

#[test]
fn superscript_fallback_keeps_caret() {
    assert_rendered("x ^ab^ y\n", "x ^(ab) y");
}

#[test]
fn subscript_fallback_keeps_underscore() {
    assert_rendered("~simple~\n", "_(simple)");
}

#[test]
fn double_tilde_stays_strikethrough() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) =
        parse_markdown("~~gone~~\n", &ss, &theme, &test_md_theme(), false, true).into();
    let span = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .find(|span| span.content.contains("gone"))
        .expect("strikethrough text is rendered");
    assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
    assert!(!span.content.contains('_'));
}

#[test]
fn scripts_render_in_headings_and_tables() {
    assert_rendered("# Title ^2^\n", "Title ²");
    assert_rendered("| t |\n|---|\n| ^2^ and ~0~ |\n", "² and ₀");
}

#[test]
fn split_script_text_falls_back_once() {
    assert_rendered("x ^a\\*b^ y\n", "x ^(a*b) y");
    assert_rendered("x ~1&amp;2~ y\n", "x _(1&2) y");
}
