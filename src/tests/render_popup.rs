use super::common::app_helpers::{draw_app, draw_on, markdown_app};
use super::{lock_theme_test_state, unique_temp_dir, write_theme_test_state};
use crate::app::{history::HistoryEntry, App};
use crate::picker_width::PickerWidthSpec;
use crate::render::{centered_rect, HELP_DOCUMENT_POPUP_SIZE, THEME_POPUP_SIZE};
use crate::theme::{
    app_theme, current_theme_selection, set_theme_preset, set_theme_selection, ThemePreset,
};
use ratatui::{
    backend::TestBackend,
    buffer::{Buffer, CellWidth},
    layout::Rect,
    style::{Color, Modifier},
    Terminal,
};
use std::{fs, path::PathBuf};

const WIDTH: u16 = 80;
const HEIGHT: u16 = 24;

fn cjk_app() -> App {
    let row_even = "砂糖的数据库需在里共享给连接后才能读写未共享时报错".repeat(3);
    let row_odd = format!("a{row_even}");
    let source = (0..HEIGHT)
        .map(|i| if i % 2 == 0 { &row_even } else { &row_odd }.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    markdown_app(&source, WIDTH as usize, "cjk.md", None)
}

fn popup_area((width, height): (u16, u16)) -> Rect {
    centered_rect(width, height, Rect::new(0, 0, WIDTH, HEIGHT))
}

fn assert_left_border_intact(buffer: &Buffer, popup: Rect) {
    for y in popup.y..popup.bottom() {
        let symbol = buffer[(popup.x, y)].symbol();
        assert!(
            matches!(symbol, "│" | "┌" | "└"),
            "row {y}: expected popup left border at column {}, got {symbol:?}",
            popup.x
        );
    }
}

fn temp_picker_dir() -> PathBuf {
    let path = unique_temp_dir("leaf-render-picker");
    fs::create_dir_all(&path).unwrap();
    path
}

fn workspace_picker_dir() -> PathBuf {
    let name = unique_temp_dir("leaf-render-picker")
        .file_name()
        .unwrap()
        .to_os_string();
    let path = std::env::current_dir().unwrap().join("target").join(name);
    fs::create_dir_all(&path).unwrap();
    path
}

struct TempCurrentDir {
    root: PathBuf,
    previous: PathBuf,
}

impl TempCurrentDir {
    fn new(prefix: &str) -> std::io::Result<Self> {
        let previous = std::env::current_dir()?;
        let root = unique_temp_dir(prefix);
        fs::create_dir_all(&root)?;
        if let Err(error) = std::env::set_current_dir(&root) {
            let _ = fs::remove_dir_all(&root);
            return Err(error);
        }
        Ok(Self { root, previous })
    }
}

impl Drop for TempCurrentDir {
    fn drop(&mut self) {
        if std::env::set_current_dir(&self.previous).is_ok() {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

fn text_position(buffer: &Buffer, text: &str) -> (u16, u16) {
    assert!(text.is_ascii());
    let symbols: Vec<String> = text.chars().map(|ch| ch.to_string()).collect();
    assert!(!symbols.is_empty());
    assert!(symbols.len() <= buffer.area.width as usize);

    for y in buffer.area.y..buffer.area.bottom() {
        if let Some(x) = text_position_for_symbols(buffer, &symbols, y) {
            return (x, y);
        }
    }

    panic!("text not found in rendered buffer: {text}");
}

fn text_position_on_row(buffer: &Buffer, text: &str, y: u16) -> Option<u16> {
    let symbols: Vec<String> = text.chars().map(|ch| ch.to_string()).collect();
    text_position_for_symbols(buffer, &symbols, y)
}

fn text_position_for_symbols(buffer: &Buffer, symbols: &[String], y: u16) -> Option<u16> {
    let last_x = buffer.area.right().checked_sub(symbols.len() as u16)?;
    (buffer.area.x..=last_x).find(|x| {
        symbols
            .iter()
            .enumerate()
            .all(|(offset, symbol)| buffer[(*x + offset as u16, y)].symbol() == symbol)
    })
}

fn assert_text_style(buffer: &Buffer, text: &str, fg: Color, bg: Color, bold: bool) -> (u16, u16) {
    let position = text_position(buffer, text);
    let cell = &buffer[position];
    assert_eq!(cell.fg, fg, "{text}");
    assert_eq!(cell.bg, bg, "{text}");
    assert_eq!(cell.modifier.contains(Modifier::BOLD), bold, "{text}");
    position
}

fn assert_text_style_on_row(
    buffer: &Buffer,
    text: &str,
    y: u16,
    fg: Color,
    bg: Color,
    bold: bool,
) -> (u16, u16) {
    let x = text_position_on_row(buffer, text, y).unwrap();
    let position = (x, y);
    let cell = &buffer[position];
    assert_eq!(cell.fg, fg, "{text}");
    assert_eq!(cell.bg, bg, "{text}");
    assert_eq!(cell.modifier.contains(Modifier::BOLD), bold, "{text}");
    position
}

#[test]
fn theme_popup_left_border_survives_wide_chars_underneath() {
    let _guard = lock_theme_test_state();
    let mut app = cjk_app();
    app.open_theme_picker();

    let buffer = draw_app(&mut app, WIDTH, HEIGHT);

    let popup = popup_area(THEME_POPUP_SIZE);
    assert_left_border_intact(&buffer, popup);
}

#[test]
fn closing_theme_popup_restores_wide_chars_left_of_it() {
    let _guard = lock_theme_test_state();
    let mut app = cjk_app();
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();

    let before = draw_on(&mut terminal, &mut app);
    app.open_theme_picker();
    draw_on(&mut terminal, &mut app);
    app.close_theme_picker();
    let after = draw_on(&mut terminal, &mut app);

    let popup = popup_area(THEME_POPUP_SIZE);
    let left_of_popup = |buffer: &Buffer| -> Vec<String> {
        (popup.y..popup.bottom())
            .map(|y| buffer[(popup.x - 1, y)].symbol().to_string())
            .collect()
    };
    assert!(left_of_popup(&before).iter().any(|s| s.cell_width() > 1));
    assert_eq!(left_of_popup(&after), left_of_popup(&before));
}

#[test]
fn help_popup_left_border_survives_wide_chars_underneath() {
    let mut app = cjk_app();
    app.open_help();

    let buffer = draw_app(&mut app, WIDTH, HEIGHT);

    let popup = popup_area(HELP_DOCUMENT_POPUP_SIZE);
    assert_left_border_intact(&buffer, popup);
}

#[test]
fn help_popup_lists_the_soft_breaks_toggle_above_the_footer() {
    let _guard = lock_theme_test_state();
    let mut app = markdown_app("alpha", WIDTH as usize, "doc.md", None);
    app.open_help();

    let buffer = draw_app(&mut app, WIDTH, 32);
    let popup = centered_rect(
        HELP_DOCUMENT_POPUP_SIZE.0,
        HELP_DOCUMENT_POPUP_SIZE.1,
        Rect::new(0, 0, WIDTH, 32),
    );
    let rows: Vec<String> = (popup.y..popup.bottom())
        .map(|y| {
            (popup.x..popup.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect();
    let shift_b = rows
        .iter()
        .position(|row| row.contains("shift+b") && row.contains("soft breaks"))
        .expect("missing shift+b row");
    let footer = rows
        .iter()
        .position(|row| row.contains("esc close"))
        .expect("footer must stay visible");
    assert!(shift_b < footer);
}

#[test]
fn active_browser_file_style_tracks_selection_and_theme() {
    let _guard = write_theme_test_state();
    let original = current_theme_selection();
    let root = temp_picker_dir();
    fs::write(root.join("a.md"), "# Other\n").unwrap();
    let active_path = root.join("z-active.md");
    fs::write(&active_path, "# Active\n").unwrap();

    let mut app = markdown_app(
        "# Active",
        WIDTH as usize,
        "z-active.md",
        Some(active_path.to_str().unwrap()),
    );
    assert!(app.open_file_picker(root.clone()));

    let active_index = app
        .file_picker_filtered_indices()
        .iter()
        .position(|entry_idx| app.file_picker_entries()[*entry_idx].path() == active_path.as_path())
        .unwrap();
    let other_index = (0..app.file_picker_filtered_indices().len())
        .find(|idx| *idx != active_index)
        .unwrap();

    for preset in [ThemePreset::Arctic, ThemePreset::OceanDark] {
        set_theme_preset(preset);
        let active_fg = app_theme().ui.toc_primary_active;
        let normal_bg = app_theme().ui.toc_bg;
        let selected_bg = app_theme().ui.toc_active_bg;

        while app.file_picker_index() != other_index {
            app.move_file_picker_down();
        }
        let buffer = draw_app(&mut app, WIDTH, HEIGHT);
        assert_text_style(&buffer, "z-active.md", active_fg, normal_bg, false);

        while app.file_picker_index() != active_index {
            app.move_file_picker_down();
        }
        let buffer = draw_app(&mut app, WIDTH, HEIGHT);
        assert_text_style(&buffer, "z-active.md", active_fg, selected_bg, true);
    }

    set_theme_selection(original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn active_fuzzy_file_overrides_match_accent_for_exact_path() {
    let _guard = lock_theme_test_state();
    let root = temp_picker_dir();
    fs::create_dir_all(root.join("a")).unwrap();
    fs::create_dir_all(root.join("b")).unwrap();
    fs::write(root.join("a/same.md"), "# Other\n").unwrap();
    let active_path = root.join("b/same.md");
    fs::write(&active_path, "# Active\n").unwrap();

    let mut app = markdown_app(
        "# Active",
        WIDTH as usize,
        "same.md",
        Some(active_path.to_str().unwrap()),
    );
    assert!(app.open_fuzzy_file_picker(root.clone()));
    for ch in "same".chars() {
        app.push_file_picker_query(ch);
    }

    let active_index = app
        .file_picker_filtered_indices()
        .iter()
        .position(|entry_idx| app.file_picker_entries()[*entry_idx].path() == active_path.as_path())
        .unwrap();
    assert_eq!(app.file_picker_filtered_indices().len(), 2);
    assert!(!app.file_picker_match_positions(active_index).is_empty());
    let other_index = (0..app.file_picker_filtered_indices().len())
        .find(|idx| *idx != active_index)
        .unwrap();

    let active_fg = app_theme().ui.toc_primary_active;
    let normal_bg = app_theme().ui.toc_bg;
    let selected_bg = app_theme().ui.toc_active_bg;

    while app.file_picker_index() != other_index {
        app.move_file_picker_down();
    }
    let buffer = draw_app(&mut app, WIDTH, HEIGHT);
    let active = assert_text_style(&buffer, "b/same.md", active_fg, normal_bg, false);
    assert_eq!(buffer[(active.0 + 2, active.1)].fg, active_fg);

    while app.file_picker_index() != active_index {
        app.move_file_picker_down();
    }
    let buffer = draw_app(&mut app, WIDTH, HEIGHT);
    let active = assert_text_style(&buffer, "b/same.md", active_fg, selected_bg, true);
    assert_eq!(buffer[(active.0 + 2, active.1)].fg, active_fg);

    let other = text_position(&buffer, "a/same.md");
    assert_ne!(buffer[other].fg, active_fg);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn active_history_file_matches_relative_path_and_preserves_row_style() {
    let _guard = write_theme_test_state();
    let _cwd = TempCurrentDir::new("leaf-history-picker-cwd").unwrap();
    let root = workspace_picker_dir();
    let active_path = root.join("active.md");
    let other_path = root.join("other.md");
    fs::write(&active_path, "# Active\n").unwrap();
    fs::write(&other_path, "# Other\n").unwrap();

    let relative_active_path = active_path
        .strip_prefix(std::env::current_dir().unwrap())
        .unwrap()
        .to_path_buf();
    let active_history_path = fs::canonicalize(&active_path).unwrap();
    let other_history_path = fs::canonicalize(&other_path).unwrap();
    let mut app = markdown_app(
        "# Active",
        WIDTH as usize,
        "active.md",
        Some(relative_active_path.to_str().unwrap()),
    );
    app.set_file_history_length(Some(2));
    app.set_file_picker_width(PickerWidthSpec::Cells(120));
    app.install_loaded_history_picker(vec![
        HistoryEntry {
            path: other_history_path,
        },
        HistoryEntry {
            path: active_history_path,
        },
    ]);

    let active_fg = app_theme().ui.toc_primary_active;
    let normal_bg = app_theme().ui.toc_bg;
    let selected_bg = app_theme().ui.toc_active_bg;
    let root_name = root.file_name().unwrap().to_str().unwrap();

    let buffer = draw_app(&mut app, 140, 30);
    let active = assert_text_style(&buffer, "active.md", active_fg, normal_bg, false);
    assert_text_style_on_row(&buffer, root_name, active.1, active_fg, normal_bg, false);

    app.move_history_picker_down();
    let buffer = draw_app(&mut app, 140, 30);
    let active = assert_text_style(&buffer, "active.md", active_fg, selected_bg, true);
    assert_text_style_on_row(&buffer, root_name, active.1, active_fg, selected_bg, true);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn picker_without_open_file_keeps_default_entry_style() {
    let _guard = lock_theme_test_state();
    let root = temp_picker_dir();
    fs::write(root.join("active.md"), "# Active\n").unwrap();
    let mut app = markdown_app("# Content", WIDTH as usize, "stdin", None);
    assert!(app.open_file_picker(root.clone()));

    let buffer = draw_app(&mut app, WIDTH, HEIGHT);
    assert_text_style(
        &buffer,
        "active.md",
        app_theme().ui.toc_primary_inactive,
        app_theme().ui.toc_bg,
        false,
    );

    fs::remove_dir_all(root).unwrap();
}
