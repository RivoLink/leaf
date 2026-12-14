use super::{App, LinkFlash};
use crate::markdown::{
    is_callout_icon, is_footnote_number, is_ordered_marker,
    width::{rendered_cluster_width, soft_break_joiner},
    BLOCKQUOTE_BAR, DEFAULT_LIST_BULLET_SYMBOLS, TASK_CHECKED, TASK_CHECKED_ALT, TASK_UNCHECKED,
};
use crate::theme::{app_theme, MarkdownTheme};
use ratatui::{
    style::Style,
    text::{Line, Span},
};
use unicode_segmentation::UnicodeSegmentation;

const BOX_DRAWING: &[&str] = &[
    "┌", "┐", "└", "┘", "├", "┤", "┬", "┴", "┼", "─", "│", "╞", "╡", "╪", "═", "╔", "╗", "╚", "╝",
    "║",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CopyRange {
    pub(crate) line_idx: usize,
    pub(crate) start_col: usize,
    pub(crate) end_col: usize,
}

pub(crate) struct CopyTarget {
    pub(crate) text: String,
    pub(crate) ranges: Vec<CopyRange>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Text,
    Marker,
    ListBullet,
    Footnote,
    Padding,
    Border,
}

struct Cluster<'a> {
    symbol: &'a str,
    start_col: usize,
    end_col: usize,
    role: Role,
    chip: bool,
}

pub(crate) fn is_word_char(prev: Option<char>, c: char, next: Option<char>) -> bool {
    let is_core = |c: char| c.is_alphanumeric() || c == '_';
    is_core(c)
        || (matches!(c, '\'' | '’' | '-') && prev.is_some_and(is_core) && next.is_some_and(is_core))
}

fn is_decoration(symbol: &str) -> bool {
    [
        TASK_CHECKED,
        TASK_CHECKED_ALT,
        TASK_UNCHECKED,
        BLOCKQUOTE_BAR,
    ]
    .iter()
    .any(|marker| marker.trim_end() == symbol)
        || BOX_DRAWING.contains(&symbol)
}

fn is_strippable(cluster: &Cluster<'_>, bullet_symbols: &[String]) -> bool {
    match cluster.role {
        Role::Padding => false,
        Role::Marker | Role::ListBullet | Role::Footnote | Role::Border => true,
        Role::Text => {
            cluster.symbol.trim().is_empty()
                || (!is_list_bullet_symbol(cluster.symbol, bullet_symbols)
                    && is_decoration(cluster.symbol))
        }
    }
}

pub(crate) fn marker_len(span: &Span<'_>, theme: &MarkdownTheme) -> usize {
    let content = span.content.as_ref();
    if is_ordered_marker(content) {
        return usize::MAX;
    }
    if is_callout_icon(span, theme) {
        content.len()
    } else {
        0
    }
}

fn is_list_bullet_symbol(symbol: &str, bullet_symbols: &[String]) -> bool {
    DEFAULT_LIST_BULLET_SYMBOLS.contains(&symbol)
        || bullet_symbols
            .iter()
            .any(|bullet| bullet.as_str() == symbol)
}

fn is_list_bullet_marker(
    span: &Span<'_>,
    theme: &MarkdownTheme,
    bullet_symbols: &[String],
) -> bool {
    [theme.list_level_1, theme.list_level_2, theme.list_level_3]
        .into_iter()
        .any(|color| span.style == Style::default().fg(color))
        && is_bullet_marker_content(span, bullet_symbols)
}

fn is_definition_bullet_marker(
    span: &Span<'_>,
    theme: &MarkdownTheme,
    bullet_symbols: &[String],
) -> bool {
    span.style == Style::default().fg(theme.alert_note)
        && is_bullet_marker_content(span, bullet_symbols)
}

fn is_bullet_marker_content(span: &Span<'_>, bullet_symbols: &[String]) -> bool {
    let Some(symbol) = span.content.strip_suffix(' ') else {
        return false;
    };
    let mut graphemes = symbol.graphemes(true);
    let Some(symbol) = graphemes.next() else {
        return false;
    };
    graphemes.next().is_none() && is_list_bullet_symbol(symbol, bullet_symbols)
}

fn is_task_marker(span: &Span<'_>, theme: &MarkdownTheme) -> bool {
    match (span.content.as_ref(), span.style.fg) {
        (TASK_CHECKED | TASK_CHECKED_ALT, Some(color)) => color == theme.task_checked,
        (TASK_UNCHECKED, Some(color)) => color == theme.task_unchecked,
        _ => false,
    }
}

fn line_clusters<'a>(line: &'a Line<'_>, bullet_symbols: &[String]) -> Vec<Cluster<'a>> {
    let theme = app_theme().markdown;
    let chip_bgs = [theme.inline_code_bg, theme.latex_inline_bg, theme.mark_bg];
    let mut clusters = Vec::new();
    let mut col = 0;
    let mut leading_prefix = true;
    for span in &line.spans {
        let footnote = span.style.fg == Some(theme.footnote_ref)
            && is_footnote_number(span.content.trim_end());
        let markers = marker_len(span, &theme);
        let task_marker = is_task_marker(span, &theme);
        let blockquote_marker = span.content == BLOCKQUOTE_BAR;
        let border = span.content == "│";
        let list_bullet = leading_prefix
            && (is_list_bullet_marker(span, &theme, bullet_symbols)
                || is_definition_bullet_marker(span, &theme, bullet_symbols));
        let chip = span.style.bg.is_some_and(|bg| chip_bgs.contains(&bg));
        if !(span.content.chars().all(char::is_whitespace)
            || markers > 0
            || task_marker
            || blockquote_marker
            || border
            || list_bullet)
        {
            leading_prefix = false;
        }
        for (idx, symbol) in span.content.graphemes(true).enumerate() {
            let start_col = col;
            col += rendered_cluster_width(symbol);
            clusters.push(Cluster {
                symbol,
                start_col,
                end_col: col,
                role: if border {
                    Role::Border
                } else if list_bullet {
                    Role::ListBullet
                } else if task_marker || blockquote_marker {
                    Role::Marker
                } else if footnote {
                    Role::Footnote
                } else if idx < markers {
                    Role::Marker
                } else {
                    Role::Text
                },
                chip,
            });
        }
    }

    for run in clusters
        .chunk_by_mut(|a, b| a.chip == b.chip)
        .filter(|run| run[0].chip)
    {
        let last = run.len() - 1;
        for edge in [0, last] {
            if run[edge].symbol == " " {
                run[edge].role = Role::Padding;
            }
        }
    }
    clusters
}

fn border_positions(clusters: &[Cluster<'_>]) -> Vec<usize> {
    clusters
        .iter()
        .enumerate()
        .filter(|(_, c)| c.role == Role::Border)
        .map(|(idx, _)| idx)
        .collect()
}

fn table_cell_clusters(clusters: Vec<Cluster<'_>>, cell: usize) -> Option<Vec<Cluster<'_>>> {
    let borders = border_positions(&clusters);
    let (&left, &right) = (borders.get(cell)?, borders.get(cell + 1)?);
    Some(
        clusters
            .into_iter()
            .skip(left + 1)
            .take(right - left - 1)
            .collect(),
    )
}

impl App {
    fn table_cell_at(&self, col: u16, row: u16, line_idx: usize) -> Option<Option<usize>> {
        let clusters = line_clusters(&self.lines[line_idx], &self.list_bullet_symbols);
        let borders = border_positions(&clusters);
        if borders.is_empty() {
            return Some(None);
        }
        let (column, row) = self.screen_cell(col, row)?;
        let line_col = (*self.screen_geometry.rows.get(row)?.get(column)?)?;
        let hit = clusters
            .iter()
            .find(|c| c.start_col <= line_col && line_col < c.end_col)?;
        if hit.role == Role::Border {
            return None;
        }
        let passed = borders
            .iter()
            .filter(|&&idx| clusters[idx].end_col <= line_col)
            .count();
        (passed > 0 && passed < borders.len()).then(|| Some(passed - 1))
    }

    pub(crate) fn word_at(&self, col: u16, row: u16) -> Option<CopyTarget> {
        let (column, row) = self.screen_cell(col, row)?;
        let line_idx = *self.screen_geometry.row_lines.get(row)?;
        let line_col = (*self.screen_geometry.rows.get(row)?.get(column)?)?;
        let clusters = line_clusters(&self.lines[line_idx], &self.list_bullet_symbols);
        let hit = clusters
            .iter()
            .position(|c| c.start_col <= line_col && line_col < c.end_col)?;

        let char_at = |idx: usize| {
            clusters
                .get(idx)
                .filter(|c| c.role != Role::Footnote && c.role != Role::ListBullet)
                .and_then(|c| c.symbol.chars().next())
        };
        let is_word = |idx: usize| {
            char_at(idx).is_some_and(|c| {
                is_word_char(idx.checked_sub(1).and_then(char_at), c, char_at(idx + 1))
            })
        };
        if !is_word(hit) {
            return None;
        }
        let mut first = hit;
        while first > 0 && is_word(first - 1) {
            first -= 1;
        }
        let mut last = hit;
        while is_word(last + 1) {
            last += 1;
        }

        let is_padding = |idx: usize| clusters.get(idx).is_some_and(|c| c.role == Role::Padding);
        let start = if first > 0 && is_padding(first - 1) {
            first - 1
        } else {
            first
        };
        let end = if is_padding(last + 1) { last + 1 } else { last };
        Some(CopyTarget {
            text: clusters[first..=last].iter().map(|c| c.symbol).collect(),
            ranges: vec![CopyRange {
                line_idx,
                start_col: clusters[start].start_col,
                end_col: clusters[end].end_col,
            }],
        })
    }

    pub(crate) fn logical_line_at(&self, col: u16, row: u16) -> Option<CopyTarget> {
        let line_idx = self.line_idx_at(col, row)?;
        let paragraph = self.paragraph_at(line_idx);
        let cell = self.table_cell_at(col, row, line_idx)?;
        let mut start = line_idx;
        while start > 0 && self.paragraph_at(start - 1) == paragraph {
            start -= 1;
        }
        let mut end = line_idx;
        while end + 1 < self.lines.len() && self.paragraph_at(end + 1) == paragraph {
            end += 1;
        }

        let mut text = String::new();
        let mut ranges = Vec::new();
        for (idx, line) in self.lines.iter().enumerate().take(end + 1).skip(start) {
            let clusters = match cell {
                Some(cell) => {
                    match table_cell_clusters(line_clusters(line, &self.list_bullet_symbols), cell)
                    {
                        Some(clusters) => clusters,
                        None => continue,
                    }
                }
                None => line_clusters(line, &self.list_bullet_symbols),
            };
            let Some(first) = clusters
                .iter()
                .position(|c| !is_strippable(c, &self.list_bullet_symbols))
            else {
                continue;
            };
            let last = clusters
                .iter()
                .rposition(|c| !is_strippable(c, &self.list_bullet_symbols))
                .unwrap();
            let kept = &clusters[first..=last];
            let part: String = kept
                .iter()
                .filter(|c| c.role == Role::Text)
                .map(|c| c.symbol)
                .collect();
            if part.is_empty() {
                continue;
            }
            if !text.is_empty() {
                text.push_str(soft_break_joiner(
                    text.chars().next_back(),
                    part.chars().next(),
                ));
            }
            text.push_str(&part);
            ranges.push(CopyRange {
                line_idx: idx,
                start_col: clusters[first].start_col,
                end_col: clusters[last].end_col,
            });
        }
        if ranges.is_empty() {
            return None;
        }
        Some(CopyTarget { text, ranges })
    }

    pub(crate) fn code_line_at(&self, block_idx: usize, line_idx: usize) -> Option<CopyTarget> {
        let block = self.code_blocks.get(block_idx)?;
        let first_row = block.rendered_start + 1;
        let line = block.code_rows.get(line_idx.checked_sub(first_row)?)?.line;
        let text = block.raw_content.lines().nth(line)?;
        let ranges = block
            .code_rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.line == line)
            .map(|(offset, row)| CopyRange {
                line_idx: first_row + offset,
                start_col: row.start_col,
                end_col: row.end_col,
            })
            .collect();
        Some(CopyTarget {
            text: text.to_string(),
            ranges,
        })
    }

    pub(crate) fn copy_text_with(&mut self, target: CopyTarget, copy: impl FnOnce(&str) -> bool) {
        if copy(&target.text) {
            self.set_link_flash(LinkFlash::Copied);
            self.set_copy_highlight(target.ranges);
        } else {
            self.set_link_flash(LinkFlash::CopyFailed);
        }
    }
}
