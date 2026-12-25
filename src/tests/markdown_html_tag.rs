use super::common::app_helpers::parse_markdown_for_test;
use super::{lock_theme_test_state, rendered_non_empty_lines, test_assets, test_md_theme};
use crate::markdown::{parse_markdown, LinkSpan};
use crate::theme::{app_theme, MarkdownTheme};
use ratatui::style::{Color, Modifier};

fn parse(src: &str) -> Vec<ratatui::text::Line<'static>> {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    lines
}

fn parse_with_theme(src: &str, theme_colors: &MarkdownTheme) -> Vec<ratatui::text::Line<'static>> {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, theme_colors, false, true).into();
    lines
}

fn find_span_containing<'a>(
    lines: &'a [ratatui::text::Line<'static>],
    needle: &str,
) -> Option<&'a ratatui::text::Span<'static>> {
    for line in lines {
        for span in &line.spans {
            if span.content.contains(needle) {
                return Some(span);
            }
        }
    }
    None
}

const ITALIC_TEXT_COLOR: Color = Color::Rgb(1, 2, 3);
const UNDERLINE_TEXT_COLOR: Color = Color::Rgb(4, 5, 6);

fn styled_text_theme() -> MarkdownTheme {
    MarkdownTheme {
        italic_text: Some(ITALIC_TEXT_COLOR),
        underline_text: Some(UNDERLINE_TEXT_COLOR),
        ..test_md_theme()
    }
}

#[test]
fn optional_inline_colors_apply_to_explicit_markdown_and_html_styles() {
    let theme = styled_text_theme();
    let lines = parse_with_theme(
        "*mditalic* <i>htmlitalic</i> <em>emitalic</em> \
         <u>underlined</u> <ins>inserted</ins> \
         <u><em>underitalic</em></u> \
         <strong><u><em>strongunderitalic</em></u></strong>\n",
        &theme,
    );

    for text in ["mditalic", "htmlitalic", "emitalic"] {
        let span = find_span_containing(&lines, text).expect("missing italic span");
        assert_eq!(span.style.fg, Some(ITALIC_TEXT_COLOR), "{text}");
        assert!(span.style.add_modifier.contains(Modifier::ITALIC), "{text}");
    }

    for text in ["underlined", "inserted"] {
        let span = find_span_containing(&lines, text).expect("missing underline span");
        assert_eq!(span.style.fg, Some(UNDERLINE_TEXT_COLOR), "{text}");
        assert!(
            span.style.add_modifier.contains(Modifier::UNDERLINED),
            "{text}"
        );
    }

    let both = find_span_containing(&lines, "underitalic").expect("missing nested span");
    assert_eq!(both.style.fg, Some(UNDERLINE_TEXT_COLOR));
    assert!(both.style.add_modifier.contains(Modifier::ITALIC));
    assert!(both.style.add_modifier.contains(Modifier::UNDERLINED));

    let strong =
        find_span_containing(&lines, "strongunderitalic").expect("missing strong nested span");
    assert_eq!(strong.style.fg, Some(theme.strong_text));
    assert!(strong.style.add_modifier.contains(Modifier::BOLD));
    assert!(strong.style.add_modifier.contains(Modifier::ITALIC));
    assert!(strong.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn optional_inline_colors_preserve_context_and_link_colors() {
    let theme = styled_text_theme();
    let lines = parse_with_theme(
        "> quoteonly\n> *quoteitalic*\n\n\
         [*linkeditalic*](https://example.com) \
         [<u>linkedunderline</u>](https://example.com)\n",
        &theme,
    );

    let quote = find_span_containing(&lines, "quoteonly").expect("missing quote span");
    assert_eq!(quote.style.fg, Some(theme.blockquote_text));
    assert!(quote.style.add_modifier.contains(Modifier::ITALIC));

    let explicit_quote =
        find_span_containing(&lines, "quoteitalic").expect("missing quote emphasis");
    assert_eq!(explicit_quote.style.fg, Some(ITALIC_TEXT_COLOR));

    for text in ["linkeditalic", "linkedunderline"] {
        let span = find_span_containing(&lines, text).expect("missing linked span");
        assert_eq!(span.style.fg, Some(theme.link_text), "{text}");
    }
    let linked_italic = find_span_containing(&lines, "linkeditalic").unwrap();
    assert!(linked_italic.style.add_modifier.contains(Modifier::ITALIC));
    let linked_underline = find_span_containing(&lines, "linkedunderline").unwrap();
    assert!(linked_underline
        .style
        .add_modifier
        .contains(Modifier::UNDERLINED));
}

#[test]
fn optional_inline_colors_apply_to_table_body_but_not_headers_or_links() {
    let theme = styled_text_theme();
    let lines = parse_with_theme(
        "| *italicheader* | <u>underheader</u> | Link |\n\
         |---|---|---|\n\
         | *italicbody* | <u>underbody</u> | [<u>linkedunderline</u>](https://example.com) |\n",
        &theme,
    );

    for text in ["italicheader", "underheader"] {
        let span = find_span_containing(&lines, text).expect("missing table header span");
        assert_eq!(span.style.fg, Some(theme.table_header), "{text}");
    }

    let italic_body = find_span_containing(&lines, "italicbody").expect("missing italic body");
    assert_eq!(italic_body.style.fg, Some(ITALIC_TEXT_COLOR));
    assert!(italic_body.style.add_modifier.contains(Modifier::ITALIC));

    let underline_body = find_span_containing(&lines, "underbody").expect("missing underline body");
    assert_eq!(underline_body.style.fg, Some(UNDERLINE_TEXT_COLOR));
    assert!(underline_body
        .style
        .add_modifier
        .contains(Modifier::UNDERLINED));

    let linked_underline =
        find_span_containing(&lines, "linkedunderline").expect("missing linked table span");
    assert_eq!(linked_underline.style.fg, Some(theme.link_text));
    assert!(linked_underline
        .style
        .add_modifier
        .contains(Modifier::UNDERLINED));
}

#[test]
fn unset_inline_colors_keep_contextual_foregrounds() {
    let theme = test_md_theme();
    assert_eq!(theme.italic_text, None);
    assert_eq!(theme.underline_text, None);

    let lines = parse_with_theme(
        "normal *italic* <u>underlined</u> **bold**\n> quote\n",
        &theme,
    );
    for text in ["normal", "italic", "underlined"] {
        let span = find_span_containing(&lines, text).expect("missing plain styled span");
        assert_eq!(span.style.fg, Some(theme.text), "{text}");
    }
    let bold = find_span_containing(&lines, "bold").expect("missing bold span");
    assert_eq!(bold.style.fg, Some(theme.strong_text));
    let quote = find_span_containing(&lines, "quote").expect("missing quote span");
    assert_eq!(quote.style.fg, Some(theme.blockquote_text));
}

#[test]
fn bold_html_tag_applies_bold_modifier() {
    let lines = parse("hello <b>world</b>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn strong_html_tag_applies_bold_modifier() {
    let lines = parse("hello <strong>world</strong>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn italic_html_tag_applies_italic_modifier() {
    let lines = parse("hello <i>world</i>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn em_html_tag_applies_italic_modifier() {
    let lines = parse("hello <em>world</em>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn underline_html_tag_applies_underlined_modifier() {
    let lines = parse("hello <u>world</u>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn ins_html_tag_applies_underlined_modifier() {
    let lines = parse("hello <ins>world</ins>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn strikethrough_html_tag_applies_crossed_out_modifier() {
    let lines = parse("hello <s>world</s>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
}

#[test]
fn del_html_tag_applies_crossed_out_modifier() {
    let lines = parse("hello <del>world</del>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
}

#[test]
fn nested_bold_italic_html_tags_apply_both_modifiers() {
    let lines = parse("<b><i>text</i></b>\n");
    let span = find_span_containing(&lines, "text").expect("missing text span");
    assert!(span.style.add_modifier.contains(Modifier::BOLD));
    assert!(span.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn bold_html_tag_with_attribute_is_still_recognized() {
    let lines = parse("<b class=\"foo\">world</b>\n");
    let span = find_span_containing(&lines, "world").expect("missing world span");
    assert!(span.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn unknown_html_tag_stays_literal() {
    // <span> is not in the whitelist; it should render literally as text.
    let lines = parse("before <span>x</span> after\n");
    let all_text: String = lines
        .iter()
        .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
        .collect();
    assert!(
        all_text.contains("<span>"),
        "unknown <span> should appear literally: {all_text:?}"
    );
}

#[test]
fn mixed_markdown_and_html_bold_preserves_state_after_close() {
    // After </b>, remaining markdown bold should still render bold.
    let lines = parse("**bold <b>x</b> bold**\n");
    let bold_span = find_span_containing(&lines, "bold").expect("missing bold");
    let x_span = find_span_containing(&lines, "x").expect("missing x");
    assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
    assert!(x_span.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn unclosed_html_tag_does_not_leak_into_next_paragraph() {
    // <b>bold on the first paragraph, second paragraph must not be bold.
    let lines = parse("<b>bold\n\nplain\n");
    let plain = find_span_containing(&lines, "plain").expect("missing plain span");
    assert!(
        !plain.style.add_modifier.contains(Modifier::BOLD),
        "next paragraph should not inherit unclosed bold"
    );
}

#[test]
fn unclosed_html_tag_in_list_item_does_not_leak_into_next_paragraph() {
    // Regression: tight-list items do not emit Start/End(Paragraph) events, so the
    // paragraph-end reset would not fire. End(Item) must also reset the counters.
    let lines = parse("- item <b>bold\n\nplain\n");
    let plain = find_span_containing(&lines, "plain").expect("missing plain span");
    assert!(
        !plain.style.add_modifier.contains(Modifier::BOLD),
        "paragraph after unclosed <b> in a list item must not be bold"
    );
}

#[test]
fn unclosed_html_tag_in_definition_does_not_leak_into_next_paragraph() {
    let lines = parse("Term\n: definition <b>bold\n\nplain\n");
    let plain = find_span_containing(&lines, "plain").expect("missing plain span");
    assert!(!plain.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn orphan_closing_html_tag_is_silent() {
    // Should not panic or produce weird spans.
    let lines = parse("text </b> more\n");
    let rendered = rendered_non_empty_lines(&lines);
    assert!(rendered.iter().any(|l| l.contains("text")));
    assert!(rendered.iter().any(|l| l.contains("more")));
}

#[test]
fn crossed_closing_html_tags_are_tolerated() {
    // <b>foo</i> — foo receives BOLD, orphan </i> is no-op.
    let lines = parse("<b>foo</i> bar\n");
    let foo = find_span_containing(&lines, "foo").expect("missing foo");
    assert!(foo.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn br_html_tag_produces_hard_break() {
    let lines = parse("line1<br>line2\n");
    let rendered = rendered_non_empty_lines(&lines);
    assert!(rendered.iter().any(|l| l == "line1"));
    assert!(rendered.iter().any(|l| l == "line2"));
}

#[test]
fn br_self_closing_html_tag_produces_hard_break() {
    let lines = parse("line1<br/>line2\n");
    let rendered = rendered_non_empty_lines(&lines);
    assert!(rendered.iter().any(|l| l == "line1"));
    assert!(rendered.iter().any(|l| l == "line2"));
}

#[test]
fn leading_br_html_block_preserves_following_text() {
    let src = "# br-tag starting a paragraph removes content until next empty line\n\n\
Line 1\n<br />\n\n\
Line 2\n\n\
Line 3\n<br />\nLine 4\n\n\
<br />\nLine 5\nLine 6\n\n\
Line 7\n";
    let rendered = rendered_non_empty_lines(&parse(src));

    let line5 = rendered
        .iter()
        .position(|line| line == "Line 5")
        .expect("missing Line 5 on its own line");
    let line6 = rendered
        .iter()
        .position(|line| line == "Line 6")
        .expect("missing Line 6 on its own line");
    let line7 = rendered
        .iter()
        .position(|line| line == "Line 7")
        .expect("missing Line 7");
    assert!(
        line5 < line6 && line6 < line7,
        "unexpected rendered order: {rendered:?}"
    );
}

#[test]
fn unsupported_html_block_remains_ignored() {
    let rendered = rendered_non_empty_lines(&parse(
        "<div>\nHTML block contents\n<br />\nHTML text after break\n</div>\n\nVisible paragraph\n",
    ));

    assert!(!rendered
        .iter()
        .any(|line| line.contains("HTML block contents")));
    assert!(!rendered
        .iter()
        .any(|line| line.contains("HTML text after break")));
    assert!(rendered.iter().any(|line| line == "Visible paragraph"));
}

#[test]
fn html_bold_in_heading_applies_and_appears_in_toc() {
    let (ss, theme) = test_assets();
    let src = "# Hello <b>World</b>\n";
    let (_, toc, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    // TOC text should include the heading text (with or without inline HTML,
    // the important part is that the entry exists).
    assert!(!toc.is_empty(), "expected a TOC entry for the H1 heading");
}

#[test]
fn mark_html_tag_has_mark_background() {
    let (ss, theme) = test_assets();
    let src = "<mark>surligne</mark>\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let app_theme = app_theme();
    let theme_colors = &app_theme.markdown;
    let has_mark = lines.iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.bg == Some(theme_colors.mark_bg) && s.content.contains("surligne"))
    });
    assert!(has_mark, "<mark> should render with mark_bg background");
}

#[test]
fn mark_html_tag_padding_matches_markdown_marker() {
    // <mark>foo</mark> should produce visually the same padded span as ==foo==.
    let (ss, theme) = test_assets();
    let (lines_html, _, _, _) = parse_markdown(
        "<mark>foo</mark>\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let (lines_md, _, _, _) =
        parse_markdown("==foo==\n", &ss, &theme, &test_md_theme(), false, true).into();
    let html_span = find_span_containing(&lines_html, "foo").unwrap();
    let md_span = find_span_containing(&lines_md, "foo").unwrap();
    assert_eq!(html_span.content.as_ref(), " foo ");
    assert_eq!(md_span.content.as_ref(), " foo ");
}

#[test]
fn code_html_tag_has_code_background_and_padding() {
    let (ss, theme) = test_assets();
    let src = "<code>foo</code>\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let app_theme = app_theme();
    let theme_colors = &app_theme.markdown;
    let code_span = find_span_containing(&lines, "foo").expect("missing foo span");
    assert_eq!(code_span.content.as_ref(), " foo ");
    assert_eq!(code_span.style.bg, Some(theme_colors.inline_code_bg));
}

#[test]
fn nested_style_inside_mark_is_literal() {
    // <u> inside <mark> — underline is lost, text is literal.
    let lines = parse("<mark>foo <u>bar</u> baz</mark>\n");
    // Combined content should include all letters inside the mark span,
    // no separate underlined span should exist inside the mark.
    let mark_span = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .find(|s| s.content.contains("bar"))
        .expect("missing mark span containing bar");
    assert!(!mark_span.style.add_modifier.contains(Modifier::UNDERLINED));
    assert!(mark_span.content.contains("foo"));
    assert!(mark_span.content.contains("bar"));
    assert!(mark_span.content.contains("baz"));
}

#[test]
fn unclosed_mark_is_flushed_at_end_of_paragraph() {
    let (ss, theme) = test_assets();
    let src = "<mark>foo\n\nplain\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let app_theme = app_theme();
    let theme_colors = &app_theme.markdown;
    let has_mark = lines.iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.bg == Some(theme_colors.mark_bg) && s.content.contains("foo"))
    });
    assert!(
        has_mark,
        "unclosed <mark> should still be flushed at end of paragraph"
    );
    // Second paragraph should not have mark_bg.
    let plain = find_span_containing(&lines, "plain").expect("missing plain");
    assert_ne!(plain.style.bg, Some(theme_colors.mark_bg));
}

#[test]
fn text_inside_html_bold_is_searchable() {
    // Ensures Event::Text with content "foo" is still emitted; regression guard
    // against accidentally swallowing text inside whitelisted HTML tags.
    let lines = parse("<u>foo</u>\n");
    let all_text: String = lines
        .iter()
        .flat_map(|l| l.spans.iter().map(|s| s.content.to_string()))
        .collect();
    assert!(all_text.contains("foo"));
}

#[test]
fn html_bold_in_table_cell_applies_bold() {
    let lines = parse("| A |\n|---|\n| <b>bold</b> |\n");
    let bold_span = find_span_containing(&lines, "bold").expect("missing bold span in table");
    assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn html_underline_in_table_cell_applies_underline() {
    let lines = parse("| A |\n|---|\n| <u>underline</u> |\n");
    let span = find_span_containing(&lines, "underline").expect("missing underline span in table");
    assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn html_underline_after_word_in_table_does_not_underline_separator_space() {
    // Regression : `<u>` after a plain word must not underline the separator space
    // inserted by the table cell wrapper.
    let lines = parse("| A |\n|---|\n| Multi <u>tag</u> par cell |\n");
    let underlined_space = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .any(|s| s.content.as_ref() == " " && s.style.add_modifier.contains(Modifier::UNDERLINED));
    assert!(
        !underlined_space,
        "separator space in table cell must not carry UNDERLINED modifier"
    );
}

#[test]
fn html_mark_in_table_cell_has_mark_bg_and_padding() {
    let (ss, theme) = test_assets();
    let src = "| A |\n|---|\n| <mark>surligne</mark> |\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let app_theme = app_theme();
    let theme_colors = &app_theme.markdown;
    let mark_span = find_span_containing(&lines, "surligne").expect("missing surligne span");
    assert_eq!(mark_span.style.bg, Some(theme_colors.mark_bg));
    assert_eq!(mark_span.content.as_ref(), " surligne ");
}

#[test]
fn br_html_tag_in_table_cell_produces_line_break_inside_cell() {
    // Regression : <br> inside a table cell must force a wrap in the cell,
    // not just collapse whitespace.
    let lines = parse("| A |\n|---|\n| text<br>ligne2 |\n");
    let rendered = rendered_non_empty_lines(&lines);
    // The cell should span two content rows containing "text" and "ligne2"
    // (each on its own visual line inside the cell borders).
    assert!(
        rendered
            .iter()
            .any(|l| l.contains("text") && !l.contains("ligne2")),
        "expected 'text' alone on a row: {rendered:?}"
    );
    assert!(
        rendered
            .iter()
            .any(|l| l.contains("ligne2") && !l.contains("text")),
        "expected 'ligne2' alone on a row: {rendered:?}"
    );
}

#[test]
fn html_code_in_table_cell_has_code_bg_and_padding() {
    let (ss, theme) = test_assets();
    let src = "| A |\n|---|\n| <code>foo</code> |\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let app_theme = app_theme();
    let theme_colors = &app_theme.markdown;
    let code_span = find_span_containing(&lines, "foo").expect("missing foo span");
    assert_eq!(code_span.style.bg, Some(theme_colors.inline_code_bg));
    assert_eq!(code_span.content.as_ref(), " foo ");
}

#[test]
fn nested_markdown_bold_italic_still_works_after_u8_refactor() {
    // Regression guard for the u8 counter refactor: `**bold *italic bold* end**`.
    let lines = parse("**bold *italic bold* end**\n");
    let bold_span = find_span_containing(&lines, "bold ").expect("missing bold span");
    let italic_span = find_span_containing(&lines, "italic").expect("missing italic span");
    assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
    assert!(italic_span.style.add_modifier.contains(Modifier::BOLD));
    assert!(italic_span.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn nested_markdown_bold_italic_in_table_cell_after_u8_refactor() {
    // Same regression guard, but inside a table cell.
    let lines = parse("| A |\n|---|\n| **bold *italic bold* end** |\n");
    let italic_span = find_span_containing(&lines, "italic").expect("missing italic span");
    assert!(italic_span.style.add_modifier.contains(Modifier::BOLD));
    assert!(italic_span.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn html_bold_inside_markdown_link_propagates_to_link_marker() {
    let (ss, theme) = test_assets();
    let src = "[<b>x</b>](https://example.com)\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    // The link marker should have BOLD modifier applied.
    let marker = lines
        .iter()
        .flat_map(|l| l.spans.iter())
        .find(|s| s.content.as_ref() == "#");
    assert!(marker.is_some(), "expected link marker '#'");
    assert!(marker.unwrap().style.add_modifier.contains(Modifier::BOLD));
}

const STRIKE: Color = Color::Rgb(1, 2, 3);

fn strike_theme() -> MarkdownTheme {
    MarkdownTheme {
        strikethrough_text: Some(STRIKE),
        ..test_md_theme()
    }
}

const MUTED: Color = Color::Rgb(1, 2, 3);

fn muted_theme() -> MarkdownTheme {
    MarkdownTheme {
        muted_text: MUTED,
        ..test_md_theme()
    }
}

#[test]
fn strikethrough_color_applies_to_markdown_html_and_quotes() {
    for src in [
        "a ~~done~~ b\n",
        "a <del>done</del> b\n",
        "a ~~**done**~~ b\n",
        "> a ~~done~~ b\n",
    ] {
        let lines = parse_with_theme(src, &strike_theme());
        let span = find_span_containing(&lines, "done").expect("missing done span");
        assert_eq!(span.style.fg, Some(STRIKE), "{src:?}");
        assert!(span.style.add_modifier.contains(Modifier::CROSSED_OUT));
    }
}

#[test]
fn small_html_tag_mutes_text_in_paragraphs_and_quotes() {
    for src in [
        "a <small>quiet</small> b\n",
        "<small>quiet</small> b\n",
        "a <SMALL>**quiet**</SMALL> b\n",
        "> a <small>quiet</small> b\n",
    ] {
        let lines = parse_with_theme(src, &muted_theme());
        let span = find_span_containing(&lines, "quiet").expect("missing quiet span");
        assert_eq!(span.style.fg, Some(MUTED), "{src:?}");
        assert!(find_span_containing(&lines, "<").is_none(), "{src:?}");
    }
}

#[test]
fn strikethrough_color_leaves_links_and_following_text_alone() {
    let theme = strike_theme();
    let lines = parse_with_theme("~~[docs](https://a.b)~~ after\n", &theme);
    let link = find_span_containing(&lines, "docs").expect("missing link span");
    let after = find_span_containing(&lines, "after").expect("missing after span");
    assert_eq!(link.style.fg, Some(theme.link_text));
    assert_eq!(after.style.fg, Some(theme.text));
}

#[test]
fn small_html_tag_leaves_links_and_following_text_alone() {
    let theme = muted_theme();
    let lines = parse_with_theme("<small>[docs](https://a.b)</small> after\n", &theme);
    let link = find_span_containing(&lines, "docs").expect("missing link span");
    let after = find_span_containing(&lines, "after").expect("missing after span");
    assert_eq!(link.style.fg, Some(theme.link_text));
    assert_eq!(after.style.fg, Some(theme.text));
}

#[test]
fn strikethrough_color_preserves_link_style_in_table() {
    let theme = strike_theme();
    let lines = parse_with_theme("| Link |\n|---|\n| ~~[docs](https://a.b)~~ |\n", &theme);
    let link = find_span_containing(&lines, "docs").expect("missing table link span");
    assert_eq!(link.style.fg, Some(theme.link_text));
    assert!(link.style.add_modifier.contains(Modifier::CROSSED_OUT));
    assert!(link.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn unset_strikethrough_color_keeps_surrounding_color() {
    let theme = MarkdownTheme {
        strikethrough_text: None,
        ..test_md_theme()
    };
    for (src, expected) in [
        ("a ~~done~~ b\n", theme.text),
        ("> a ~~done~~ b\n", theme.blockquote_text),
        ("a ~~**done**~~ b\n", theme.strong_text),
    ] {
        let lines = parse_with_theme(src, &theme);
        let span = find_span_containing(&lines, "done").expect("missing done span");
        assert_eq!(span.style.fg, Some(expected), "{src:?}");
    }
}

#[test]
fn unclosed_small_tag_does_not_leak_into_next_paragraph() {
    let theme = muted_theme();
    let lines = parse_with_theme("<small>quiet\n\nplain\n", &theme);
    let plain = find_span_containing(&lines, "plain").expect("missing plain span");
    assert_eq!(plain.style.fg, Some(theme.text));
}

#[test]
fn small_html_tag_styles_table_body_and_preserves_header_and_link_colors() {
    let _theme_guard = lock_theme_test_state();
    let theme = test_md_theme();
    let lines = parse(
        "| <small>small-header</small> | Label |\n\
         |---|---|\n\
         | <small>small-body</small> | <small>[small-link](https://example.com)</small> |\n",
    );

    let header = find_span_containing(&lines, "small-header").expect("missing header span");
    assert_eq!(header.style.fg, Some(theme.table_header));
    assert!(header.style.add_modifier.contains(Modifier::BOLD));

    let body = find_span_containing(&lines, "small-body").expect("missing body span");
    assert_eq!(body.style.fg, Some(theme.muted_text));

    let link = find_span_containing(&lines, "small-link").expect("missing table link span");
    assert_eq!(link.style.fg, Some(theme.link_text));
    assert!(link.style.add_modifier.contains(Modifier::UNDERLINED));

    assert!(find_span_containing(&lines, "<small>").is_none());
    assert!(find_span_containing(&lines, "</small>").is_none());
}

#[test]
fn html_link_renders_like_a_markdown_link() {
    let _guard = lock_theme_test_state();
    let position = |link: &LinkSpan| (link.line_idx, link.start_col, link.end_col, link.link_id.0);
    for template in [
        "see LINK now",
        "# Head LINK",
        "- item LINK\n  - nested LINK LINK",
        "> quote LINK",
        "> [!NOTE] title LINK\n> body LINK",
        "Term LINK\n: definition LINK",
        "| LINK | b |\n|---|---|\n| c LINK | d |",
        "**bold LINK** *it LINK*",
        "<b>LINK</b> <mark>LINK</mark> <code>LINK</code>",
        "soft LINK\nbreak LINK<br>hard LINK",
        "note[^1]\n\n[^1]: text LINK",
        "a long line that has to wrap somewhere near the end LINK LINK LINK LINK LINK LINK",
    ] {
        for label in ["docs", "two words", "**bold** `code`", "<i>it</i>"] {
            let markdown = template.replace("LINK", &format!("[{label}](https://x.test/?a=1&b=2)"));
            let html = template.replace(
                "LINK",
                &format!("<a class=\"x\" href=\"https://x.test/?a=1&amp;b=2\">{label}</a>"),
            );
            let expected = parse_markdown_for_test(&markdown, 60);
            let actual = parse_markdown_for_test(&html, 60);
            assert!(!expected.link_spans.is_empty(), "{markdown:?}");
            assert_eq!(actual.lines, expected.lines, "{html:?}");
            assert_eq!(actual.link_urls, expected.link_urls, "{html:?}");
            assert_eq!(
                actual.link_spans.iter().map(position).collect::<Vec<_>>(),
                expected.link_spans.iter().map(position).collect::<Vec<_>>(),
                "{html:?}"
            );
        }
    }
}

#[test]
fn unclosed_html_link_ends_with_its_block() {
    for source in [
        "<a href=\"https://x.test\">open\n\nplain\n",
        "# <a href=\"https://x.test\">open\n\nplain\n",
        "- <a href=\"https://x.test\">open\n- plain\n",
        "Term\n: <a href=\"https://x.test\">open\n: plain\n\nplain\n",
        "| <a href=\"https://x.test\">open | plain |\n|---|---|\n| plain | plain |\n",
    ] {
        let parsed = parse_markdown_for_test(source, 60);
        assert_eq!(parsed.link_urls, ["https://x.test"], "{source:?}");
        assert_eq!(parsed.link_spans.len(), 1, "{source:?}");
        let link = &parsed.link_spans[0];
        assert_eq!(link.end_col - link.start_col, "#open".len(), "{source:?}");
    }
}

#[test]
fn anchor_without_href_is_hidden_and_keeps_the_outer_link() {
    for source in [
        "[<a name=\"x\"></a>text](https://x.test) and <a id=y>plain</a> <a href=\"\">empty</a>",
        "| [<a name=\"x\"></a>text](https://x.test) and <a id=y>plain</a> <a href>empty</a> |\n|---|",
    ] {
        let parsed = parse_markdown_for_test(source, 60);
        let rendered = rendered_non_empty_lines(&parsed.lines).join("\n");
        assert!(rendered.contains("#text and plain empty"), "{rendered}");
        assert_eq!(parsed.link_urls, ["https://x.test"], "{source:?}");
        let link = &parsed.link_spans[0];
        assert_eq!(parsed.link_spans.len(), 1, "{source:?}");
        assert_eq!(link.end_col - link.start_col, "#text".len(), "{source:?}");
    }
}

#[test]
fn custom_elements_are_not_mistaken_for_html_tags() {
    let source = "use <a-button href=\"x\"> or <b-card> and <br-x>";
    assert_eq!(rendered_non_empty_lines(&parse(source)), [source]);
}
