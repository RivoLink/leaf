use super::{App, LinkFlash};
use crate::markdown::{toc::heading_slugs, LinkId, LinkSpan};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use syntect::{highlighting::ThemeSet, parsing::SyntaxSet};

pub(super) fn link_spans_to_map(link_spans: Vec<LinkSpan>) -> HashMap<usize, Vec<LinkSpan>> {
    let mut map: HashMap<usize, Vec<LinkSpan>> = HashMap::new();
    for span in link_spans {
        map.entry(span.line_idx).or_default().push(span);
    }
    map
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ScreenGeometryCacheKey {
    scroll: usize,
    width: u16,
    height: u16,
    gutter: usize,
}

impl App {
    pub(crate) fn set_links(&mut self, link_urls: Vec<String>, link_spans: Vec<LinkSpan>) {
        self.link_urls = link_urls;
        self.link_spans_by_line = link_spans_to_map(link_spans);
        self.screen_geometry = crate::render::ScreenGeometry::default();
        self.screen_geometry_cache = None;
        self.link_select = None;
    }

    pub(crate) fn link_url(&self, id: LinkId) -> Option<&str> {
        self.link_urls.get(id.0).map(String::as_str)
    }

    pub(crate) fn link_span(&self, line_idx: usize, span_idx: usize) -> Option<&LinkSpan> {
        self.link_spans_by_line.get(&line_idx)?.get(span_idx)
    }

    pub(crate) fn link_at_position(&self, col: u16, row: u16) -> Option<&LinkSpan> {
        let (line, index) = self.find_hovered_link(col, row)?;
        self.link_span(line, index)
    }

    pub(crate) fn find_hovered_link(&self, col: u16, row: u16) -> Option<(usize, usize)> {
        let (column, row) = self.screen_cell(col, row)?;
        let links = &self.screen_geometry.links;
        let first = links.partition_point(|link| link.row < row);
        links[first..]
            .iter()
            .take_while(|link| link.row == row)
            .find(|link| link.start_col <= column && column < link.end_col)
            .map(|link| (self.screen_geometry.row_lines[row], link.span_idx))
    }

    pub(crate) fn line_idx_at(&self, col: u16, row: u16) -> Option<usize> {
        let (_, row) = self.screen_cell(col, row)?;
        self.screen_geometry.row_lines.get(row).copied()
    }

    pub(super) fn screen_cell(&self, col: u16, row: u16) -> Option<(usize, usize)> {
        let area = crate::render::inner_content_area(self.content_area);
        if !area.contains(ratatui::layout::Position::new(col, row)) {
            return None;
        }
        Some((usize::from(col - area.x), usize::from(row - area.y)))
    }

    pub(crate) fn refresh_screen_geometry(
        &mut self,
        lines: &[ratatui::text::Line<'_>],
        width: u16,
        height: u16,
    ) {
        let key = ScreenGeometryCacheKey {
            scroll: self.scroll,
            width,
            height,
            gutter: self.line_number_gutter_width(),
        };
        if self.screen_geometry_cache == Some(key) {
            return;
        }
        self.screen_geometry = crate::render::screen_geometry(
            lines,
            &self.link_spans_by_line,
            key.scroll,
            key.gutter,
            width,
            height,
        );
        self.screen_geometry_cache = Some(key);
        self.retain_visible_link_selection();
    }

    fn visible_link_ids(&self) -> Vec<LinkId> {
        let mut seen = HashSet::new();
        self.screen_geometry
            .links
            .iter()
            .filter_map(|link| {
                self.link_span(self.screen_geometry.row_lines[link.row], link.span_idx)
            })
            .map(|span| span.link_id)
            .filter(|id| seen.insert(*id))
            .collect()
    }

    pub(crate) fn is_link_select_mode(&self) -> bool {
        self.link_select.is_some()
    }

    pub(crate) fn selected_link(&self) -> Option<LinkId> {
        self.link_select
    }

    pub(crate) fn selected_link_url(&self) -> Option<&str> {
        self.link_url(self.link_select?)
    }

    pub(crate) fn enter_link_select_mode(&mut self) {
        match self.visible_link_ids().first() {
            Some(&id) => {
                self.clear_active_goto_line();
                self.link_select = Some(id);
            }
            None => self.set_link_flash(LinkFlash::NoneVisible),
        }
    }

    pub(crate) fn exit_link_select_mode(&mut self) -> bool {
        let was_active = self.link_select.is_some();
        self.link_select = None;
        was_active
    }

    pub(crate) fn link_select_next(&mut self) {
        self.step_link_selection(true);
    }

    pub(crate) fn link_select_prev(&mut self) {
        self.step_link_selection(false);
    }

    fn step_link_selection(&mut self, forward: bool) {
        let ids = self.visible_link_ids();
        let Some(index) = ids.iter().position(|id| Some(*id) == self.link_select) else {
            self.link_select = None;
            return;
        };
        let next = if forward {
            (index + 1) % ids.len()
        } else {
            (index + ids.len() - 1) % ids.len()
        };
        self.link_select = Some(ids[next]);
    }

    fn retain_visible_link_selection(&mut self) {
        if self
            .link_select
            .is_some_and(|id| !self.visible_link_ids().contains(&id))
        {
            self.link_select = None;
        }
    }

    fn link_target(&self, id: LinkId) -> Option<LinkTarget<'_>> {
        let destination = self.link_url(id)?;
        Some(if destination.starts_with('#') {
            LinkTarget::CurrentFile
        } else {
            LinkTarget::Url(destination)
        })
    }

    pub(crate) fn copy_link_with(&mut self, id: LinkId, copy: impl FnOnce(&str) -> bool) {
        let copied = match self.link_target(id) {
            Some(LinkTarget::Url(url)) => copy(url),
            Some(LinkTarget::CurrentFile) => copy(self.filename()),
            None => return,
        };
        self.link_select = None;
        self.set_link_flash(if copied {
            LinkFlash::Copied
        } else {
            LinkFlash::CopyFailed
        });
    }

    pub(crate) fn open_link_with(&mut self, id: LinkId, open: impl FnOnce(&str)) {
        let Some(destination) = self.link_url(id) else {
            return;
        };
        let base_dir = match self.filepath.as_deref().and_then(Path::parent) {
            Some(dir) => dir.to_path_buf(),
            None => std::env::current_dir().unwrap_or_default(),
        };
        match classify_link(destination, &base_dir) {
            LinkAction::External => open(destination),
            LinkAction::Anchor(fragment) => match self.anchor_line(&fragment) {
                Some(line) => {
                    self.push_nav_entry();
                    self.scroll_to(line);
                }
                None => self.set_link_flash(LinkFlash::TargetNotFound),
            },
            LinkAction::Document { path, anchor } => self.pending_link_nav = Some((path, anchor)),
        }
    }

    pub(crate) fn anchor_line(&self, fragment: &str) -> Option<usize> {
        let index = heading_slugs(&self.toc)
            .iter()
            .position(|slug| slug == fragment)?;
        Some(self.toc[index].line)
    }

    pub(crate) fn apply_pending_link_nav(&mut self, ss: &SyntaxSet, themes: &ThemeSet) -> bool {
        let Some((path, anchor)) = self.pending_link_nav.take() else {
            return false;
        };
        let from = self.current_nav_entry();
        if !self.load_path(path, ss, themes) {
            self.set_link_flash(LinkFlash::TargetNotFound);
            return true;
        }
        if let Some(entry) = from {
            self.nav_back.push(entry);
            self.nav_forward.clear();
        }
        if let Some(line) = anchor.and_then(|fragment| self.anchor_line(&fragment)) {
            self.scroll_to(line);
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn pending_link_nav(&self) -> Option<&(PathBuf, Option<String>)> {
        self.pending_link_nav.as_ref()
    }
}

enum LinkTarget<'a> {
    Url(&'a str),
    CurrentFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkAction {
    External,
    Anchor(String),
    Document {
        path: PathBuf,
        anchor: Option<String>,
    },
}

pub(crate) fn classify_link(dest: &str, base_dir: &Path) -> LinkAction {
    if let Some(fragment) = dest.strip_prefix('#') {
        return LinkAction::Anchor(fragment.to_string());
    }
    if has_scheme(dest) {
        return LinkAction::External;
    }
    let (path, anchor) = match dest.split_once('#') {
        Some((path, fragment)) => (path, Some(fragment.to_string())),
        None => (dest, None),
    };
    let is_markdown = Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(App::is_markdown_extension);
    if is_markdown {
        LinkAction::Document {
            path: base_dir.join(path),
            anchor,
        }
    } else {
        LinkAction::External
    }
}

fn has_scheme(dest: &str) -> bool {
    let Some((scheme, _)) = dest.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    scheme.len() >= 2
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}
