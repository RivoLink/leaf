use std::borrow::Cow;

use pulldown_cmark::{Event, Parser};
use ratatui::{style::Style, text::Span};

use super::links::{register_link, LinkId, LinkedSpan};
use super::spans::{
    handle_html_tag_event, html_tag_name, inline_text_style, HtmlBufferKind, HtmlTagOutcome,
    InlineStyleState,
};
use super::width::{display_width, expand_tabs};
use crate::theme::MarkdownTheme;

const COMMENT_START: &str = "<!--";
const COMMENT_END: &str = "-->";

pub(super) fn starts_with_pre(block: &str) -> bool {
    let bytes = block.as_bytes();
    bytes
        .get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case(b"<pre"))
        && bytes
            .get(4)
            .is_none_or(|byte| byte.is_ascii_whitespace() || *byte == b'>')
}

#[derive(Default)]
pub(super) struct PreBlock {
    raw: String,
    pieces: Vec<(usize, usize)>,
}

pub(super) struct PreLine {
    pub(super) source_line: usize,
    pub(super) spans: Vec<LinkedSpan>,
    width: usize,
}

impl PreLine {
    fn new(source_line: usize) -> Self {
        Self {
            source_line,
            spans: Vec::new(),
            width: 0,
        }
    }

    fn push(&mut self, text: &str, style: Style, link_id: Option<LinkId>) {
        if text.is_empty() {
            return;
        }
        let text = expand_tabs(text, self.width);
        self.width += display_width(&text);
        match self.spans.last_mut() {
            Some(last) if last.span.style == style && last.link_id == link_id => {
                last.span.content.to_mut().push_str(&text);
            }
            _ => self
                .spans
                .push(LinkedSpan::new(Span::styled(text, style), link_id)),
        }
    }
}

impl PreBlock {
    pub(super) fn push(&mut self, text: &str, source_line: usize) {
        self.pieces.push((self.raw.len(), source_line));
        self.raw.push_str(text);
    }

    fn source_line(&self, offset: usize) -> usize {
        let next = self.pieces.partition_point(|(start, _)| *start <= offset);
        next.checked_sub(1).map_or(1, |idx| self.pieces[idx].1)
    }

    pub(super) fn render(
        &self,
        theme: &MarkdownTheme,
        link_urls: &mut Vec<String>,
    ) -> Vec<PreLine> {
        let opening_source_line = self.source_line(0);
        let mut offset = pre_content_offset(&self.raw);
        let mut lines = vec![PreLine::new(self.source_line(offset))];
        let mut inline = InlineStyleState::default();
        let mut mark_depth = 0u8;
        let mut has_content = false;
        let mut inside_pre = true;
        let mut pre_has_content = false;
        let mut trailing_line_break = false;
        let last_comment_end = self.raw.rfind(COMMENT_END).unwrap_or(0);

        while offset < self.raw.len() {
            let rest = &self.raw[offset..];
            let source_line = self.source_line(offset);
            let style = if mark_depth > 0 {
                Style::default().fg(theme.mark_fg).bg(theme.mark_bg)
            } else {
                inline_text_style(theme, 0, inline, false)
            };

            if rest.starts_with('\n') {
                offset += 1;
                lines.push(PreLine::new(self.source_line(offset)));
                has_content = true;
                pre_has_content |= inside_pre;
                trailing_line_break = true;
                continue;
            }
            if offset < last_comment_end {
                if let Some(len) = comment_len(rest) {
                    offset += len;
                    continue;
                }
            }
            if source_line != opening_source_line
                && lines.last().is_none_or(|line| line.spans.is_empty())
            {
                if let Some(indent_len) = pre_tag_after_indent(rest) {
                    offset += indent_len;
                    continue;
                }
            }
            if let Some(len) = tag_len(rest) {
                let tag = &rest[..len];
                offset += len;
                match handle_html_tag_event(tag, &mut inline, &mut []) {
                    HtmlTagOutcome::Consumed => {}
                    HtmlTagOutcome::OpenStyleBuffer(HtmlBufferKind::Mark) => {
                        mark_depth = mark_depth.saturating_add(1);
                    }
                    HtmlTagOutcome::CloseStyleBuffer(HtmlBufferKind::Mark) => {
                        mark_depth = mark_depth.saturating_sub(1);
                    }
                    HtmlTagOutcome::OpenStyleBuffer(HtmlBufferKind::Code)
                    | HtmlTagOutcome::CloseStyleBuffer(HtmlBufferKind::Code) => {}
                    HtmlTagOutcome::HardBreak => {
                        prepare_line_after_pre(
                            &mut lines,
                            source_line,
                            inside_pre,
                            &mut pre_has_content,
                        );
                        lines.push(PreLine::new(source_line));
                        has_content = true;
                        pre_has_content |= inside_pre;
                        trailing_line_break = false;
                    }
                    HtmlTagOutcome::OpenLink(url) => {
                        inline.open_html_link(register_link(link_urls, &url));
                    }
                    HtmlTagOutcome::CloseLink => inline.close_html_link(),
                    HtmlTagOutcome::NotRecognized => match html_tag_name(tag) {
                        Some((name, is_open)) if name.eq_ignore_ascii_case("pre") => {
                            if is_open {
                                if !inside_pre {
                                    inside_pre = true;
                                    pre_has_content = false;
                                }
                                if lines.last().is_some_and(|line| !line.spans.is_empty()) {
                                    lines.push(PreLine::new(source_line));
                                    trailing_line_break = true;
                                }
                            } else {
                                if !pre_has_content {
                                    lines.clear();
                                } else if trailing_line_break
                                    && self.raw[offset..].trim().is_empty()
                                {
                                    lines
                                        .pop()
                                        .expect("a trailing line break leaves an empty line");
                                    trailing_line_break = false;
                                }
                                inside_pre = false;
                            }
                        }
                        Some((name, _)) if is_unstyled_tag(name) => {}
                        _ => {
                            prepare_line_after_pre(
                                &mut lines,
                                source_line,
                                inside_pre,
                                &mut pre_has_content,
                            );
                            push_multiline(&mut lines, tag, source_line, style, inline.link_id);
                            has_content = true;
                            pre_has_content |= inside_pre;
                            trailing_line_break = tag.ends_with('\n');
                        }
                    },
                }
                continue;
            }

            let first = usize::from(rest.starts_with('<'));
            let len = rest[first..]
                .find(['<', '\n'])
                .map_or(rest.len(), |end| first + end);
            let text = decode_entities(&rest[..len]);
            if !text.is_empty() {
                prepare_line_after_pre(&mut lines, source_line, inside_pre, &mut pre_has_content);
                has_content = true;
                pre_has_content |= inside_pre;
                trailing_line_break = text.ends_with('\n');
            }
            push_multiline(&mut lines, &text, source_line, style, inline.link_id);
            offset += len;
        }

        if trailing_line_break {
            lines
                .pop()
                .expect("a trailing line break leaves an empty line");
        }
        if has_content {
            lines
        } else {
            Vec::new()
        }
    }
}

fn leading_indent_len(text: &str) -> usize {
    text.bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count()
}

fn pre_content_offset(raw: &str) -> usize {
    let indent_len = leading_indent_len(raw);
    let after_indent = &raw[indent_len..];
    let opening_tag_len = tag_len(after_indent)
        .filter(|&len| {
            html_tag_name(&after_indent[..len])
                .is_some_and(|(name, is_open)| is_open && name.eq_ignore_ascii_case("pre"))
        })
        .map_or(0, |len| indent_len + len);
    let content = &raw[opening_tag_len..];
    opening_tag_len
        + if content.starts_with("\r\n") {
            2
        } else {
            usize::from(content.starts_with('\n'))
        }
}

fn pre_tag_after_indent(text: &str) -> Option<usize> {
    let indent_len = leading_indent_len(text);
    let rest = &text[indent_len..];
    let len = tag_len(rest)?;
    let (name, _) = html_tag_name(&rest[..len])?;
    (indent_len > 0 && name.eq_ignore_ascii_case("pre")).then_some(indent_len)
}

fn last_line(lines: &mut [PreLine]) -> &mut PreLine {
    lines.last_mut().expect("rendering starts with one line")
}

fn prepare_line_after_pre(
    lines: &mut Vec<PreLine>,
    source_line: usize,
    inside_pre: bool,
    pre_has_content: &mut bool,
) {
    if !inside_pre && *pre_has_content {
        if lines.last().is_some_and(|line| !line.spans.is_empty()) {
            lines.push(PreLine::new(source_line));
        }
        *pre_has_content = false;
    }
    if lines.is_empty() {
        lines.push(PreLine::new(source_line));
    }
}

fn push_multiline(
    lines: &mut Vec<PreLine>,
    text: &str,
    source_line: usize,
    style: Style,
    link_id: Option<LinkId>,
) {
    for (idx, part) in text.split('\n').enumerate() {
        if idx > 0 {
            lines.push(PreLine::new(source_line));
        }
        last_line(lines).push(part, style, link_id);
    }
}

fn is_unstyled_tag(name: &str) -> bool {
    ["span", "font", "kbd", "samp", "tt", "var"]
        .iter()
        .any(|tag| name.eq_ignore_ascii_case(tag))
}

fn comment_len(text: &str) -> Option<usize> {
    let body = text.strip_prefix(COMMENT_START)?;
    let end = body.find(COMMENT_END)?;
    Some(COMMENT_START.len() + end + COMMENT_END.len())
}

fn tag_len(text: &str) -> Option<usize> {
    let body = text.strip_prefix('<')?;
    let name = body.strip_prefix('/').unwrap_or(body);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut quote = None;
    for (idx, c) in text.char_indices().skip(1) {
        match (quote, c) {
            (Some(open), _) => {
                if c == open {
                    quote = None;
                }
            }
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(idx + 1),
            (None, '<') => return None,
            (None, _) => {}
        }
    }
    None
}

pub(super) fn html_attribute(tag: &str, name: &str) -> Option<String> {
    let name_end = tag.find(|c: char| c.is_whitespace() || c == '>')?;
    let mut rest = &tag[name_end..];
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() || rest.starts_with('>') {
            return None;
        }
        let key_end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'))
            .unwrap_or(rest.len());
        let key = &rest[..key_end];
        rest = rest[key_end..].trim_start();

        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            (value, rest) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => after[1..].split_once(quote)?,
                _ => after.split_at(
                    after
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .unwrap_or(after.len()),
                ),
            };
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(decode_entities(value).trim().to_string());
        }
    }
}

fn decode_entities(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        decoded.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(len) = entity_len(rest) else {
            decoded.push('&');
            rest = &rest[1..];
            continue;
        };
        for event in Parser::new(&rest[..len]) {
            if let Event::Text(text) = event {
                decoded.push_str(&text);
            }
        }
        rest = &rest[len..];
    }
    decoded.push_str(rest);
    Cow::Owned(decoded)
}

fn entity_len(text: &str) -> Option<usize> {
    let body = text.strip_prefix('&')?;
    let end = body.find(|c: char| !c.is_ascii_alphanumeric() && c != '#')?;
    (end > 0 && body[end..].starts_with(';')).then_some(end + 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_blocks_are_recognized_by_exact_tag_name() {
        for block in [
            "<pre>",
            "<PRE>\nx",
            "<pre class=\"a\">",
            "<pre\n id=x>",
            "<pre",
        ] {
            assert!(starts_with_pre(block), "{block:?}");
        }
        for block in ["<prefix>", "<pre-wrap>", "<p>", "</pre>", "pre", "", "<é"] {
            assert!(!starts_with_pre(block), "{block:?}");
        }
    }

    #[test]
    fn tags_end_at_the_first_unquoted_bracket() {
        assert_eq!(tag_len("<b>x"), Some(3));
        assert_eq!(tag_len("</b>x"), Some(4));
        assert_eq!(tag_len("<a title=\"1 > 2\">x"), Some(17));
        assert_eq!(tag_len("<a title='\"'>x"), Some(13));
        for text in [
            "< b>",
            "<3",
            "<",
            "</",
            "<b",
            "<b <i>",
            "<a title=\">",
            "x<b>",
        ] {
            assert_eq!(tag_len(text), None, "{text:?}");
        }
    }

    #[test]
    fn attributes_accept_every_html_quoting_style() {
        for tag in [
            "<a href=\"https://x.test/\">",
            "<a href='https://x.test/'>",
            "<a href=https://x.test/>",
            "<A HREF = \" https://x.test/ \" >",
            "<a\n  class=\"href\"\n  href=\"https://x.test/\"\n>",
            "<a download href=\"https://x.test/\" />",
            "<a data-href=\"no\" title='href=\"no\"' href=\"https://x.test/\">",
        ] {
            assert_eq!(
                html_attribute(tag, "href").as_deref(),
                Some("https://x.test/"),
                "{tag:?}"
            );
        }
        for tag in [
            "<a>",
            "<a name=\"x\">",
            "<a title='href=x'>",
            "<a href=\"x>",
            "<a =",
        ] {
            assert_eq!(html_attribute(tag, "href"), None, "{tag:?}");
        }
        assert_eq!(html_attribute("<a href>", "href").as_deref(), Some(""));
        assert_eq!(
            html_attribute("<a href=\"/?a=1&amp;b=2&c=3\">", "href").as_deref(),
            Some("/?a=1&b=2&c=3")
        );
    }

    #[test]
    fn entities_are_decoded_once_and_unknown_ones_are_kept() {
        for (text, expected) in [
            ("a &lt;b&gt; &amp; c", "a <b> & c"),
            ("&#x2192;&rarr;&#8594;", "→→→"),
            ("[&#32;][&nbsp;]", "[ ][\u{a0}]"),
            ("&amp;lt;", "&lt;"),
            ("&bogus; &amp &; & &", "&bogus; &amp &; & &"),
            ("*a* _b_ `c` &#42;", "*a* _b_ `c` *"),
            ("é&amp;é", "é&é"),
        ] {
            assert_eq!(decode_entities(text), expected, "{text:?}");
        }
        assert!(matches!(decode_entities("plain"), Cow::Borrowed(_)));
    }
}
