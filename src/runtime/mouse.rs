use crate::{
    app::{App, AppMode, EditorFlash, PathKind},
    clipboard::copy_to_clipboard,
    config::SidebarPosition,
    editor::{self, classify, open_in_editor, split_editor_cmd, EditorResult},
    render::{inner_content_area, SCROLLBAR_WIDTH},
    terminal::TerminalSession,
};
use anyhow::Result;
use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{backend::CrosstermBackend, layout::Rect, Terminal};
use std::{io, time::Instant};
use syntect::{highlighting::ThemeSet, parsing::SyntaxSet};

use super::DOUBLE_CLICK_THRESHOLD;

pub(super) fn handle_mouse_event(app: &mut App, mouse: MouseEvent) -> bool {
    handle_mouse_event_with(app, mouse, copy_to_clipboard, super::open_url_in_background)
}

pub(crate) fn handle_mouse_event_with(
    app: &mut App,
    mouse: MouseEvent,
    copy_link: impl FnOnce(&str) -> bool,
    open_link: impl FnOnce(&str),
) -> bool {
    let prev_pos = app.mouse_position;
    app.mouse_position = (mouse.column, mouse.row);
    let state_changed = if app.is_path_popup_open() {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let now = Instant::now();
                let is_double_click = app.last_click.is_some_and(|(c, r, t)| {
                    c == mouse.column && r == mouse.row && t.elapsed() < DOUBLE_CLICK_THRESHOLD
                });
                app.last_click = Some((mouse.column, mouse.row, now));
                if is_double_click {
                    if let Some(area) = app.path_popup_rel_area {
                        if is_in_rect(area, mouse.column, mouse.row) {
                            app.copy_path_relative();
                            app.last_click = None;
                            return true;
                        }
                    }
                    if let Some(area) = app.path_popup_abs_area {
                        if is_in_rect(area, mouse.column, mouse.row) {
                            app.copy_path_absolute();
                            app.last_click = None;
                            return true;
                        }
                    }
                }
                false
            }
            MouseEventKind::Moved => {
                let new_hover = app
                    .path_popup_rel_area
                    .filter(|a| is_in_rect(*a, mouse.column, mouse.row))
                    .map(|_| PathKind::Relative)
                    .or_else(|| {
                        app.path_popup_abs_area
                            .filter(|a| is_in_rect(*a, mouse.column, mouse.row))
                            .map(|_| PathKind::Absolute)
                    });
                let changed = app.path_popup_hover != new_hover;
                app.path_popup_hover = new_hover;
                changed
            }
            _ => false,
        }
    } else if app.is_popup_open() {
        if matches!(mouse.kind, MouseEventKind::Up(..)) {
            app.scrollbar_dragging = false;
        }
        false
    } else {
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                app.exit_link_select_mode();
                if mouse_in_toc_area(app, mouse.column, mouse.row) {
                    app.scroll_toc_up(super::MOUSE_SCROLL_STEP);
                    return true;
                }
                if mouse_in_diff_tree_area(app, mouse.column, mouse.row) {
                    app.scroll_diff_tree_up(super::MOUSE_SCROLL_STEP);
                    return true;
                }
                app.exit_code_select_mode();
                app.scroll_up(super::MOUSE_SCROLL_STEP);
                app.hovered_link = None;
                app.hovered_toc_idx = None;
                true
            }
            MouseEventKind::ScrollDown => {
                app.exit_link_select_mode();
                if mouse_in_toc_area(app, mouse.column, mouse.row) {
                    app.scroll_toc_down(super::MOUSE_SCROLL_STEP);
                    return true;
                }
                if mouse_in_diff_tree_area(app, mouse.column, mouse.row) {
                    app.scroll_diff_tree_down(super::MOUSE_SCROLL_STEP);
                    return true;
                }
                app.exit_code_select_mode();
                app.scroll_down(super::MOUSE_SCROLL_STEP);
                app.hovered_link = None;
                app.hovered_toc_idx = None;
                true
            }
            MouseEventKind::Down(MouseButton::Left)
                if is_on_toc_border(app, mouse.column, mouse.row) =>
            {
                app.toc_dragging = true;
                true
            }
            MouseEventKind::Down(MouseButton::Left)
                if is_on_diff_tree_border(app, mouse.column, mouse.row) =>
            {
                app.diff_tree_dragging = true;
                true
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let now = Instant::now();
                let is_double_click = app.last_click.is_some_and(|(c, r, t)| {
                    c == mouse.column && r == mouse.row && t.elapsed() < DOUBLE_CLICK_THRESHOLD
                });
                app.last_click = Some((mouse.column, mouse.row, now));

                if let Some(area) = app.toc_list_area {
                    let scroll_offset = app.toc_scroll_offset(area.height);
                    if let Some(display_idx) = side_panel_list_index_at(
                        area,
                        app.sidebar_position(),
                        app.toc_display_entries().len(),
                        scroll_offset,
                        mouse.column,
                        mouse.row,
                    ) {
                        app.scroll_to_toc_display_line(display_idx);
                        return true;
                    }
                }

                if let Some(file_idx) = diff_tree_file_index_at(app, mouse.column, mouse.row) {
                    app.diff_nav_to_file(file_idx);
                    return true;
                }

                let link_hit = app.link_at_position(mouse.column, mouse.row);
                if app.debug_input_enabled() {
                    super::debug_log(
                        true,
                        &format!(
                            "left_click link_hit={} dbl={} modifiers={:?}",
                            link_hit.is_some(),
                            is_double_click,
                            mouse.modifiers,
                        ),
                    );
                }
                if let Some(id) = link_hit
                    .map(|link| link.link_id)
                    .filter(|&id| app.link_url(id).is_some())
                {
                    if mouse.modifiers.contains(KeyModifiers::CONTROL) {
                        app.open_link_with(id, open_link);
                        true
                    } else if is_double_click || mouse.modifiers.contains(KeyModifiers::ALT) {
                        app.copy_link_with(id, copy_link);
                        app.last_click = None;
                        true
                    } else {
                        false
                    }
                } else if is_on_scrollbar(app.content_area, mouse.column, mouse.row) {
                    app.scrollbar_dragging = true;
                    scrollbar_scroll_to(app, mouse.row);
                    true
                } else if is_double_click {
                    let line_gesture = mouse
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
                    let gutter = app.line_number_gutter_width() as u16;
                    let inner_x = inner_content_area(app.content_area).x + gutter;
                    let line_idx = app.line_idx_at(mouse.column, mouse.row);
                    let block_hit = if mouse.column >= inner_x {
                        let inner_col = mouse.column - inner_x;
                        line_idx.and_then(|line_idx| app.code_block_at(line_idx, inner_col))
                    } else {
                        None
                    };
                    if let Some(block_idx) = block_hit {
                        app.exit_link_select_mode();
                        let code_line = line_idx
                            .filter(|_| line_gesture)
                            .and_then(|line_idx| app.code_line_at(block_idx, line_idx));
                        match code_line {
                            Some(target) => app.copy_text_with(target, copy_link),
                            None => {
                                app.code_select = Some(block_idx);
                                app.copy_code_block_at(block_idx);
                            }
                        }
                        app.last_click = None;
                        true
                    } else if app.mode() == AppMode::Document
                        && !line_idx.is_some_and(|idx| app.is_code_block_line(idx))
                    {
                        let target = if line_gesture {
                            app.logical_line_at(mouse.column, mouse.row)
                        } else {
                            app.word_at(mouse.column, mouse.row)
                        };
                        match target {
                            Some(target) => {
                                app.copy_text_with(target, copy_link);
                                app.last_click = None;
                                true
                            }
                            None => false,
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            MouseEventKind::Down(MouseButton::Middle | MouseButton::Right)
                if is_on_scrollbar(app.content_area, mouse.column, mouse.row) =>
            {
                app.scrollbar_dragging = true;
                scrollbar_scroll_to(app, mouse.row);
                true
            }
            MouseEventKind::Drag(..) if app.toc_dragging || app.diff_tree_dragging => {
                let panel_area = if app.toc_dragging {
                    app.toc_list_area
                } else {
                    app.diff_tree_list_area
                };
                let position = app.sidebar_position();
                let new_width = panel_area.map_or(mouse.column.saturating_add(1), |area| {
                    side_panel_width_for_drag(area, position, mouse.column)
                });
                app.set_toc_width_cells(new_width);
                if app.toc_dragging {
                    app.toc_hover_row = Some(mouse.row);
                } else {
                    app.diff_tree_hover_row = Some(mouse.row);
                }
                true
            }
            MouseEventKind::Drag(..) if app.scrollbar_dragging => {
                scrollbar_scroll_to(app, mouse.row);
                true
            }
            MouseEventKind::Up(..) => {
                app.scrollbar_dragging = false;
                let was_dragging = app.toc_dragging || app.diff_tree_dragging;
                app.toc_dragging = false;
                app.toc_hover_row = None;
                app.diff_tree_dragging = false;
                app.diff_tree_hover_row = None;
                was_dragging
            }
            MouseEventKind::Moved if prev_pos != app.mouse_position => {
                let area = app.content_area;
                let (prev_col, prev_row) = prev_pos;
                let scrollbar_changed = is_on_scrollbar(area, prev_col, prev_row)
                    || is_on_scrollbar(area, mouse.column, mouse.row);

                let new_hover = app.find_hovered_link(mouse.column, mouse.row);
                let hover_changed = app.hovered_link != new_hover;
                app.hovered_link = new_hover;

                let new_toc_hover = app.toc_list_area.and_then(|area| {
                    let scroll_offset = app.toc_scroll_offset(area.height);
                    side_panel_list_index_at(
                        area,
                        app.sidebar_position(),
                        app.toc_display_entries().len(),
                        scroll_offset,
                        mouse.column,
                        mouse.row,
                    )
                });
                let toc_hover_changed = app.hovered_toc_idx != new_toc_hover;
                app.hovered_toc_idx = new_toc_hover;

                let new_border_hover =
                    is_on_toc_border(app, mouse.column, mouse.row).then_some(mouse.row);
                let border_hover_changed = app.toc_hover_row != new_border_hover;
                app.toc_hover_row = new_border_hover;

                let new_diff_tree_item_hover =
                    diff_tree_file_index_at(app, mouse.column, mouse.row);
                let diff_tree_item_hover_changed =
                    app.hovered_diff_tree_idx != new_diff_tree_item_hover;
                app.hovered_diff_tree_idx = new_diff_tree_item_hover;

                let new_diff_tree_hover =
                    is_on_diff_tree_border(app, mouse.column, mouse.row).then_some(mouse.row);
                let diff_tree_hover_changed = app.diff_tree_hover_row != new_diff_tree_hover;
                app.diff_tree_hover_row = new_diff_tree_hover;

                scrollbar_changed
                    || hover_changed
                    || toc_hover_changed
                    || border_hover_changed
                    || diff_tree_item_hover_changed
                    || diff_tree_hover_changed
            }
            _ => false,
        }
    };
    state_changed
}

pub(super) fn handle_open_in_editor(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    ss: &SyntaxSet,
    themes: &ThemeSet,
) -> Result<()> {
    let Some(p) = app.filepath() else {
        app.set_editor_flash(EditorFlash::NoFile);
        return Ok(());
    };
    let filepath = strip_unc_prefix(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()));

    let Some(e) = app.editor_config() else {
        app.set_editor_flash(EditorFlash::EditorNotFound("no editor configured".into()));
        return Ok(());
    };
    let content_height = app.content_area.height as usize;
    let mid = (app.scroll() + content_height / 2).min(app.total().saturating_sub(1));
    let middle_source_line = app.source_line_at(mid);
    let editor_cmd = editor::expand_editor_placeholders(e, middle_source_line, &filepath);

    let emulator = editor::detect_terminal_emulator();

    if let Some(flash) =
        try_open_editor(&editor_cmd, &filepath, &emulator, terminal, app, ss, themes)?
    {
        app.set_editor_flash(flash);
        return Ok(());
    }

    if let Some(fallback) = editor::resolve_fallback_editor(&editor_cmd) {
        if let Some(flash) =
            try_open_editor(fallback, &filepath, &emulator, terminal, app, ss, themes)?
        {
            app.set_editor_flash(flash);
        }
    }

    Ok(())
}

fn try_open_editor(
    editor_cmd: &str,
    filepath: &std::path::Path,
    emulator: &editor::TerminalEmulator,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    ss: &SyntaxSet,
    themes: &ThemeSet,
) -> Result<Option<EditorFlash>> {
    let kind = classify(editor_cmd);
    match open_in_editor(editor_cmd, filepath, kind, emulator, app.tab_title_length()) {
        Ok(EditorResult::Opened) => {
            let name = editor::binary_name(editor_cmd).to_string();
            Ok(Some(EditorFlash::Opened(name)))
        }
        Ok(EditorResult::NeedsSameTerminal) => {
            let (bin, args) = split_editor_cmd(editor_cmd);
            let mouse_capture = app.is_mouse_capture_enabled();
            let mut stdout = io::stdout();
            TerminalSession::suspend(&mut stdout, mouse_capture)?;

            let status = std::process::Command::new(bin)
                .args(&args)
                .arg(filepath)
                .status();

            TerminalSession::resume(&mut stdout, mouse_capture)?;
            terminal.clear()?;
            app.reload(ss, themes);

            match status {
                Ok(s) if s.success() => {
                    let name = editor::binary_name(editor_cmd).to_string();
                    Ok(Some(EditorFlash::Opened(name)))
                }
                _ => Ok(None),
            }
        }
        Err(_) => Ok(None),
    }
}

const SIDE_PANEL_BORDER_WIDTH: u16 = 1;

fn mouse_in_toc_area(app: &App, col: u16, row: u16) -> bool {
    app.toc_list_area
        .is_some_and(|area| is_in_rect(area, col, row))
}

fn is_on_side_panel_border(
    area: Option<Rect>,
    position: SidebarPosition,
    content_y: u16,
    col: u16,
    row: u16,
) -> bool {
    area.is_some_and(|a| {
        let border_x = position.border_x(a);
        let first = match position {
            SidebarPosition::Left => border_x.saturating_sub(1),
            SidebarPosition::Right => border_x,
        };
        col >= first
            && col <= border_x.saturating_add(1)
            && row >= content_y
            && row < a.y + a.height
    })
}

fn is_on_toc_border(app: &App, col: u16, row: u16) -> bool {
    is_on_side_panel_border(
        app.toc_list_area,
        app.sidebar_position(),
        app.content_area.y,
        col,
        row,
    )
}

fn is_on_diff_tree_border(app: &App, col: u16, row: u16) -> bool {
    is_on_side_panel_border(
        app.diff_tree_list_area,
        app.sidebar_position(),
        app.content_area.y,
        col,
        row,
    )
}

fn side_panel_width_for_drag(area: Rect, position: SidebarPosition, col: u16) -> u16 {
    match position {
        SidebarPosition::Left => col.saturating_sub(area.x) + 1,
        SidebarPosition::Right => area.x.saturating_add(area.width).saturating_sub(col),
    }
}

fn mouse_in_diff_tree_area(app: &App, col: u16, row: u16) -> bool {
    app.diff_tree_list_area
        .is_some_and(|area| is_in_rect(area, col, row))
}

fn diff_tree_file_index_at(app: &App, col: u16, row: u16) -> Option<usize> {
    let area = app.diff_tree_list_area?;
    let state = app.diff()?;
    side_panel_list_index_at(
        area,
        app.sidebar_position(),
        state.files.len(),
        state.tree_scroll,
        col,
        row,
    )
}

fn side_panel_list_index_at(
    area: Rect,
    position: SidebarPosition,
    entries_len: usize,
    scroll_offset: usize,
    col: u16,
    row: u16,
) -> Option<usize> {
    let width = area.width.saturating_sub(SIDE_PANEL_BORDER_WIDTH);
    let x = match position {
        SidebarPosition::Left => area.x,
        SidebarPosition::Right => area.x.saturating_add(SIDE_PANEL_BORDER_WIDTH),
    };
    let inner = Rect { x, width, ..area };
    if !is_in_rect(inner, col, row) {
        return None;
    }
    let display_idx = (row - area.y) as usize + scroll_offset;
    (display_idx < entries_len).then_some(display_idx)
}

pub(super) fn is_on_scrollbar(area: Rect, col: u16, row: u16) -> bool {
    area.width > 0 && {
        let sb_x = area.x + area.width - SCROLLBAR_WIDTH;
        col >= sb_x && col < sb_x + SCROLLBAR_WIDTH && row >= area.y && row < area.y + area.height
    }
}

pub(super) fn scrollbar_scroll_to(app: &mut App, row: u16) {
    let content_top = app.content_area.y as usize;
    let content_height = app.content_area.height as usize;
    let row = row as usize;
    if row >= content_top && content_height > 1 {
        let offset = (row - content_top).min(content_height - 1);
        let max_scroll = app.max_scroll();
        let scroll_pos = offset * max_scroll / (content_height - 1);
        app.scroll_to(scroll_pos);
    }
}

fn is_in_rect(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x && col < rect.x + rect.width && row >= rect.y && row < rect.y + rect.height
}

fn strip_unc_prefix(path: std::path::PathBuf) -> std::path::PathBuf {
    if cfg!(target_os = "windows") {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return std::path::PathBuf::from(stripped);
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::{is_on_side_panel_border, side_panel_list_index_at, side_panel_width_for_drag};
    use crate::config::SidebarPosition::{Left, Right};
    use ratatui::layout::Rect;

    #[test]
    fn side_panel_item_hit_testing_accounts_for_scroll_and_excludes_border() {
        let area = Rect::new(10, 4, 20, 3);
        assert_eq!(side_panel_list_index_at(area, Left, 12, 5, 10, 4), Some(5));
        assert_eq!(side_panel_list_index_at(area, Left, 12, 5, 18, 6), Some(7));
        assert_eq!(side_panel_list_index_at(area, Left, 12, 5, 29, 4), None);
        assert_eq!(side_panel_list_index_at(area, Left, 12, 5, 10, 7), None);
        assert_eq!(side_panel_list_index_at(area, Left, 7, 5, 10, 6), None);
    }

    #[test]
    fn side_panel_border_hit_testing_stays_within_the_panel_height() {
        let area = Some(Rect::new(0, 5, 30, 10));
        assert!(is_on_side_panel_border(area, Left, 3, 29, 3));
        assert!(is_on_side_panel_border(area, Left, 5, 29, 5));
        assert!(is_on_side_panel_border(area, Left, 5, 28, 14));
        assert!(!is_on_side_panel_border(area, Left, 5, 29, 4));
        assert!(!is_on_side_panel_border(area, Left, 5, 29, 15));
    }

    #[test]
    fn right_side_panel_item_hit_testing_skips_the_left_border() {
        let area = Rect::new(10, 4, 20, 3);
        assert_eq!(side_panel_list_index_at(area, Right, 12, 5, 10, 4), None);
        assert_eq!(side_panel_list_index_at(area, Right, 12, 5, 11, 4), Some(5));
        assert_eq!(side_panel_list_index_at(area, Right, 12, 5, 29, 6), Some(7));
        assert_eq!(side_panel_list_index_at(area, Right, 12, 5, 30, 4), None);
    }

    #[test]
    fn right_side_panel_border_leaves_the_content_scrollbar_alone() {
        let area = Some(Rect::new(70, 5, 30, 10));
        assert!(is_on_side_panel_border(area, Right, 5, 70, 5));
        assert!(is_on_side_panel_border(area, Right, 5, 71, 14));
        assert!(is_on_side_panel_border(area, Right, 3, 70, 3));
        assert!(!is_on_side_panel_border(area, Right, 5, 69, 5));
        assert!(!is_on_side_panel_border(area, Right, 5, 72, 5));
        assert!(!is_on_side_panel_border(area, Right, 5, 70, 15));
    }

    #[test]
    fn dragging_the_border_sets_the_width_from_the_panel_edge() {
        let left = Rect::new(0, 3, 30, 10);
        assert_eq!(side_panel_width_for_drag(left, Left, 29), 30);
        assert_eq!(side_panel_width_for_drag(left, Left, 39), 40);

        let right = Rect::new(70, 3, 30, 10);
        assert_eq!(side_panel_width_for_drag(right, Right, 70), 30);
        assert_eq!(side_panel_width_for_drag(right, Right, 60), 40);
        assert_eq!(side_panel_width_for_drag(right, Right, 99), 1);
    }
}
