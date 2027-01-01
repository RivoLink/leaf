//! Two-dimensional layout of display math: stacked fractions and operator limits.

use super::{latex, width::display_width};

const FRACTIONS: &[&str] = &["frac", "dfrac", "tfrac"];
const LIMIT_OPERATORS: &[&str] = &["sum", "prod", "int", "oint", "lim", "max", "min"];
// Constructs whose size or line structure this layout does not handle.
const UNSUPPORTED: &[&str] = &[r"\begin{", r"\left", r"\right", r"\\", "\n"];

/// Rows of equal display width; `baseline` is the row that lines up with its neighbours.
struct Block {
    rows: Vec<String>,
    baseline: usize,
}

impl Block {
    fn text(text: String) -> Self {
        Self {
            rows: vec![text],
            baseline: 0,
        }
    }

    fn width(&self) -> usize {
        self.rows.first().map_or(0, |row| display_width(row))
    }

    /// Stacks `parts` vertically, each centred in `width` columns.
    fn stack(parts: &[&Block], width: usize, baseline: usize) -> Self {
        let rows = parts
            .iter()
            .flat_map(|part| {
                let space = width - part.width();
                let (left, right) = (" ".repeat(space / 2), " ".repeat(space - space / 2));
                part.rows
                    .iter()
                    .map(move |row| format!("{left}{row}{right}"))
            })
            .collect();
        Self { rows, baseline }
    }

    fn join(blocks: &[Block]) -> Self {
        let above = blocks.iter().map(|b| b.baseline).max().unwrap_or(0);
        let below = blocks
            .iter()
            .map(|b| b.rows.len() - b.baseline)
            .max()
            .unwrap_or(1);
        let rows = (0..above + below)
            .map(|line| {
                blocks
                    .iter()
                    .map(|block| {
                        line.checked_sub(above - block.baseline)
                            .and_then(|at| block.rows.get(at))
                            .cloned()
                            .unwrap_or_else(|| " ".repeat(block.width()))
                    })
                    .collect()
            })
            .collect();
        Self {
            rows,
            baseline: above,
        }
    }
}

/// Returns `None` when there is nothing to stack or the result would not fit,
/// leaving the caller to render `source` on one line.
pub(super) fn render(source: &str, max_width: usize) -> Option<String> {
    let source = source.trim();
    if UNSUPPORTED.iter().any(|marker| source.contains(marker)) {
        return None;
    }
    let (block, stacked) = layout(source)?;
    if !stacked || block.width() > max_width {
        return None;
    }
    let rows: Vec<&str> = block.rows.iter().map(|row| row.trim_end()).collect();
    Some(rows.join("\n"))
}

fn layout(source: &str) -> Option<(Block, bool)> {
    let mut blocks = Vec::new();
    let mut text_start = 0;
    let mut depth = 0usize;
    let mut i = 0;

    while i < source.len() {
        let ch = source[i..].chars().next()?;
        if ch == '\\' {
            let name_len = source[i + 1..]
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(source.len() - i - 1);
            if name_len == 0 {
                // An escaped symbol such as `\{`.
                i += 1 + source[i + 1..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            let end = i + 1 + name_len;
            let name = &source[i + 1..end];
            let stacked = if depth > 0 {
                None
            } else if FRACTIONS.contains(&name) {
                fraction(source, end)
            } else if LIMIT_OPERATORS.contains(&name) {
                operator_with_limits(source, i, end)
            } else {
                None
            };
            if let Some((block, next)) = stacked {
                push_text(&mut blocks, &source[text_start..i])?;
                blocks.push(block);
                text_start = next;
                i = next;
            } else {
                i = end;
            }
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += ch.len_utf8();
    }

    let stacked = !blocks.is_empty();
    push_text(&mut blocks, &source[text_start..])?;
    // Keep bars and limits from running into their neighbours.
    for at in (1..blocks.len()).rev() {
        let touching = |block: &Block, end: bool| {
            let row = &block.rows[block.baseline];
            if end {
                !row.ends_with(' ')
            } else {
                !row.starts_with(' ')
            }
        };
        if touching(&blocks[at - 1], true) && touching(&blocks[at], false) {
            blocks.insert(at, Block::text(" ".to_string()));
        }
    }
    Some((Block::join(&blocks), stacked))
}

/// Converts a run of ordinary math, keeping the spaces that separate it from boxes.
fn push_text(blocks: &mut Vec<Block>, source: &str) -> Option<()> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Some(());
    }
    // A script on a stacked box has nowhere to go on a single row.
    if trimmed.starts_with(['^', '_', '\'']) {
        return None;
    }
    let mut text = latex::to_unicode(trimmed);
    if source.starts_with(char::is_whitespace) {
        text.insert(0, ' ');
    }
    if source.ends_with(char::is_whitespace) {
        text.push(' ');
    }
    blocks.push(Block::text(text));
    Some(())
}

fn fraction(source: &str, start: usize) -> Option<(Block, usize)> {
    let (numerator, middle) = group(source, start)?;
    let (denominator, end) = group(source, middle)?;
    let numerator = layout(numerator.trim())?.0;
    let denominator = layout(denominator.trim())?.0;
    let width = numerator.width().max(denominator.width()) + 2;
    let bar = Block::text("─".repeat(width));
    let baseline = numerator.rows.len();
    Some((
        Block::stack(&[&numerator, &bar, &denominator], width, baseline),
        end,
    ))
}

fn operator_with_limits(source: &str, start: usize, end: usize) -> Option<(Block, usize)> {
    let mut lower = None;
    let mut upper = None;
    let mut at = end;
    loop {
        let rest = source[at..].trim_start();
        let slot = match rest.chars().next() {
            Some('_') if lower.is_none() => &mut lower,
            Some('^') if upper.is_none() => &mut upper,
            _ => break,
        };
        let (argument, next) = argument(source, source.len() - rest.len() + 1)?;
        *slot = Some(layout(argument.trim())?.0);
        at = next;
    }
    if lower.is_none() && upper.is_none() {
        return None;
    }

    let symbol = Block::text(latex::to_unicode(&source[start..end]));
    let baseline = upper.as_ref().map_or(0, |block| block.rows.len());
    let parts: Vec<&Block> = [upper.as_ref(), Some(&symbol), lower.as_ref()]
        .into_iter()
        .flatten()
        .collect();
    let width = parts.iter().map(|part| part.width()).max()?;
    Some((Block::stack(&parts, width, baseline), at))
}

/// Reads a `{...}` group, returning its contents and the index past it.
fn group(source: &str, start: usize) -> Option<(&str, usize)> {
    let body = source.get(start..)?.strip_prefix('{')?;
    let mut depth = 0usize;
    for (at, ch) in body.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' if depth == 0 => return Some((&body[..at], start + at + 2)),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Reads a script argument: a group, a command or a single character.
fn argument(source: &str, start: usize) -> Option<(&str, usize)> {
    let rest = &source[start..];
    let first = rest.chars().next()?;
    let len = match first {
        '{' => return group(source, start),
        '\\' => {
            1 + rest[1..]
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(rest.len() - 1)
        }
        _ => first.len_utf8(),
    };
    Some((&rest[..len], start + len))
}
