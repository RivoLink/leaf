use super::{rendered_non_empty_lines, test_assets, test_md_theme};
use crate::markdown::{
    parse_markdown, parse_markdown_with_width, parse_markdown_with_width_and_bullets,
};
use crate::markdown::{TASK_CHECKED, TASK_CHECKED_ALT, TASK_UNCHECKED};
use crate::*;

#[test]
fn loose_list_items_keep_their_markers() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "- first\n\n- second\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(rendered.iter().any(|line| line.contains("• first")));
    assert!(rendered.iter().any(|line| line.contains("• second")));
}

#[test]
fn ordered_lists_render_numeric_markers() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "3. third\n4. fourth\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(rendered.iter().any(|line| line.contains("3. third")));
    assert!(rendered.iter().any(|line| line.contains("4. fourth")));
}

#[test]
fn multiline_list_items_keep_marker_only_on_first_line() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "- first line\n  second line\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    let first = rendered
        .iter()
        .find(|line| line.contains("first line"))
        .unwrap();
    let second = rendered
        .iter()
        .find(|line| line.contains("second line"))
        .unwrap();

    assert!(first.contains("• first line"));
    assert!(!second.contains('•'));
    assert!(second.starts_with("  "));
}

#[test]
fn ordered_lists_preserve_non_default_start_numbers() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "7. seven\n8. eight\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(rendered.iter().any(|line| line.contains("7. seven")));
    assert!(rendered.iter().any(|line| line.contains("8. eight")));
}

#[test]
fn loose_list_items_render_expected_lines() {
    let (ss, theme) = test_assets();
    let src = "- first loose item\n\n- second loose item after a blank line\n\n- third loose item\n\n  continuation paragraph\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(
        rendered,
        vec![
            "• first loose item",
            "• second loose item after a blank line",
            "• third loose item",
            "  continuation paragraph",
        ]
    );
}

#[test]
fn ordered_loose_lists_render_expected_lines() {
    let (ss, theme) = test_assets();
    let src = "7. seventh item\n\n8. eighth item\n\n   continuation paragraph\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(
        rendered,
        vec![
            "7. seventh item",
            "8. eighth item",
            "   continuation paragraph",
        ]
    );
}

#[test]
fn ordered_lists_render_expected_lines() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "3. third item\n4. fourth item\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(rendered, vec!["3. third item", "4. fourth item"]);
}

#[test]
fn paragraph_and_following_list_have_no_blank_gap() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "Intro paragraph\n\n- first\n- second\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();
    let intro_idx = rendered
        .iter()
        .position(|line| line == "Intro paragraph")
        .unwrap();

    assert_eq!(rendered[intro_idx + 1], "• first");
}

#[test]
fn wrapped_list_items_align_continuation_under_text() {
    let (ss, theme) = test_assets();
    let src = "- First item with enough text to wrap when the terminal is narrow and show continuation alignment.\n8. Eighth item with enough text to wrap and keep numeric alignment readable.\n";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 36, &test_md_theme(), false, true, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(rendered.iter().any(|line| line.starts_with("• First item")));
    assert!(rendered
        .iter()
        .any(|line| line.starts_with("  ") && line.contains("terminal is narrow")));
    assert!(rendered
        .iter()
        .any(|line| line.starts_with("8. Eighth item")));
    assert!(rendered
        .iter()
        .any(|line| line.starts_with("   ") && !line.starts_with("8. ")));
}

#[test]
fn tight_nested_list_separates_parent_and_children() {
    let (ss, theme) = test_assets();
    let src = "- parent\n  - child 1\n  - child 2\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(rendered, vec!["• parent", "  ◦ child 1", "  ◦ child 2"]);
}

#[test]
fn tight_nested_list_three_levels_uses_correct_markers() {
    let (ss, theme) = test_assets();
    let src = "- level 1\n  - level 2\n    - level 3\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(rendered, vec!["• level 1", "  ◦ level 2", "    ▸ level 3"]);
}

#[test]
fn configured_bullet_symbols_follow_depth_and_repeat_the_last_symbol() {
    let (ss, theme) = test_assets();
    let source = "- level 1\n  - level 2\n    - level 3\n      - level 4\n        - level 5\n          - level 6\n";
    let bullet_symbols = ["-", "+", "*", "·", "o"]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let parsed = parse_markdown_with_width_and_bullets(
        source,
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        true,
        &bullet_symbols,
    );

    assert_eq!(
        rendered_non_empty_lines(&parsed.lines),
        vec![
            "- level 1",
            "  + level 2",
            "    * level 3",
            "      · level 4",
            "        o level 5",
            "          o level 6",
        ]
    );
}

#[test]
fn configured_bullet_spacing_and_wrapped_indentation_are_preserved() {
    let (ss, theme) = test_assets();
    let source =
        "- First item with enough words to wrap across lines and align continuation text.\n";
    let bullet_symbols = vec!["-".to_string()];
    let parsed = parse_markdown_with_width_and_bullets(
        source,
        &ss,
        &theme,
        26,
        &test_md_theme(),
        false,
        true,
        true,
        &bullet_symbols,
    );
    let rendered = rendered_non_empty_lines(&parsed.lines);

    assert!(rendered[0].starts_with("- First item"));
    assert!(rendered[1].starts_with("  "));
    assert!(!rendered[1].starts_with("-"));
}

#[test]
fn configured_bullets_do_not_change_ordered_or_task_markers() {
    let (ss, theme) = test_assets();
    let source = "- unordered\n\n1. ordered\n\n- [x] checked task\n";
    let bullet_symbols = vec!["~".to_string()];
    let parsed = parse_markdown_with_width_and_bullets(
        source,
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        true,
        &bullet_symbols,
    );
    let rendered = rendered_non_empty_lines(&parsed.lines);

    assert!(rendered.contains(&"~ unordered".to_string()));
    assert!(rendered.contains(&"1. ordered".to_string()));
    assert!(rendered.iter().any(|line| {
        line.contains("checked task")
            && (line.contains(TASK_CHECKED) || line.contains(TASK_CHECKED_ALT))
    }));
}

#[test]
fn tight_nested_list_unordered_parent_with_ordered_children() {
    let (ss, theme) = test_assets();
    let src = "- parent\n  1. first\n  2. second\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert_eq!(rendered, vec!["• parent", "  1. first", "  2. second"]);
}

#[test]
fn tight_nested_list_multiline_parent_with_softbreak() {
    let (ss, theme) = test_assets();
    let src = "- parent line one\n  parent line two\n  - child\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(rendered.iter().any(|line| line == "• parent line one"));
    assert!(rendered
        .iter()
        .any(|line| line.starts_with("  ") && line.contains("parent line two")));
    assert!(rendered.iter().any(|line| line == "  ◦ child"));
}

#[test]
fn wrapped_list_inline_code_keeps_left_padding_in_rendered_line() {
    let (ss, theme) = test_assets();
    let source = "- `leaf --theme ocean README.md` exercises wrapping inside a list item.\n";
    let (lines, _, _, _) =
        parse_markdown_with_width(source, &ss, &theme, 22, &test_md_theme(), false, true, true)
            .into();

    let target = lines
        .iter()
        .find(|line| line_plain_text(line).contains("leaf --theme"))
        .expect("expected wrapped inline-code line");

    assert!(
        target
            .spans
            .iter()
            .any(|span| span.style.bg.is_some() && span.content.starts_with(' ')),
        "expected a background-styled span with left padding"
    );
}

#[test]
fn task_markers_have_uniform_width() {
    assert_eq!(display_width(TASK_UNCHECKED), 2);
    assert_eq!(display_width(TASK_CHECKED_ALT), 2);
    assert_eq!(display_width(TASK_CHECKED), 2);
}

#[test]
fn code_block_inside_list_item_is_indented_and_has_no_blank_gap_before() {
    let (ss, theme) = test_assets();
    let md = "To put a code block within a list item, the code block needs\nto be indented *twice* -- 8 spaces or two tabs:\n\n*   A list item with a code block:\n\n        <code goes here>\n";
    let (lines, _, _, _) = parse_markdown(md, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    let item_idx = rendered
        .iter()
        .position(|line| line.contains("A list item with a code block:"))
        .expect("missing list item line");
    let header_idx = rendered
        .iter()
        .position(|line| line.contains("┌─ text"))
        .expect("missing code block header");
    let code_idx = rendered
        .iter()
        .position(|line| line.contains("<code goes here>"))
        .expect("missing code line");

    assert_eq!(
        header_idx,
        item_idx + 1,
        "expected no blank gap before code block"
    );
    assert!(rendered[header_idx].starts_with("  "));
    assert!(rendered[code_idx].starts_with("  "));
}

#[test]
fn code_block_after_continuation_line_in_tight_list_item_renders_below_it() {
    let (ss, theme) = test_assets();
    let md = "- one\n  two\n  ```\n  three\n  ```\n";
    let (lines, _, _, _) = parse_markdown(md, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    let one_idx = rendered
        .iter()
        .position(|line| line.contains("one"))
        .expect("missing first list line");
    let two_idx = rendered
        .iter()
        .position(|line| line.contains("two"))
        .expect("missing continuation line");
    let three_idx = rendered
        .iter()
        .position(|line| line.contains("three"))
        .expect("missing code line");

    assert!(
        one_idx < two_idx && two_idx < three_idx,
        "expected code block below continuation line, got one={one_idx}, two={two_idx}, three={three_idx}"
    );
    assert_eq!(
        two_idx,
        one_idx + 1,
        "expected continuation line directly after first line"
    );
}

#[test]
fn definition_lists_render_documented_forms_and_styles() {
    use ratatui::style::Modifier;

    let (ss, theme) = test_assets();
    let markdown_theme = test_md_theme();
    let source = "First Term\n: first definition\n: second definition with [link](https://example.test)\n\nSecond Term\n  : indented definition\n";
    let parsed =
        parse_markdown_with_width(source, &ss, &theme, 80, &markdown_theme, false, true, false);
    let rendered = rendered_non_empty_lines(&parsed.lines);

    assert_eq!(
        rendered,
        [
            "First Term",
            "• first definition",
            "• second definition with #link",
            "Second Term",
            "• indented definition",
        ]
    );

    let term = parsed
        .lines
        .iter()
        .find(|line| line_plain_text(line) == "First Term")
        .unwrap();
    let term_span = term
        .spans
        .iter()
        .find(|span| span.content == "First Term")
        .unwrap();
    assert_eq!(term_span.style.fg, Some(markdown_theme.alert_note));
    assert!(term_span.style.add_modifier.contains(Modifier::BOLD));

    let definition = parsed
        .lines
        .iter()
        .find(|line| line_plain_text(line) == "• first definition")
        .unwrap();
    assert_eq!(definition.spans[0].content, "• ");
    assert_eq!(
        definition.spans[0].style.fg,
        Some(markdown_theme.alert_note)
    );
    assert_eq!(definition.spans[1].content, "first definition");
    assert_eq!(definition.spans[1].style.fg, Some(markdown_theme.text));
    let linked_row = parsed
        .lines
        .iter()
        .position(|line| line_plain_text(line) == "• second definition with #link")
        .unwrap();
    assert!(parsed
        .link_spans
        .iter()
        .any(|link_span| link_span.line_idx == linked_row));
}

#[test]
fn definition_list_continuations_align_under_definition_text() {
    let (ss, theme) = test_assets();
    let source =
        "Term\n: first definition line with enough words to wrap across rows\n  continuation line\n";
    let parsed =
        parse_markdown_with_width(source, &ss, &theme, 26, &test_md_theme(), false, true, true);
    let rendered = rendered_non_empty_lines(&parsed.lines);
    let first = rendered
        .iter()
        .position(|line| line.starts_with("• first definition"))
        .unwrap();
    let continuation = rendered
        .iter()
        .find(|line| line.contains("continuation line"))
        .unwrap();

    assert!(continuation.starts_with("  "), "{rendered:?}");
    assert!(!continuation.contains('•'), "{rendered:?}");
    assert!(
        first
            < rendered
                .iter()
                .position(|line| line == continuation)
                .unwrap()
    );
    assert!(rendered[first + 1..]
        .iter()
        .take_while(|line| !line.contains("continuation line"))
        .all(|line| line.starts_with("  ") && !line.contains('•')));
}

#[test]
fn definition_list_bullets_follow_configuration_and_context() {
    let (ss, theme) = test_assets();
    let bullets = vec!["-".to_string(), "+".to_string()];
    let root = parse_markdown_with_width_and_bullets(
        "Term\n: definition\n",
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        false,
        &bullets,
    );
    assert_eq!(
        rendered_non_empty_lines(&root.lines),
        ["Term", "- definition"]
    );

    let nested = parse_markdown_with_width_and_bullets(
        "- Term\n  : definition\n",
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        false,
        &bullets,
    );
    assert_eq!(
        rendered_non_empty_lines(&nested.lines),
        ["- Term", "  + definition"]
    );

    let quoted = parse_markdown_with_width(
        "> Term\n> : definition\n",
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        false,
    );
    assert_eq!(
        rendered_non_empty_lines(&quoted.lines),
        ["▏ Term", "▏ • definition"]
    );

    let callout = parse_markdown_with_width(
        "> [!NOTE]\n>\n> Term\n> : definition\n",
        &ss,
        &theme,
        80,
        &test_md_theme(),
        false,
        true,
        false,
    );
    assert_eq!(
        rendered_non_empty_lines(&callout.lines),
        ["▏ [i] Note", "▏ Term", "▏ • definition"]
    );
}
