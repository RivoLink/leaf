use std::collections::VecDeque;

use super::links::{emit_linked_line, LinkSpan, LinkedSpan};
use super::width::{display_width, iter_cluster_widths, spans_width};
use ratatui::{
    style::Style,
    text::{Line, Span},
};

#[derive(Clone, Copy)]
struct PreformattedCluster<'a> {
    span_index: usize,
    text: &'a str,
    width: usize,
}

impl PreformattedCluster<'_> {
    fn is_whitespace(self) -> bool {
        self.text.chars().all(char::is_whitespace)
    }
}

pub(super) fn push_wrapped_prefixed_lines(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    body_spans: &mut Vec<LinkedSpan>,
    first_prefix: Vec<Span<'static>>,
    continuation_prefix: Vec<Span<'static>>,
    render_width: usize,
) {
    if body_spans.is_empty() {
        return;
    }

    let first_prefix_width: usize = first_prefix
        .iter()
        .map(|span| display_width(span.content.as_ref()))
        .sum();
    let continuation_prefix_width: usize = continuation_prefix
        .iter()
        .map(|span| display_width(span.content.as_ref()))
        .sum();
    let max_width = render_width
        .saturating_sub(first_prefix_width.max(continuation_prefix_width))
        .max(8);

    let total_width: usize = body_spans
        .iter()
        .map(|s| display_width(s.span.content.as_ref()))
        .sum();
    if total_width <= max_width {
        let mut all = unowned(first_prefix);
        all.append(body_spans);
        emit_linked_line(lines, ranges, all);
        return;
    }

    let mut current_prefix = unowned(first_prefix);
    let mut next_prefix = unowned(continuation_prefix);
    let mut current_width = 0usize;
    let mut body_started = false;

    let push_current = |lines: &mut Vec<Line<'static>>,
                        ranges: &mut Vec<LinkSpan>,
                        current_prefix: &mut Vec<LinkedSpan>,
                        next_prefix: &mut Vec<LinkedSpan>,
                        body_started: &mut bool,
                        current_width: &mut usize| {
        if *body_started {
            let keep = current_prefix
                .iter()
                .rposition(|s| !s.span.content.is_empty())
                .map_or(0, |i| i + 1);
            let carried = current_prefix.split_off(keep);
            emit_linked_line(lines, ranges, std::mem::take(current_prefix));
            *current_prefix = next_prefix.clone();
            current_prefix.extend(carried);
            *body_started = false;
            *current_width = 0;
        }
    };

    for LinkedSpan { span, link_id } in body_spans.drain(..) {
        if span.content.is_empty() {
            current_prefix.push(LinkedSpan::new(span, link_id));
            continue;
        }
        let style = span.style;
        let mut token = String::new();
        let mut token_is_space = false;

        let mut flush_token = |token: &mut String,
                               token_is_space: bool,
                               lines: &mut Vec<Line<'static>>,
                               ranges: &mut Vec<LinkSpan>,
                               current_prefix: &mut Vec<LinkedSpan>,
                               body_started: &mut bool,
                               current_width: &mut usize| {
            if token.is_empty() {
                return;
            }

            let token_width = display_width(token);
            if token_is_space {
                let keep_styled_padding = style.bg.is_some();
                if (*body_started || keep_styled_padding)
                    && *current_width + token_width <= max_width
                {
                    current_prefix.push(LinkedSpan::new(
                        Span::styled(std::mem::take(token), style),
                        link_id,
                    ));
                    *current_width += token_width;
                    *body_started = true;
                } else {
                    token.clear();
                }
                return;
            }

            if *body_started && *current_width + token_width > max_width {
                push_current(
                    lines,
                    ranges,
                    current_prefix,
                    &mut next_prefix,
                    body_started,
                    current_width,
                );
            }

            if token_width <= max_width {
                current_prefix.push(LinkedSpan::new(
                    Span::styled(std::mem::take(token), style),
                    link_id,
                ));
                *current_width += token_width;
                *body_started = true;
                return;
            }

            let mut chunk = String::new();
            let mut chunk_width = 0usize;
            for (cluster, cluster_w) in iter_cluster_widths(token) {
                let would_overflow = if *body_started {
                    *current_width + chunk_width + cluster_w > max_width
                } else {
                    chunk_width + cluster_w > max_width
                };
                if would_overflow {
                    if !chunk.is_empty() {
                        current_prefix.push(LinkedSpan::new(
                            Span::styled(std::mem::take(&mut chunk), style),
                            link_id,
                        ));
                        *body_started = true;
                    }
                    push_current(
                        lines,
                        ranges,
                        current_prefix,
                        &mut next_prefix,
                        body_started,
                        current_width,
                    );
                    chunk_width = 0;
                }

                chunk.push_str(cluster);
                chunk_width += cluster_w;
            }

            if !chunk.is_empty() {
                current_prefix.push(LinkedSpan::new(Span::styled(chunk, style), link_id));
                *current_width += chunk_width;
                *body_started = true;
            }
            token.clear();
        };

        for ch in span.content.chars() {
            let is_space = ch.is_whitespace();
            if token.is_empty() {
                token_is_space = is_space;
            } else if token_is_space != is_space {
                flush_token(
                    &mut token,
                    token_is_space,
                    lines,
                    ranges,
                    &mut current_prefix,
                    &mut body_started,
                    &mut current_width,
                );
                token_is_space = is_space;
            }
            token.push(ch);
        }

        flush_token(
            &mut token,
            token_is_space,
            lines,
            ranges,
            &mut current_prefix,
            &mut body_started,
            &mut current_width,
        );
    }

    if body_started {
        emit_linked_line(lines, ranges, current_prefix);
    }
}

pub(super) fn push_preformatted_line(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    body: &[LinkedSpan],
    first_prefix: Vec<Span<'static>>,
    continuation_prefix: Vec<Span<'static>>,
    render_width: usize,
) {
    let max_width = render_width
        .saturating_sub(spans_width(&first_prefix).max(spans_width(&continuation_prefix)))
        .max(8);
    let mut clusters = body
        .iter()
        .enumerate()
        .flat_map(|(idx, linked)| {
            iter_cluster_widths(&linked.span.content).map(move |(text, width)| {
                PreformattedCluster {
                    span_index: idx,
                    text,
                    width,
                }
            })
        })
        .peekable();
    let mut pending = VecDeque::new();

    let mut prefix = first_prefix;
    let mut row_clusters = Vec::new();
    loop {
        row_clusters.clear();
        let mut width = 0;
        let mut overflow = None;
        loop {
            let cluster = pending.pop_front().or_else(|| clusters.next());
            let Some(cluster) = cluster else {
                break;
            };
            if row_clusters.is_empty() || width + cluster.width <= max_width {
                width += cluster.width;
                row_clusters.push(cluster);
            } else {
                overflow = Some(cluster);
                break;
            }
        }
        let has_more = overflow.is_some() || !pending.is_empty() || clusters.peek().is_some();
        let text_start = row_clusters
            .iter()
            .position(|cluster| !cluster.is_whitespace())
            .unwrap_or(row_clusters.len());
        let space = if has_more {
            if overflow.is_some_and(PreformattedCluster::is_whitespace) {
                Some(row_clusters.len())
            } else {
                row_clusters
                    .iter()
                    .enumerate()
                    .skip(text_start)
                    .rev()
                    .find_map(|(idx, cluster)| cluster.is_whitespace().then_some(idx))
            }
        } else {
            None
        };
        let end = space.map_or(row_clusters.len(), |space| {
            row_clusters[..space]
                .iter()
                .rposition(|cluster| !cluster.is_whitespace())
                .map_or(text_start, |idx| idx + 1)
        });

        let mut row = unowned(prefix);
        for group in row_clusters[..end].chunk_by(|a, b| a.span_index == b.span_index) {
            let linked = &body[group[0].span_index];
            let text: String = group.iter().map(|cluster| cluster.text).collect();
            row.push(LinkedSpan::new(
                Span::styled(text, linked.span.style),
                linked.link_id,
            ));
        }
        emit_linked_line(lines, ranges, row);

        if !has_more {
            return;
        }
        if let Some(space) = space {
            let next_in_row =
                (space + 1..row_clusters.len()).find(|&idx| !row_clusters[idx].is_whitespace());
            let mut next_pending = VecDeque::new();
            if let Some(next) = next_in_row {
                next_pending.extend(row_clusters[next..].iter().copied());
                if let Some(cluster) = overflow {
                    next_pending.push_back(cluster);
                }
                next_pending.append(&mut pending);
            } else {
                let mut next = overflow;
                while let Some(cluster) = next
                    .take()
                    .or_else(|| pending.pop_front())
                    .or_else(|| clusters.next())
                {
                    if !cluster.is_whitespace() {
                        next_pending.push_back(cluster);
                        break;
                    }
                }
                next_pending.append(&mut pending);
            }
            pending = next_pending;
        } else if let Some(cluster) = overflow {
            pending.push_front(cluster);
        }
        prefix = continuation_prefix.clone();
    }
}

pub(super) fn unowned(spans: Vec<Span<'static>>) -> Vec<LinkedSpan> {
    spans
        .into_iter()
        .map(|s| LinkedSpan::new(s, None))
        .collect()
}

pub(super) fn push_wrapped_code_lines(
    lines: &mut Vec<Line<'static>>,
    content_spans: Vec<Span<'static>>,
    first_prefix: Vec<Span<'static>>,
    continuation_prefix: Vec<Span<'static>>,
    suffix_style: Style,
    available_content_width: usize,
) -> Vec<(usize, usize)> {
    let prefix_width = |prefix: &[Span<'static>]| -> usize { spans_width(prefix) + 1 };
    let mut clusters: Vec<(String, usize, Style)> = Vec::new();
    for span in &content_spans {
        let style = span.style;
        for (cluster, cluster_w) in iter_cluster_widths(&span.content) {
            clusters.push((cluster.to_string(), cluster_w, style));
        }
    }

    if clusters.is_empty() {
        let start = prefix_width(&first_prefix);
        let pad = " ".repeat(available_content_width + 1);
        let mut row = first_prefix;
        row.push(Span::raw(format!(" {pad}")));
        row.push(Span::styled("│", suffix_style));
        lines.push(Line::from(row));
        return vec![(start, start)];
    }

    let max_w = available_content_width.max(1);
    let mut content_cols = Vec::new();
    let mut pos = 0;
    let mut first_prefix = Some(first_prefix);

    while pos < clusters.len() {
        let prefix = first_prefix
            .take()
            .unwrap_or_else(|| continuation_prefix.clone());

        let row_start = pos;
        let mut row_width = 0;

        while pos < clusters.len() {
            let cluster_w = clusters[pos].1;
            if row_width + cluster_w > max_w && row_width > 0 {
                break;
            }
            row_width += cluster_w;
            pos += 1;
        }

        let start = prefix_width(&prefix);
        content_cols.push((start, start + row_width));
        let mut row = prefix;
        row.push(Span::raw(" "));

        let mut current_style: Option<Style> = None;
        let mut current_text = String::new();
        for (cluster, _, st) in &clusters[row_start..pos] {
            if current_style == Some(*st) {
                current_text.push_str(cluster);
            } else {
                if !current_text.is_empty() {
                    row.push(Span::styled(
                        std::mem::take(&mut current_text),
                        current_style.unwrap(),
                    ));
                }
                current_style = Some(*st);
                current_text.push_str(cluster);
            }
        }
        if !current_text.is_empty() {
            row.push(Span::styled(current_text, current_style.unwrap()));
        }

        let pad = max_w.saturating_sub(row_width);
        row.push(Span::raw(" ".repeat(pad + 1)));
        row.push(Span::styled("│", suffix_style));
        lines.push(Line::from(row));
    }
    content_cols
}
