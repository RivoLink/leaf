//! OSC 8 terminal hyperlinks for links drawn in the content panel.
//!
//! Each cell of a drawn link is wrapped in its own OSC 8 open/close pair and
//! given a forced width, so ratatui's diffing and cursor movement still see a
//! single-cell (or double-cell) symbol. All cells of one link share an `id`,
//! which lets terminals underline and open a wrapped link as one unit.
//!
//! This lets the terminal, or a multiplexer such as tmux or herdr, open the
//! URL itself, e.g. on the local machine when leaf runs over SSH.

use crate::app::App;
use ratatui::{
    buffer::{Buffer, CellDiffOption, CellWidth},
    layout::Rect,
};
use std::{fmt::Write, num::NonZeroU16};

/// Longest URL emitted. Terminals truncate or drop longer OSC 8 targets.
const MAX_URL_BYTES: usize = 2048;

pub(super) fn apply_terminal_hyperlinks(buf: &mut Buffer, app: &App, area: Rect) {
    for (row, start_col, end_col, link_id) in app.drawn_links() {
        let Some(target) = app.link_url(link_id).and_then(osc8_target) else {
            continue;
        };
        let Ok(y) = u16::try_from(row).map(|row| area.y.saturating_add(row)) else {
            continue;
        };
        let open = format!("\x1b]8;id=leaf-{};{target}\x1b\\", link_id.0);
        for col in start_col..end_col {
            let Ok(x) = u16::try_from(col).map(|col| area.x.saturating_add(col)) else {
                break;
            };
            if !area.contains((x, y).into()) {
                break;
            }
            let Some(cell) = buf.cell_mut((x, y)) else {
                break;
            };
            if cell.symbol().is_empty() || matches!(cell.diff_option, CellDiffOption::Skip) {
                continue;
            }
            let Some(width) = NonZeroU16::new(cell.cell_width()) else {
                continue;
            };
            let symbol = format!("{open}{}\x1b]8;;\x1b\\", cell.symbol());
            cell.set_symbol(&symbol)
                .set_diff_option(CellDiffOption::ForcedWidth(width));
        }
    }
}

/// Returns the OSC 8 target for a link destination, or `None` when the
/// destination should keep leaf's own click handling (anchors, relative
/// paths) or cannot be emitted safely.
///
/// Control characters are rejected so a document cannot inject escape
/// sequences, and non-ASCII bytes are percent-encoded as OSC 8 requires.
pub(crate) fn osc8_target(url: &str) -> Option<String> {
    if url.len() > MAX_URL_BYTES || url.chars().any(char::is_control) || !has_scheme(url) {
        return None;
    }
    let mut target = String::with_capacity(url.len());
    for byte in url.bytes() {
        if byte.is_ascii() {
            target.push(char::from(byte));
        } else {
            let _ = write!(target, "%{byte:02X}");
        }
    }
    Some(target)
}

/// RFC 3986 scheme followed by a non-empty remainder. Single-letter schemes
/// are rejected because they are Windows drive letters (`C:\docs`).
fn has_scheme(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    !rest.is_empty()
        && scheme.len() > 1
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}
