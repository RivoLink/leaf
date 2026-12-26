use super::common::app_helpers::parse_markdown_for_test;
use super::{lock_theme_test_state, test_md_theme};
use crate::markdown::{display_width, line_plain_text, ParseResult};
use ratatui::{style::Modifier, text::Span};

const TREE: &str = "\
<pre style=\"line-height:1.2\">
<b>Project</b>
│
├── <b>Core</b>             ← <a href=\"https://core.test/?a=1&amp;b=2\">core</a> / <a href=\"https://alt.test\">alt</a>
│   ├── Parser
│   └── Writer       ← <a href=\"https://writer.test\"><i>writer</i></a> (beta)
└── Docs
</pre>
";

fn rows(parsed: &ParseResult) -> Vec<String> {
    let mut rows: Vec<String> = parsed.lines.iter().map(line_plain_text).collect();
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

fn render(source: &str) -> Vec<String> {
    rows(&parse_markdown_for_test(source, 80))
}

fn span<'a>(parsed: &'a ParseResult, text: &str) -> &'a Span<'static> {
    parsed
        .lines
        .iter()
        .flat_map(|line| &line.spans)
        .find(|span| span.content == text)
        .unwrap_or_else(|| panic!("no span {text:?} in {:?}", parsed.lines))
}

fn links(parsed: &ParseResult) -> Vec<(String, &str)> {
    parsed
        .link_spans
        .iter()
        .map(|link| {
            let label = line_plain_text(&parsed.lines[link.line_idx])
                .chars()
                .skip(link.start_col)
                .take(link.end_col - link.start_col)
                .collect();
            (label, parsed.link_urls[link.link_id.0].as_str())
        })
        .collect()
}

#[test]
fn pre_block_keeps_columns_and_renders_inline_tags() {
    let _guard = lock_theme_test_state();
    let theme = test_md_theme();
    let parsed = parse_markdown_for_test(TREE, 80);

    assert_eq!(
        rows(&parsed),
        [
            "Project",
            "│",
            "├── Core             ← core / alt",
            "│   ├── Parser",
            "│   └── Writer       ← writer (beta)",
            "└── Docs",
        ]
    );
    for text in ["Project", "Core"] {
        let style = span(&parsed, text).style;
        assert_eq!(style.fg, Some(theme.strong_text), "{text}");
        assert!(style.add_modifier.contains(Modifier::BOLD), "{text}");
    }
    assert_eq!(
        links(&parsed),
        [
            ("core".to_string(), "https://core.test/?a=1&b=2"),
            ("alt".to_string(), "https://alt.test"),
            ("writer".to_string(), "https://writer.test"),
        ]
    );
    let writer = span(&parsed, "writer").style;
    assert_eq!(writer.fg, Some(theme.link_text));
    assert!(writer
        .add_modifier
        .contains(Modifier::UNDERLINED | Modifier::ITALIC));
}

#[test]
fn pre_block_preserves_authored_blank_lines() {
    assert_eq!(
        render("Before\n<pre>\n\n\n  a\n\n    b\n\n</pre>\nAfter\n\n- list\n"),
        ["Before", "", "", "", "  a", "", "    b", "", "", "After", "• list"]
    );
    assert_eq!(
        render("<pre>a</pre>\n\n- list\n\n<pre>b</pre>\n```\nc\n```\n")[..5],
        ["a", "", "• list", "", "b"]
    );
}

#[test]
fn pre_block_preserves_boundary_whitespace() {
    assert_eq!(
        render("<pre>\n\nfirst\n\n</pre>\nafter\n"),
        ["", "first", "", "", "after"]
    );
    assert_eq!(
        render("<pre>\n  \ntext\n  \n</pre>\nafter\n"),
        ["  ", "text", "  ", "", "after"]
    );
}

#[test]
fn pre_block_shows_text_instead_of_markup() {
    for (source, expected) in [
        ("a &lt;b&gt; &amp;&nbsp;c &#x2192; d", "a <b> &\u{a0}c → d"),
        (
            "<code class=\"x\"><span>let</span> x = <kbd>1</kbd>;</code>",
            "let x = 1;",
        ),
        (
            "Vec<String> <config id=\"1\"/> 1 < 2 <3",
            "Vec<String> <config id=\"1\"/> 1 < 2 <3",
        ),
        ("a<!-- b <i> \n c -->d", "ad"),
        ("a <!-- open", "a <!-- open"),
        (
            "**a** _b_ `c` ==d== # e [f](g) $h$",
            "**a** _b_ `c` ==d== # e [f](g) $h$",
        ),
        ("<a\n  href=\"https://x.test\">a</a>", "a"),
        ("<a name=\"here\"></a>a", "a"),
    ] {
        assert_eq!(render(&format!("<pre>\n{source}\n</pre>\n")), [expected]);
    }
    assert_eq!(
        render("<pre>a<br>b<BR/>c&#10;d</pre>\n"),
        ["a", "b", "c", "d"]
    );
}

#[test]
fn pre_block_styles_text_without_padding() {
    let _guard = lock_theme_test_state();
    let theme = test_md_theme();
    let parsed = parse_markdown_for_test(
        "<pre>\n<i>it</i>|<u>un</u>|<s>st</s>|<small>sm</small>|<mark>ma</mark>|x\n</pre>\n",
        80,
    );

    assert_eq!(rows(&parsed), ["it|un|st|sm|ma|x"]);
    for (text, modifier) in [
        ("it", Modifier::ITALIC),
        ("un", Modifier::UNDERLINED),
        ("st", Modifier::CROSSED_OUT),
    ] {
        assert_eq!(span(&parsed, text).style.add_modifier, modifier, "{text}");
    }
    assert_eq!(span(&parsed, "sm").style.fg, Some(theme.muted_text));
    assert_eq!(span(&parsed, "ma").style.bg, Some(theme.mark_bg));
    assert_eq!(span(&parsed, "|x").style.fg, Some(theme.text));
}

#[test]
fn pre_block_styles_do_not_cross_its_edges() {
    let _guard = lock_theme_test_state();
    let theme = test_md_theme();
    let parsed = parse_markdown_for_test(
        "- <b>open\n  <pre>\n  inside\n  <b><a href=\"https://x.test\">unclosed\n  </pre>\n\nafter\n",
        80,
    );

    assert_eq!(
        rows(&parsed),
        ["• open", "  inside", "  unclosed", "", "", "after"]
    );
    for text in ["inside", "after"] {
        let style = span(&parsed, text).style;
        assert_eq!(style.fg, Some(theme.text), "{text}");
        assert!(style.add_modifier.is_empty(), "{text}");
    }
    assert_eq!(links(&parsed), [("unclosed".to_string(), "https://x.test")]);
}

#[test]
fn pre_block_follows_its_container() {
    for (source, expected) in [
        (
            "- item\n\n  <pre>\n  a\n    b\n  </pre>\n- next\n",
            &["• item", "", "  a", "    b", "", "• next"][..],
        ),
        ("1. <pre>\n   a\n   b\n   </pre>\n", &["1. a", "   b"][..]),
        (
            "> quote\n>\n> <pre>\n> a\n>\n>   b\n> </pre>\n\nafter\n",
            &["▏ quote", "▏ ", "▏ a", "▏ ", "▏   b", "", "after"][..],
        ),
        (
            "Term\n: def\n\n  <pre>\n  a\n    b\n  </pre>\n",
            &["Term", "• def", "  a", "    b"][..],
        ),
        (
            "Term\n: <pre>\n  a\n  b\n  </pre>\n",
            &["Term", "• a", "  b"][..],
        ),
    ] {
        assert_eq!(render(source), expected, "{source:?}");
    }
}

#[test]
fn pre_block_accepts_every_block_shape() {
    for (source, expected) in [
        ("<pre>a</pre>", &["a"][..]),
        ("<PRE CLASS=x>\na\n</PRE>\nafter", &["a", "", "after"]),
        ("<pre\n  class=\"x\"\n>\na\n</pre>", &["a"]),
        ("<pre>a</pre><pre>b</pre>c", &["a", "b", "c"]),
        ("<pre>\na\n\n  b", &["a", "", "  b"]),
        ("<pre>\n", &[]),
        ("<pre></pre>\nafter", &["after"]),
        (
            "<pre>\r\na\r\n\r\n  b\r\n</pre>\r\nafter",
            &["a", "", "  b", "", "after"],
        ),
        ("  <pre>\n    a\n  </pre>\n\nafter", &["    a", "", "after"]),
        ("<pre>\n\ta\tb\nab\tc\n</pre>", &["    a   b", "ab  c"]),
        ("<prefix>\nignored\n</prefix>\n\nafter", &["after"]),
    ] {
        assert_eq!(render(source), expected, "{source:?}");
    }
}

#[test]
fn wrapped_pre_line_stays_one_line() {
    let _guard = lock_theme_test_state();
    let source = "\
<pre>
│   ├── alpha    beta ← <a href=\"https://wrap.test\">gamma delta epsilon</a> end
        abcdefghijklmnopqrstuvwxyz
one two three four five ┌──┐ └──┘
</pre>
";
    let parsed = parse_markdown_for_test(source, 24);

    assert_eq!(
        rows(&parsed),
        [
            "│   ├── alpha    beta ←",
            "gamma delta epsilon end",
            "        abcdefghijklmnop",
            "qrstuvwxyz",
            "one two three four five",
            "┌──┐ └──┘",
        ]
    );
    assert_eq!(&parsed.line_number_map[..7], [1, 1, 2, 2, 3, 3, 4]);
    assert_eq!(&parsed.paragraph_map[..7], [1, 1, 2, 2, 3, 3, 4]);
    assert_eq!(
        links(&parsed),
        [("gamma delta epsilon".to_string(), "https://wrap.test")]
    );

    for width in 20..60 {
        let parsed = parse_markdown_for_test(TREE, width);
        for row in rows(&parsed) {
            assert!(display_width(&row) <= width, "{row:?} at {width}");
        }
        let words = |rows: Vec<String>| -> Vec<String> {
            rows.iter()
                .flat_map(|row| row.split_whitespace())
                .map(str::to_string)
                .collect()
        };
        assert_eq!(words(rows(&parsed)), words(render(TREE)), "at {width}");
    }
}

#[test]
fn wrapping_a_pre_line_always_advances() {
    let prepended = "\u{600}".repeat(200);
    let source = format!("<pre>\n{prepended}a b\n{}x\n</pre>\n", " ".repeat(200));
    let rows = rows(&parse_markdown_for_test(&source, 20));
    assert!(rows.iter().any(|row| row.contains('a')));
    assert_eq!(rows.last().map(String::as_str), Some("x"));
}

#[test]
fn pre_rows_map_to_their_own_source_lines() {
    let parsed = parse_markdown_for_test(
        "---\ntitle: x\n---\n\nintro\n\n<pre>\na <a\n  href=\"https://x.test\">b</a>\n\nc\n</pre>\n\nafter\n",
        80,
    );
    let source_line = |text: &str| {
        let row = parsed
            .lines
            .iter()
            .position(|line| line_plain_text(line) == text)
            .unwrap_or_else(|| panic!("no row {text:?}"));
        parsed.source_line_map[row]
    };
    assert_eq!(source_line("intro"), 5);
    assert_eq!(source_line("a b"), 8);
    assert_eq!(source_line("c"), 11);
    assert_eq!(source_line("after"), 14);
    assert!(parsed.source_line_map.is_sorted());
    assert_eq!(parsed.source_line_map.len(), parsed.lines.len());
    assert_eq!(parsed.line_number_map.len(), parsed.lines.len());
    assert_eq!(parsed.paragraph_map.len(), parsed.lines.len());
}
