mod blocks;
pub(crate) mod callouts;
mod fences;
mod footnotes;
mod frontmatter;
mod highlight;
mod html;
mod latex;
mod links;
mod lists;
mod markers;
mod mermaid;
mod spans;
mod syntax;
mod table_layout;
mod tables;
pub(crate) mod toc;
pub(crate) mod width;
mod wrapping;

pub(crate) use highlight::{highlight_line, highlight_matches_only};
pub(crate) use links::{LinkId, LinkSpan};
pub(crate) use syntax::{resolve_syntax, syntax_key};
use tables::{handle_table_event, start_table, TableBuf};
#[cfg(test)]
pub(crate) use width::line_plain_text;
pub(crate) use width::{
    build_searchable_lines, display_width, iter_cluster_widths, truncate_display_width,
};

use crate::theme::MarkdownTheme;
use pulldown_cmark::{
    CodeBlockKind, CowStr, Event as MdEvent, HeadingLevel, Options, Parser, Tag, TagEnd,
};
use ratatui::{
    style::Color,
    text::{Line, Span},
};
use std::{
    hash::{Hash, Hasher},
    io,
    path::PathBuf,
};
use toc::{normalize_toc, TocEntry};

use blocks::{
    block_prefix, flush_wrapped_spans, pop_trailing_blockquote_gap, push_code_block_lines,
    push_heading_lines, push_latex_block_lines, push_mermaid_block_lines, push_rule_line,
    trim_paragraph_gap_before_block, BlockLayout, CodeBlockRenderContext, EmbeddedBlockCtx,
    CODE_BLOCK_GUTTER,
};
pub(crate) use blocks::{CodeRow, BLOCKQUOTE_BAR};
pub(crate) use callouts::is_callout_icon;
use callouts::{callout_color, callout_icon, callout_title_style, CalloutTitle, TitleStep};
use fences::normalize_code_fences;
pub(crate) use footnotes::is_footnote_number;
use html::{starts_with_pre, PreBlock};
use links::{emit_linked_line, register_link, LinkedSpan};
use lists::{
    definition_item_prefixes, end_item, end_list, flush_list_item_spans, list_item_prefix,
    start_item, start_list, ItemState, ListKind,
};
pub(crate) use lists::{
    is_ordered_marker, DEFAULT_LIST_BULLET_SYMBOLS, TASK_CHECKED, TASK_CHECKED_ALT, TASK_UNCHECKED,
};
use markers::push_custom_marker_spans;
use spans::{
    append_html_style_text, handle_html_tag_event, handle_inline_style_event, inline_text_style,
    normalize_html_tag, push_inline_code_span, push_inline_latex_span, push_link_marker,
    push_mark_span, HtmlBufferKind, HtmlStyleBuffer, HtmlTagName, HtmlTagOutcome, InlineStyleState,
};

pub(crate) const DEFAULT_LINK_MARKER: &str = "#";

thread_local! {
    static LINK_MARKER: std::cell::RefCell<String> =
        std::cell::RefCell::new(DEFAULT_LINK_MARKER.to_string());
}

pub(crate) fn with_link_marker<R>(f: impl FnOnce(&str) -> R) -> R {
    LINK_MARKER.with(|c| f(&c.borrow()))
}

pub(crate) fn set_link_marker(marker: &str) {
    LINK_MARKER.with(|c| {
        c.borrow_mut().replace_range(.., marker);
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LastBlock {
    Other,
    Paragraph,
    Blockquote,
}

struct LeadingBrHtmlBlock {
    pending_source_line: Option<usize>,
    collecting_text: bool,
}

#[derive(Default)]
pub(super) struct DefinitionListFrame {
    in_definition: bool,
    marker_emitted: bool,
}

pub(crate) fn hash_str(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn read_file_state(path: &PathBuf) -> Option<crate::app::FileState> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(crate::app::FileState {
        modified: metadata.modified().ok()?,
        len: metadata.len(),
    })
}

pub(crate) fn hash_file_contents(path: &PathBuf) -> io::Result<u64> {
    std::fs::read_to_string(path).map(|contents| hash_str(&contents))
}

pub(crate) const DEFAULT_RENDER_WIDTH: usize = 80;

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn start_heading(in_heading: &mut Option<u8>, level: HeadingLevel) {
    *in_heading = Some(heading_level(level));
}

fn end_heading(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    toc: &mut Vec<TocEntry>,
    spans: &mut Vec<LinkedSpan>,
    in_heading: &mut Option<u8>,
    render_width: usize,
    theme: &MarkdownTheme,
) {
    push_heading_lines(
        lines,
        ranges,
        toc,
        spans,
        in_heading.unwrap_or(1),
        render_width,
        theme,
    );
    *in_heading = None;
}

fn start_code_block(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    last_block: LastBlock,
    in_code: &mut bool,
    code_buf: &mut String,
    code_lang: &mut String,
    kind: &CodeBlockKind<'_>,
) {
    trim_paragraph_gap_before_block(lines, ranges, last_block);
    *in_code = true;
    code_buf.clear();
    *code_lang = match kind {
        CodeBlockKind::Fenced(lang) => lang.to_string(),
        CodeBlockKind::Indented => String::new(),
    };
}

#[allow(clippy::too_many_arguments)]
fn end_paragraph(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    spans: &mut Vec<LinkedSpan>,
    blockquote_depth: usize,
    list_stack: &[ListKind],
    item_stack: &mut [ItemState],
    render_width: usize,
    theme: &MarkdownTheme,
    marker_colors: &[Option<Color>],
    definition_lists: &mut [DefinitionListFrame],
    bullet_symbols: &[String],
    in_definition_title: bool,
) {
    let in_definition = in_definition_title
        || definition_lists
            .last()
            .is_some_and(|frame| frame.in_definition);
    flush_spans_in_context(
        lines,
        ranges,
        spans,
        blockquote_depth,
        list_stack,
        item_stack,
        definition_lists,
        bullet_symbols,
        render_width,
        theme,
        marker_colors,
    );
    if in_definition {
        return;
    }
    let gap = if blockquote_depth > 0 {
        if !item_stack.is_empty() {
            Line::from(list_item_prefix(
                blockquote_depth,
                list_stack,
                item_stack,
                theme,
                marker_colors,
            ))
        } else {
            Line::from(block_prefix(blockquote_depth, theme, marker_colors))
        }
    } else {
        Line::from("")
    };
    lines.push(gap);
}

#[allow(clippy::too_many_arguments)]
fn context_prefixes(
    blockquote_depth: usize,
    list_stack: &[ListKind],
    item_stack: &mut [ItemState],
    definition_lists: &mut [DefinitionListFrame],
    bullet_symbols: &[String],
    theme: &MarkdownTheme,
    marker_colors: &[Option<Color>],
) -> (Vec<Span<'static>>, Vec<Span<'static>>) {
    if let Some(definition) = definition_lists
        .last_mut()
        .filter(|definition| definition.in_definition)
    {
        let marker_emitted = std::mem::replace(&mut definition.marker_emitted, true);
        return definition_item_prefixes(
            blockquote_depth,
            list_stack,
            item_stack,
            bullet_symbols,
            marker_emitted,
            theme,
            marker_colors,
        );
    }
    let mut prefix = || {
        list_item_prefix(
            blockquote_depth,
            list_stack,
            item_stack,
            theme,
            marker_colors,
        )
    };
    (prefix(), prefix())
}

#[allow(clippy::too_many_arguments)]
fn flush_spans_in_context(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    spans: &mut Vec<LinkedSpan>,
    blockquote_depth: usize,
    list_stack: &[ListKind],
    item_stack: &mut [ItemState],
    definition_lists: &mut [DefinitionListFrame],
    bullet_symbols: &[String],
    render_width: usize,
    theme: &MarkdownTheme,
    marker_colors: &[Option<Color>],
) -> bool {
    if spans.is_empty() {
        return false;
    }
    let (first_prefix, continuation_prefix) = context_prefixes(
        blockquote_depth,
        list_stack,
        item_stack,
        definition_lists,
        bullet_symbols,
        theme,
        marker_colors,
    );
    wrapping::push_wrapped_prefixed_lines(
        lines,
        ranges,
        spans,
        first_prefix,
        continuation_prefix,
        render_width,
    );
    true
}

fn end_blockquote(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    spans: &mut Vec<LinkedSpan>,
    blockquote_depth: &mut usize,
    theme: &MarkdownTheme,
    marker_colors: &[Option<Color>],
) {
    if !spans.is_empty() {
        let mut all = wrapping::unowned(block_prefix(*blockquote_depth, theme, marker_colors));
        all.append(spans);
        emit_linked_line(lines, ranges, all);
    }
    pop_trailing_blockquote_gap(lines);
    *blockquote_depth = blockquote_depth.saturating_sub(1);
    if *blockquote_depth == 0 {
        lines.push(Line::from(""));
    } else {
        lines.push(Line::from(block_prefix(
            *blockquote_depth,
            theme,
            marker_colors,
        )));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_callout_header(
    lines: &mut Vec<Line<'static>>,
    ranges: &mut Vec<LinkSpan>,
    spans: &mut Vec<LinkedSpan>,
    title: CalloutTitle,
    blockquote_depth: usize,
    list_stack: &[ListKind],
    item_stack: &mut [ItemState],
    render_width: usize,
    theme: &MarkdownTheme,
    marker_colors: &[Option<Color>],
) {
    let style = callout_title_style(callout_color(title.marker.kind, theme));
    let icon = LinkedSpan::new(
        Span::styled(format!("{} ", callout_icon(title.marker.kind)), style),
        None,
    );
    if title.marker.has_title && !spans.is_empty() {
        for linked in spans.iter_mut() {
            if linked.link_id.is_none() && linked.span.style.bg.is_none() {
                linked.span.style = linked.span.style.patch(style);
            }
        }
        spans.insert(0, icon);
    } else {
        *spans = vec![
            icon,
            LinkedSpan::new(Span::styled(title.marker.label, style), None),
        ];
    }
    flush_wrapped_spans(
        lines,
        ranges,
        spans,
        blockquote_depth,
        list_stack,
        item_stack,
        render_width,
        theme,
        marker_colors,
    );
}

fn rule_width(render_width: usize, indent: usize) -> usize {
    render_width.saturating_sub(indent).max(8)
}

const CUSTOM_MARKERS: &[markers::CustomMarker] = &[markers::MARK_MARKER];

fn flush_html_style_buffer(
    buffer: &mut HtmlStyleBuffer,
    spans: &mut Vec<LinkedSpan>,
    theme: &MarkdownTheme,
) {
    if let Some((kind, link_id, text)) = buffer.take() {
        match kind {
            HtmlBufferKind::Mark => push_mark_span(spans, &text, theme, link_id),
            HtmlBufferKind::Code => push_inline_code_span(spans, &text, theme, link_id),
        }
    }
}

fn close_inline_block(
    buffer: &mut HtmlStyleBuffer,
    spans: &mut Vec<LinkedSpan>,
    inline: &mut InlineStyleState,
    theme: &MarkdownTheme,
) {
    flush_html_style_buffer(buffer, spans, theme);
    inline.reset_html_counters();
}

fn normalize_html_block_text(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn soft_break_joiner_between(previous_text: &str, next_text: &str) -> &'static str {
    let previous = previous_text.chars().next_back();
    let next = next_text
        .chars()
        .find(|character| !matches!(character, ' ' | '\t' | '>'));
    width::soft_break_joiner(previous, next)
}

fn html_block_lines<'a>(
    raw: &'a str,
    source_offset: usize,
) -> impl Iterator<Item = (usize, &'a str)> + 'a {
    let mut line_offset = source_offset;
    raw.split_inclusive('\n').map(move |line| {
        let source_offset = line_offset;
        line_offset += line.len();
        (source_offset, line.strip_suffix('\n').unwrap_or(line))
    })
}

fn leading_br_html_block_text<'a>(
    raw: &'a str,
    source: &str,
    offset: usize,
) -> Option<(usize, &'a str)> {
    let prefix = source.get(..offset)?;
    let (previous_lines, current_line_prefix) = prefix.rsplit_once('\n').unwrap_or(("", prefix));
    let previous_line = previous_lines.rsplit('\n').next().unwrap_or("");
    if !current_line_prefix.trim().is_empty() || !previous_line.trim().is_empty() {
        return None;
    }

    let (tag, body, text_offset) = match raw.split_once('\n') {
        Some((tag, body)) => (tag, body, tag.len() + 1),
        None => (raw, "", raw.len()),
    };
    if !matches!(normalize_html_tag(tag), Some((HtmlTagName::Br, true))) || body.contains('<') {
        return None;
    }

    Some((text_offset, body))
}

#[allow(clippy::too_many_arguments)]
fn push_text_event(
    spans: &mut Vec<LinkedSpan>,
    code_buf: &mut String,
    text: &str,
    in_code: bool,
    theme: &MarkdownTheme,
    blockquote_depth: usize,
    inline: InlineStyleState,
    definition_title: bool,
    html_style_buffer: &mut HtmlStyleBuffer,
) {
    if text.is_empty() {
        return;
    }
    if in_code {
        code_buf.push_str(text);
        return;
    }

    if append_html_style_text(html_style_buffer, text, inline.link_id) {
        return;
    }

    let fallback = inline_text_style(theme, blockquote_depth, inline, definition_title);
    push_custom_marker_spans(text, CUSTOM_MARKERS, fallback, theme, inline.link_id, spans);
}

#[derive(Clone, Debug)]
pub(crate) struct CodeBlockInfo {
    pub(crate) rendered_start: usize,
    pub(crate) rendered_end: usize,
    pub(crate) rendered_offset: usize,
    pub(crate) rendered_width: usize,
    pub(crate) raw_content: String,
    pub(crate) code_rows: Vec<CodeRow>,
}

fn record_code_block(
    code_blocks: &mut Vec<CodeBlockInfo>,
    raw_content: String,
    rendered_start: usize,
    rendered_end: usize,
    layout: BlockLayout,
) {
    if rendered_end < rendered_start {
        return;
    }
    code_blocks.push(CodeBlockInfo {
        rendered_start,
        rendered_end,
        rendered_offset: layout.prefix_width,
        rendered_width: layout.rendered_width,
        raw_content,
        code_rows: layout.code_rows,
    });
}

#[derive(Clone, Default)]
pub(crate) struct ParseResult {
    pub(crate) lines: Vec<Line<'static>>,
    pub(crate) toc: Vec<TocEntry>,
    pub(crate) link_spans: Vec<LinkSpan>,
    pub(crate) link_urls: Vec<String>,
    pub(crate) line_number_map: Vec<usize>,
    pub(crate) source_line_map: Vec<usize>,
    pub(crate) paragraph_map: Vec<usize>,
    pub(crate) code_blocks: Vec<CodeBlockInfo>,
}

#[cfg(test)]
impl From<ParseResult> for (Vec<Line<'static>>, Vec<TocEntry>, Vec<LinkSpan>, Vec<usize>) {
    fn from(p: ParseResult) -> Self {
        (p.lines, p.toc, p.link_spans, p.line_number_map)
    }
}

#[cfg(test)]
pub(crate) fn parse_markdown(
    src: &str,
    ss: &syntect::parsing::SyntaxSet,
    theme: &syntect::highlighting::Theme,
    md_theme: &MarkdownTheme,
    file_mode: bool,
    code_line_numbers: bool,
) -> ParseResult {
    parse_markdown_with_width(
        src,
        ss,
        theme,
        DEFAULT_RENDER_WIDTH,
        md_theme,
        file_mode,
        code_line_numbers,
        true,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_markdown_with_width(
    src: &str,
    ss: &syntect::parsing::SyntaxSet,
    theme: &syntect::highlighting::Theme,
    render_width: usize,
    theme_colors: &MarkdownTheme,
    file_mode: bool,
    code_line_numbers: bool,
    keep_soft_breaks: bool,
) -> ParseResult {
    parse_markdown_with_width_and_bullets(
        src,
        ss,
        theme,
        render_width,
        theme_colors,
        file_mode,
        code_line_numbers,
        keep_soft_breaks,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_markdown_with_width_and_bullets(
    src: &str,
    ss: &syntect::parsing::SyntaxSet,
    theme: &syntect::highlighting::Theme,
    render_width: usize,
    theme_colors: &MarkdownTheme,
    file_mode: bool,
    code_line_numbers: bool,
    keep_soft_breaks: bool,
    bullet_symbols: &[String],
) -> ParseResult {
    let original_src = src;
    let (src, fm_pairs) = frontmatter::extract_frontmatter(src);
    let fm_byte_count = original_src.len() - src.len();
    let fm_line_count = frontmatter::count_line_breaks(&original_src[..fm_byte_count]);
    let file_mode_offset = if file_mode { 1usize } else { 0 };

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut state = LineMapState::new();

    if let Some(ref pairs) = fm_pairs {
        let vertical = frontmatter::is_vertical(pairs);
        let tb = TableBuf::from_key_value_pairs(pairs, vertical);
        tb.render(theme_colors, render_width, &mut lines, &mut Vec::new());
        state.mark_all_new(lines.len());
    }
    let mut toc: Vec<TocEntry> = Vec::new();

    let mut spans: Vec<LinkedSpan> = Vec::new();
    let mut in_heading: Option<u8> = None;
    let mut link_spans: Vec<LinkSpan> = Vec::new();
    let mut link_urls: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();
    let mut code_blocks: Vec<CodeBlockInfo> = Vec::new();
    let mut blockquote_depth = 0usize;
    let mut inline = InlineStyleState::default();
    let mut html_style_buffer: HtmlStyleBuffer = None;
    let mut list_stack: Vec<ListKind> = Vec::new();
    let mut item_stack: Vec<ItemState> = Vec::new();
    let mut definition_lists: Vec<DefinitionListFrame> = Vec::new();
    let mut in_definition_title = false;
    let mut table: Option<TableBuf> = None;
    let mut last_block = LastBlock::Other;
    // Line count just after the latest display math block and its gap.
    let mut display_math_end: Option<usize> = None;
    let mut blockquote_colors: Vec<Option<Color>> = Vec::new();
    let mut callout_title: Option<CalloutTitle> = None;
    let mut prev_event_end: usize = 0;
    let mut footnotes = footnotes::FootnotesBuf::default();
    let mut leading_br_html_block: Option<LeadingBrHtmlBlock> = None;
    let mut pre_block: Option<PreBlock> = None;

    let normalized = normalize_code_fences(src);
    let line_starts = compute_line_starts(&normalized);
    let parser_options = Options::all()
        - Options::ENABLE_GFM
        - Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        - Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS;
    for (mut ev, range) in Parser::new_ext(&normalized, parser_options).into_offset_iter() {
        state.truncate(lines.len());
        let mut before = lines.len();
        if !matches!(&ev, MdEvent::Html(_)) {
            if let Some(source_line) = leading_br_html_block
                .take()
                .and_then(|block| block.pending_source_line)
            {
                state.current_src_line = source_line;
                end_paragraph(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                    &mut definition_lists,
                    bullet_symbols,
                    in_definition_title,
                );
                state.mark_wrapped(before, lines.len(), &lines);
                before = lines.len();
                last_block = LastBlock::Paragraph;
            }
        }
        let raw_line = byte_to_line(&line_starts, range.start);
        state.current_src_line = (raw_line + fm_line_count)
            .saturating_sub(file_mode_offset)
            .max(1);
        match callout_title.as_mut().map(|title| title.step(&ev, &range)) {
            None | Some(TitleStep::Pass) => {}
            Some(TitleStep::Cancel) => {
                callout_title = None;
                if let Some(color) = blockquote_colors.last_mut() {
                    *color = None;
                }
            }
            Some(TitleStep::Skip) => {
                prev_event_end = range.end;
                continue;
            }
            Some(TitleStep::Trim(offset)) => {
                if let MdEvent::Text(text) = ev {
                    ev = MdEvent::Text(match text {
                        CowStr::Borrowed(text) => CowStr::Borrowed(&text[offset..]),
                        text => text[offset..].to_string().into(),
                    });
                }
            }
            Some(TitleStep::Finish { consume }) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                let title = callout_title
                    .take()
                    .expect("finish implies a pending title");
                push_callout_header(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    title,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                );
                state.mark_wrapped(before, lines.len(), &lines);
                last_block = LastBlock::Other;
                if consume {
                    prev_event_end = range.end;
                    continue;
                }
                before = lines.len();
            }
        }
        let text_depth = if callout_title.is_some() {
            0
        } else {
            blockquote_depth
        };
        if let Some(block) = pre_block.as_mut() {
            if let MdEvent::Html(text) | MdEvent::Text(text) = &ev {
                block.push(text, state.current_src_line);
                prev_event_end = range.end;
                continue;
            }
        }
        if table.is_some()
            && handle_table_event(
                &mut table,
                &ev,
                theme_colors,
                &mut lines,
                render_width,
                &mut link_urls,
                &mut link_spans,
            )
        {
            if lines.len() > before {
                state.mark_table_lines(lines.len(), &lines);
            } else {
                state.mark_all_new(lines.len());
            }
            prev_event_end = range.end;
            continue;
        }
        if handle_inline_style_event(
            &ev,
            &mut inline,
            &mut spans,
            theme_colors,
            text_depth,
            &mut link_urls,
        ) {
            prev_event_end = range.end;
            continue;
        }

        let mut wraps = false;
        let soft_break_flushed = !in_code && keep_soft_breaks && matches!(ev, MdEvent::SoftBreak);
        match ev {
            MdEvent::Start(Tag::Table(aligns)) => {
                start_table(
                    &mut table,
                    &aligns,
                    block_prefix(blockquote_depth, theme_colors, &blockquote_colors),
                );
            }
            MdEvent::Start(Tag::Heading { level, .. }) => {
                start_heading(&mut in_heading, level);
            }
            MdEvent::End(TagEnd::Heading(_)) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                end_heading(
                    &mut lines,
                    &mut link_spans,
                    &mut toc,
                    &mut spans,
                    &mut in_heading,
                    render_width,
                    theme_colors,
                );
                last_block = LastBlock::Other;
            }
            MdEvent::Start(Tag::Paragraph) => {}
            MdEvent::End(TagEnd::Paragraph) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                // A paragraph ending in display math already has its gap.
                if !(spans.is_empty() && display_math_end == Some(lines.len())) {
                    end_paragraph(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        blockquote_depth,
                        &list_stack,
                        &mut item_stack,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                        &mut definition_lists,
                        bullet_symbols,
                        in_definition_title,
                    );
                    last_block = LastBlock::Paragraph;
                }
                wraps = true;
            }
            MdEvent::Start(Tag::CodeBlock(kind)) => {
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                start_code_block(
                    &mut lines,
                    &mut link_spans,
                    last_block,
                    &mut in_code,
                    &mut code_buf,
                    &mut code_lang,
                    &kind,
                );
                last_block = LastBlock::Other;
            }
            MdEvent::End(TagEnd::CodeBlock) => {
                in_code = false;
                let raw_content = code_buf.clone();
                let rendered_start = lines.len();
                let layout = if code_lang == "latex" || code_lang == "tex" {
                    let layout = push_latex_block_lines(
                        &mut lines,
                        &code_buf,
                        EmbeddedBlockCtx {
                            render_width,
                            theme: theme_colors,
                            blockquote_depth,
                            blockquote_colors: &blockquote_colors,
                            list_stack: &list_stack,
                            code_line_numbers,
                        },
                        &mut item_stack,
                    );
                    code_buf.clear();
                    code_lang.clear();
                    wraps = true;
                    layout
                } else if code_lang == "mermaid" {
                    let layout = push_mermaid_block_lines(
                        &mut lines,
                        &code_buf,
                        EmbeddedBlockCtx {
                            render_width,
                            theme: theme_colors,
                            blockquote_depth,
                            blockquote_colors: &blockquote_colors,
                            list_stack: &list_stack,
                            code_line_numbers,
                        },
                        &mut item_stack,
                    );
                    code_buf.clear();
                    code_lang.clear();
                    layout
                } else {
                    let layout = push_code_block_lines(
                        &mut lines,
                        &mut code_buf,
                        &mut code_lang,
                        CodeBlockRenderContext {
                            ss,
                            theme,
                            render_width,
                            theme_colors,
                            blockquote_depth,
                            blockquote_colors: &blockquote_colors,
                            list_stack: &list_stack,
                            file_mode,
                            code_line_numbers,
                        },
                        &mut item_stack,
                    );
                    wraps = true;
                    layout
                };
                if !footnotes.is_active() {
                    record_code_block(
                        &mut code_blocks,
                        raw_content,
                        rendered_start,
                        lines.len().saturating_sub(1),
                        layout,
                    );
                }
                lines.push(Line::from(""));
                last_block = LastBlock::Other;
            }
            MdEvent::Code(text)
                if append_html_style_text(
                    &mut html_style_buffer,
                    text.as_ref(),
                    inline.link_id,
                ) => {}
            MdEvent::Code(text) => {
                push_inline_code_span(&mut spans, text.as_ref(), theme_colors, inline.link_id);
            }
            MdEvent::Start(Tag::BlockQuote(_)) => {
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                let source_between = normalized.get(prev_event_end..range.start).unwrap_or("");
                let has_explicit_gap = source_between.split_inclusive('\n').any(|line| {
                    if !line.ends_with('\n') {
                        return false;
                    }
                    let content = line.trim_end_matches('\n').trim_start();
                    content.starts_with('>')
                        && content.get(1..).is_none_or(|rest| rest.trim().is_empty())
                });
                if last_block == LastBlock::Paragraph
                    && (!item_stack.is_empty() || blockquote_depth > 0)
                    && !has_explicit_gap
                {
                    trim_paragraph_gap_before_block(&mut lines, &mut link_spans, last_block);
                }
                blockquote_depth += 1;
                let marker = callouts::parse_callout_marker(&normalized, range.start);
                blockquote_colors.push(
                    marker
                        .as_ref()
                        .map(|marker| callout_color(marker.kind, theme_colors)),
                );
                callout_title = marker.map(CalloutTitle::new);
            }
            MdEvent::End(TagEnd::BlockQuote(_)) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                end_blockquote(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    &mut blockquote_depth,
                    theme_colors,
                    &blockquote_colors,
                );
                blockquote_colors.pop();
                wraps = true;
                last_block = LastBlock::Blockquote;
            }
            MdEvent::Start(Tag::DefinitionList) => {
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                trim_paragraph_gap_before_block(&mut lines, &mut link_spans, last_block);
                definition_lists.push(DefinitionListFrame::default());
                last_block = LastBlock::Other;
            }
            MdEvent::End(TagEnd::DefinitionList) => {
                let flushed = flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                );
                definition_lists
                    .pop()
                    .expect("definition list end without a matching start");
                let add_gap = list_stack.is_empty();
                if add_gap {
                    lines.push(Line::from(""));
                }
                wraps = flushed || add_gap;
                last_block = LastBlock::Other;
            }
            MdEvent::Start(Tag::DefinitionListTitle) => {
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                in_definition_title = true;
                last_block = LastBlock::Other;
            }
            MdEvent::End(TagEnd::DefinitionListTitle) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                in_definition_title = false;
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                last_block = LastBlock::Other;
            }
            MdEvent::Start(Tag::DefinitionListDefinition) => {
                let definition = definition_lists
                    .last_mut()
                    .expect("definition outside a definition list");
                definition.in_definition = true;
                definition.marker_emitted = false;
                last_block = LastBlock::Other;
            }
            MdEvent::End(TagEnd::DefinitionListDefinition) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                let definition = definition_lists
                    .last_mut()
                    .expect("definition end outside a definition list");
                definition.in_definition = false;
                definition.marker_emitted = false;
                last_block = LastBlock::Other;
            }
            MdEvent::Start(Tag::List(start)) => {
                if !item_stack.is_empty() && !spans.is_empty() {
                    flush_list_item_spans(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        &list_stack,
                        &mut item_stack,
                        blockquote_depth,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                    );
                    wraps = true;
                }
                start_list(
                    &mut lines,
                    &mut link_spans,
                    last_block,
                    &mut list_stack,
                    start,
                    bullet_symbols,
                );
                last_block = LastBlock::Other;
            }
            MdEvent::End(TagEnd::List(_)) => {
                end_list(&mut lines, &mut list_stack);
                last_block = LastBlock::Other;
            }
            MdEvent::Start(Tag::Item) => {
                start_item(&mut item_stack, blockquote_depth);
            }
            MdEvent::End(TagEnd::Item) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                end_item(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    &mut list_stack,
                    &mut item_stack,
                    blockquote_depth,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                );
                wraps = true;
                last_block = LastBlock::Other;
            }
            MdEvent::Rule => {
                push_rule_line(&mut lines, render_width, theme_colors);
                last_block = LastBlock::Other;
            }
            MdEvent::Text(text) => {
                push_text_event(
                    &mut spans,
                    &mut code_buf,
                    text.as_ref(),
                    in_code,
                    theme_colors,
                    text_depth,
                    inline,
                    in_definition_title,
                    &mut html_style_buffer,
                );
            }
            MdEvent::SoftBreak if !in_code && !keep_soft_breaks => {
                push_text_event(
                    &mut spans,
                    &mut code_buf,
                    soft_break_joiner_between(&normalized[..range.start], &normalized[range.end..]),
                    in_code,
                    theme_colors,
                    blockquote_depth,
                    inline,
                    in_definition_title,
                    &mut html_style_buffer,
                );
            }
            MdEvent::SoftBreak | MdEvent::HardBreak if !in_code => {
                flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                );
                wraps = true;
            }
            MdEvent::SoftBreak | MdEvent::HardBreak => {}
            MdEvent::InlineHtml(raw) if !in_code => {
                match handle_html_tag_event(raw.as_ref(), &mut inline, &mut spans) {
                    HtmlTagOutcome::Consumed => {}
                    HtmlTagOutcome::OpenStyleBuffer(kind) => {
                        if html_style_buffer.is_none() {
                            html_style_buffer = Some((kind, inline.link_id, String::new()));
                        }
                    }
                    HtmlTagOutcome::CloseStyleBuffer(kind) => {
                        if matches!(&html_style_buffer, Some((k, _, _)) if *k == kind) {
                            flush_html_style_buffer(
                                &mut html_style_buffer,
                                &mut spans,
                                theme_colors,
                            );
                        }
                    }
                    HtmlTagOutcome::OpenLink(url) => {
                        inline.open_html_link(register_link(&mut link_urls, &url));
                        push_link_marker(&mut spans, theme_colors, inline, text_depth);
                    }
                    HtmlTagOutcome::CloseLink => inline.close_html_link(),
                    HtmlTagOutcome::HardBreak => {
                        flush_html_style_buffer(&mut html_style_buffer, &mut spans, theme_colors);
                        flush_spans_in_context(
                            &mut lines,
                            &mut link_spans,
                            &mut spans,
                            blockquote_depth,
                            &list_stack,
                            &mut item_stack,
                            &mut definition_lists,
                            bullet_symbols,
                            render_width,
                            theme_colors,
                            &blockquote_colors,
                        );
                        wraps = true;
                    }
                    HtmlTagOutcome::NotRecognized => {
                        push_text_event(
                            &mut spans,
                            &mut code_buf,
                            raw.as_ref(),
                            in_code,
                            theme_colors,
                            blockquote_depth,
                            inline,
                            in_definition_title,
                            &mut html_style_buffer,
                        );
                    }
                }
            }
            MdEvent::Start(Tag::HtmlBlock) if starts_with_pre(&normalized[range.clone()]) => {
                close_inline_block(
                    &mut html_style_buffer,
                    &mut spans,
                    &mut inline,
                    theme_colors,
                );
                wraps = flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                );
                pre_block = Some(PreBlock::default());
            }
            MdEvent::End(TagEnd::HtmlBlock) => {
                let pre_lines = pre_block
                    .take()
                    .map(|block| block.render(theme_colors, &mut link_urls))
                    .unwrap_or_default();
                if !pre_lines.is_empty() {
                    for line in pre_lines {
                        let (first_prefix, continuation_prefix) = context_prefixes(
                            blockquote_depth,
                            &list_stack,
                            &mut item_stack,
                            &mut definition_lists,
                            bullet_symbols,
                            theme_colors,
                            &blockquote_colors,
                        );
                        wrapping::push_preformatted_line(
                            &mut lines,
                            &mut link_spans,
                            &line.spans,
                            first_prefix,
                            continuation_prefix,
                            render_width,
                        );
                        state.current_src_line = line.source_line;
                        state.mark_line(lines.len());
                    }
                    end_paragraph(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        blockquote_depth,
                        &list_stack,
                        &mut item_stack,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                        &mut definition_lists,
                        bullet_symbols,
                        in_definition_title,
                    );
                    last_block = LastBlock::Other;
                }
            }
            MdEvent::Html(raw) if !in_code => {
                let block_text = if let Some(block) = leading_br_html_block.as_mut() {
                    if !block.collecting_text || raw.as_ref().contains('<') {
                        block.collecting_text = false;
                        None
                    } else {
                        Some((range.start, raw.as_ref()))
                    }
                } else if let Some((text_offset, body)) =
                    leading_br_html_block_text(raw.as_ref(), &normalized, range.start)
                {
                    close_inline_block(
                        &mut html_style_buffer,
                        &mut spans,
                        &mut inline,
                        theme_colors,
                    );
                    flush_spans_in_context(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        blockquote_depth,
                        &list_stack,
                        &mut item_stack,
                        &mut definition_lists,
                        bullet_symbols,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                    );
                    state.mark_wrapped(before, lines.len(), &lines);
                    before = lines.len();
                    leading_br_html_block = Some(LeadingBrHtmlBlock {
                        pending_source_line: None,
                        collecting_text: true,
                    });
                    Some((range.start + text_offset, body))
                } else {
                    None
                };

                if let (Some((body_offset, body)), Some(block)) =
                    (block_text, leading_br_html_block.as_mut())
                {
                    for (source_offset, raw_line) in html_block_lines(body, body_offset) {
                        let text = normalize_html_block_text(raw_line);
                        if text.is_empty() {
                            continue;
                        }

                        let raw_line = byte_to_line(&line_starts, source_offset);
                        let source_line = (raw_line + fm_line_count)
                            .saturating_sub(file_mode_offset)
                            .max(1);

                        match (block.pending_source_line, keep_soft_breaks) {
                            (Some(previous_source_line), true) => {
                                state.current_src_line = previous_source_line;
                                flush_spans_in_context(
                                    &mut lines,
                                    &mut link_spans,
                                    &mut spans,
                                    blockquote_depth,
                                    &list_stack,
                                    &mut item_stack,
                                    &mut definition_lists,
                                    bullet_symbols,
                                    render_width,
                                    theme_colors,
                                    &blockquote_colors,
                                );
                                state.mark_wrapped(before, lines.len(), &lines);
                                before = lines.len();
                                state.soft_continuation = true;
                                block.pending_source_line = Some(source_line);
                            }
                            (Some(_), false) => {
                                let previous_text =
                                    normalized[..source_offset].trim_end_matches(['\r', '\n']);
                                push_text_event(
                                    &mut spans,
                                    &mut code_buf,
                                    soft_break_joiner_between(
                                        previous_text,
                                        &normalized[source_offset..],
                                    ),
                                    in_code,
                                    theme_colors,
                                    text_depth,
                                    inline,
                                    in_definition_title,
                                    &mut html_style_buffer,
                                );
                            }
                            (None, _) => {
                                block.pending_source_line = Some(source_line);
                            }
                        }

                        state.current_src_line = source_line;
                        push_text_event(
                            &mut spans,
                            &mut code_buf,
                            &text,
                            in_code,
                            theme_colors,
                            text_depth,
                            inline,
                            in_definition_title,
                            &mut html_style_buffer,
                        );
                    }
                }
            }
            MdEvent::InlineMath(text) => {
                push_inline_latex_span(&mut spans, text.as_ref(), theme_colors, inline.link_id);
            }
            MdEvent::DisplayMath(text) => {
                if !spans.is_empty() {
                    flush_spans_in_context(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        blockquote_depth,
                        &list_stack,
                        &mut item_stack,
                        &mut definition_lists,
                        bullet_symbols,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                    );
                }
                trim_paragraph_gap_before_block(&mut lines, &mut link_spans, last_block);
                let raw_content = text.as_ref().trim().to_string();
                let rendered_start = lines.len();
                let layout = push_latex_block_lines(
                    &mut lines,
                    text.as_ref(),
                    EmbeddedBlockCtx {
                        render_width,
                        theme: theme_colors,
                        blockquote_depth,
                        blockquote_colors: &blockquote_colors,
                        list_stack: &list_stack,
                        code_line_numbers,
                    },
                    &mut item_stack,
                );
                if !footnotes.is_active() {
                    record_code_block(
                        &mut code_blocks,
                        raw_content,
                        rendered_start,
                        lines.len().saturating_sub(1),
                        layout,
                    );
                }
                lines.push(Line::from(""));
                display_math_end = Some(lines.len());
                wraps = true;
                last_block = LastBlock::Other;
            }
            MdEvent::TaskListMarker(checked) => {
                if let Some(item) = item_stack.last_mut() {
                    item.checkbox = Some(checked);
                }
            }
            MdEvent::FootnoteReference(label) => {
                let n = footnotes.register_reference(label.as_ref());
                footnotes::push_footnote_reference_span(&mut spans, n, theme_colors);
            }
            MdEvent::Start(Tag::FootnoteDefinition(label)) => {
                if flush_spans_in_context(
                    &mut lines,
                    &mut link_spans,
                    &mut spans,
                    blockquote_depth,
                    &list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    bullet_symbols,
                    render_width,
                    theme_colors,
                    &blockquote_colors,
                ) {
                    wraps = true;
                }
                let def_src_line = state.current_src_line;
                let snapshot = footnotes::DefinitionSnapshot::take_from(
                    &mut spans,
                    &mut lines,
                    &mut link_spans,
                    &mut list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    &mut in_definition_title,
                    &mut blockquote_depth,
                    &mut in_code,
                    &mut code_lang,
                    &mut code_buf,
                    &mut inline,
                    &mut blockquote_colors,
                    &mut in_heading,
                    &mut table,
                    &mut last_block,
                    &mut state,
                    &mut toc,
                );
                footnotes.start_definition(label.to_string(), def_src_line, snapshot);
            }
            MdEvent::End(TagEnd::FootnoteDefinition) => {
                if !spans.is_empty() {
                    flush_spans_in_context(
                        &mut lines,
                        &mut link_spans,
                        &mut spans,
                        blockquote_depth,
                        &list_stack,
                        &mut item_stack,
                        &mut definition_lists,
                        bullet_symbols,
                        render_width,
                        theme_colors,
                        &blockquote_colors,
                    );
                }
                let captured_lines = std::mem::take(&mut lines);
                let captured_link_spans = std::mem::take(&mut link_spans);
                let snapshot = footnotes.finish_definition(captured_lines, captured_link_spans);
                snapshot.restore_into(
                    &mut spans,
                    &mut lines,
                    &mut link_spans,
                    &mut list_stack,
                    &mut item_stack,
                    &mut definition_lists,
                    &mut in_definition_title,
                    &mut blockquote_depth,
                    &mut in_code,
                    &mut code_lang,
                    &mut code_buf,
                    &mut inline,
                    &mut blockquote_colors,
                    &mut in_heading,
                    &mut table,
                    &mut last_block,
                    &mut state,
                    &mut toc,
                );
            }
            _ => {}
        }
        if wraps && lines.len() > before {
            state.mark_wrapped(before, lines.len(), &lines);
        } else {
            state.mark_all_new(lines.len());
        }
        if soft_break_flushed {
            state.soft_continuation = true;
        }
        prev_event_end = range.end;
    }

    if let Some(source_line) = leading_br_html_block
        .as_ref()
        .and_then(|block| block.pending_source_line)
    {
        state.current_src_line = source_line;
    }
    if !spans.is_empty() {
        emit_linked_line(&mut lines, &mut link_spans, spans);
        state.mark_all_new(lines.len());
    }
    footnotes.flush(
        &mut lines,
        &mut link_spans,
        &mut state,
        theme_colors,
        render_width,
    );
    for _ in 0..5 {
        lines.push(Line::from(""));
    }
    state.mark_all_new(lines.len());
    ParseResult {
        lines,
        toc: normalize_toc(toc),
        link_spans,
        link_urls,
        line_number_map: state.line_number_map,
        source_line_map: state.source_line_map,
        paragraph_map: state.paragraph_map,
        code_blocks,
    }
}

pub(super) fn is_empty_line(line: &Line) -> bool {
    line.spans.is_empty() || (line.spans.len() == 1 && line.spans[0].content.is_empty())
}

pub(super) struct LineMapState {
    pub(super) line_number_map: Vec<usize>,
    pub(super) source_line_map: Vec<usize>,
    pub(super) paragraph_map: Vec<usize>,
    pub(super) logical: usize,
    paragraph: usize,
    soft_continuation: bool,
    pub(super) current_src_line: usize,
}

impl LineMapState {
    pub(super) fn new() -> Self {
        Self {
            line_number_map: Vec::new(),
            source_line_map: Vec::new(),
            paragraph_map: Vec::new(),
            logical: 0,
            paragraph: 0,
            soft_continuation: false,
            current_src_line: 1,
        }
    }

    fn push(&mut self, is_new: bool) {
        let continues_paragraph = std::mem::take(&mut self.soft_continuation);
        if is_new {
            self.logical += 1;
            if !continues_paragraph {
                self.paragraph += 1;
            }
        }
        self.line_number_map.push(self.logical);
        self.source_line_map.push(self.current_src_line);
        self.paragraph_map.push(self.paragraph);
    }

    pub(super) fn mark_all_new(&mut self, to: usize) {
        while self.line_number_map.len() < to {
            self.push(true);
        }
    }

    fn mark_line(&mut self, to: usize) {
        let from = self.line_number_map.len();
        for row in from..to {
            self.push(row == from);
        }
    }

    fn mark_wrapped(&mut self, from: usize, to: usize, lines: &[Line<'_>]) {
        let start = self.line_number_map.len();
        for (i, line) in lines.iter().enumerate().take(to).skip(start) {
            let is_new = i == from
                || is_empty_line(line)
                || line.spans.iter().any(|s| {
                    let c = s.content.as_ref();
                    c.starts_with('┌')
                        || c.starts_with('└')
                        || c.starts_with('╔')
                        || c.starts_with('╚')
                        || (c.starts_with('│')
                            && c.ends_with('│')
                            && c.chars().any(|ch| ch.is_ascii_digit()))
                        || c == CODE_BLOCK_GUTTER
                });
            self.push(is_new);
        }
    }

    fn mark_table_lines(&mut self, to: usize, lines: &[Line<'_>]) {
        let mut prev_border = true;
        let start = self.line_number_map.len();
        for line in lines.iter().take(to).skip(start) {
            let border = line.spans.iter().any(|s| {
                let c = s.content.as_ref();
                c.starts_with('┌') || c.starts_with('├') || c.starts_with('╞') || c.starts_with('└')
            });
            self.push(border || is_empty_line(line) || prev_border);
            prev_border = border;
        }
    }

    fn truncate(&mut self, to: usize) {
        self.line_number_map.truncate(to);
        self.source_line_map.truncate(to);
        self.paragraph_map.truncate(to);
    }
}

fn compute_line_starts(s: &str) -> Vec<usize> {
    let mut starts = Vec::with_capacity(s.len() / 32 + 1);
    starts.push(0);
    starts.extend(s.match_indices('\n').map(|(i, _)| i + 1));
    starts
}

fn byte_to_line(line_starts: &[usize], offset: usize) -> usize {
    line_starts.partition_point(|&s| s <= offset).max(1)
}
