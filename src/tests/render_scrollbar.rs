use crate::app::{App, DiffSpec};
use crate::diff::{parse_unified_diff, DiffLayout};
use ratatui::{backend::TestBackend, buffer::Buffer, text::Line, Terminal};
use std::sync::Arc;

const CUSTOM_THUMB_SYMBOL: &str = "┃";

fn render(app: &mut App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| crate::render::ui(frame, app))
        .unwrap();
    terminal.backend().buffer().clone()
}

fn assert_thumb_symbol_rendered(buffer: &Buffer) {
    let right = buffer.area.x + buffer.area.width;
    assert!(
        (buffer.area.y..buffer.area.bottom()).any(|y| {
            (buffer.area.x..right).any(|x| {
                buffer
                    .cell((x, y))
                    .is_some_and(|cell| cell.symbol() == CUSTOM_THUMB_SYMBOL)
            })
        }),
        "custom scrollbar thumb not rendered"
    );
}

fn scrollable_diff(path: &str) -> String {
    let mut source = format!(
        "diff --git a/{path} b/{path}\n\
         --- a/{path}\n\
         +++ b/{path}\n\
         @@ -1,30 +1,30 @@\n",
    );
    for line in 0..30 {
        source.push_str(&format!("-old line {line}\n+new line {line}\n"));
    }
    source
}

fn diff_app(
    source: &str,
) -> (
    App,
    Arc<syntect::parsing::SyntaxSet>,
    syntect::highlighting::Theme,
) {
    let (syntax_set, theme) = super::test_assets();
    let mut app = App::new(
        Vec::new(),
        Vec::new(),
        "stdin".to_string(),
        false,
        false,
        None,
        None,
    );
    app.set_source_for_test(source.to_string());
    app.set_scrollbar_thumb_symbol(CUSTOM_THUMB_SYMBOL.to_string());
    app.install_diff(
        parse_unified_diff(source),
        DiffSpec::default(),
        syntax_set.clone(),
        Arc::new(theme.clone()),
    );
    (app, syntax_set, theme)
}

#[test]
fn content_panel_uses_configured_scrollbar_thumb_symbol() {
    let lines = (0..20)
        .map(|line| Line::from(format!("line {line}")))
        .collect();
    let mut app = App::new(
        lines,
        Vec::new(),
        "stdin".to_string(),
        false,
        false,
        None,
        None,
    );
    app.set_scrollbar_thumb_symbol(CUSTOM_THUMB_SYMBOL.to_string());

    let buffer = render(&mut app, 40, 8);

    assert_thumb_symbol_rendered(&buffer);
}

#[test]
fn unified_diff_uses_configured_scrollbar_thumb_symbol() {
    let source = scrollable_diff("scroll.txt");
    let (mut app, _, _) = diff_app(&source);

    let buffer = render(&mut app, 60, 8);

    assert_thumb_symbol_rendered(&buffer);
}

#[test]
fn split_diff_uses_configured_scrollbar_thumb_symbol() {
    let source = scrollable_diff("scroll.txt");
    let (mut app, syntax_set, theme) = diff_app(&source);
    app.build_split_now(&syntax_set, &theme);
    app.diff_mut().unwrap().layout = DiffLayout::Split;

    let buffer = render(&mut app, 60, 8);

    assert_thumb_symbol_rendered(&buffer);
}

#[test]
fn diff_preview_uses_configured_scrollbar_thumb_symbol() {
    let source = scrollable_diff("README.md");
    let (mut app, syntax_set, theme) = diff_app(&source);
    assert!(app.diff_toggle_preview(&syntax_set, &theme));

    let buffer = render(&mut app, 80, 24);

    assert_thumb_symbol_rendered(&buffer);
}
