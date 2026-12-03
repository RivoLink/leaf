use crate::*;
use ratatui::backend::TestBackend;
use ratatui::{text::Line, widgets::Paragraph, Terminal};
use std::{
    path::PathBuf,
    sync::{Arc, LazyLock, RwLock, RwLockReadGuard, RwLockWriteGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use syntect::{
    highlighting::{Theme, ThemeSet},
    parsing::SyntaxSet,
};

mod app;
mod app_code_blocks;
mod app_link_selection;
mod app_mode;
mod app_mode_diff_integration;
mod app_text_copy;
mod common;
mod completions;
mod config;
mod diff_mode_detection;
mod diff_parser;
mod diff_render_fidelity;
mod diff_search_preview;
mod diff_view_rebuild;
mod editor;
mod file_fuzzy;
mod file_picker;
mod history_picker;
mod inline;
mod link_mapping;
mod markdown_blocks;
mod markdown_callouts;
mod markdown_embedded;
mod markdown_footnotes;
mod markdown_html_tag;
mod markdown_links;
mod markdown_list_blocks;
mod markdown_lists;
mod markdown_rendering;
mod markdown_tables;
mod page_scroll;
mod path_rendering;
mod picker_width;
mod render;
mod render_file_frame;
mod render_frame;
mod render_gutter;
mod render_hunk_header;
mod render_intra_line;
mod render_popup;
mod render_preview;
mod render_split_body;
mod render_split_frame;
mod render_sticky;
mod render_unified_truncate;
mod soft_breaks;
mod theme;
mod toc;
mod update;
mod wrapping;

/// Resolve a path relative to the project root (Cargo manifest directory).
pub(super) fn fixture_path<P: AsRef<std::path::Path>>(name: P) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/tests/fixtures")
        .join(name)
}

pub(super) static THEME_TEST_LOCK: RwLock<()> = RwLock::new(());

static SYNTAX_SET: LazyLock<Arc<SyntaxSet>> =
    LazyLock::new(|| Arc::new(SyntaxSet::load_defaults_newlines()));
static THEME_SET: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

pub(super) fn test_syntax_set() -> Arc<SyntaxSet> {
    SYNTAX_SET.clone()
}

pub(super) fn test_assets() -> (Arc<SyntaxSet>, Theme) {
    (
        test_syntax_set(),
        THEME_SET.themes["base16-ocean.dark"].clone(),
    )
}

pub(super) fn test_theme_set() -> &'static ThemeSet {
    &THEME_SET
}

pub(super) fn test_md_theme() -> crate::theme::MarkdownTheme {
    crate::theme::app_theme().markdown
}

pub(super) fn parse_markdown_at(
    src: &str,
    width: usize,
    keep_soft_breaks: bool,
) -> crate::markdown::ParseResult {
    let (ss, theme) = test_assets();
    crate::markdown::parse_markdown_with_width(
        src,
        &ss,
        &theme,
        width,
        &test_md_theme(),
        false,
        true,
        keep_soft_breaks,
    )
}

pub(super) fn render_buffer(lines: &[Line<'static>]) -> ratatui::buffer::Buffer {
    let width = lines
        .iter()
        .map(|line| line.width())
        .max()
        .unwrap_or(1)
        .max(1) as u16;
    let height = lines.len().max(1) as u16;
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| {
            f.render_widget(Paragraph::new(lines.to_vec()), f.area());
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

pub(super) fn find_symbol(buffer: &ratatui::buffer::Buffer, symbol: &str) -> Option<(u16, u16)> {
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            if buffer
                .cell((x, y))
                .is_some_and(|cell| cell.symbol() == symbol)
            {
                return Some((x, y));
            }
        }
    }
    None
}

pub(super) fn rendered_non_empty_lines(lines: &[Line<'static>]) -> Vec<String> {
    lines
        .iter()
        .map(line_plain_text)
        .filter(|line| !line.is_empty())
        .collect()
}

pub(super) fn lock_theme_test_state() -> RwLockReadGuard<'static, ()> {
    THEME_TEST_LOCK.read().unwrap()
}

pub(super) fn write_theme_test_state() -> RwLockWriteGuard<'static, ()> {
    THEME_TEST_LOCK.write().unwrap()
}

pub(super) fn unique_temp_dir(prefix: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("{prefix}-{unique}"))
}
