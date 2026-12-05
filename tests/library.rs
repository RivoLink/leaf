use leaf::{render, render_with_options, RenderOptions, Rendered, Theme, ThemePreset};
use ratatui::style::{Color, Modifier};
use unicode_width::UnicodeWidthStr;

const DOC: &str = "# Leaf heading

A paragraph with *italic* text and a [link](https://example.com/page).

```rust
fn main() {
    println!(\"hi\");
}
```
";

fn text(rendered: &Rendered, line: usize) -> String {
    rendered.lines[line]
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

fn find_line(rendered: &Rendered, needle: &str) -> usize {
    (0..rendered.lines.len())
        .find(|&i| text(rendered, i).contains(needle))
        .unwrap_or_else(|| panic!("no line contains {needle:?} in {:#?}", rendered.lines))
}

#[test]
fn renders_heading_italic_code_and_link() {
    let theme = Theme::preset(ThemePreset::OceanDark);
    let out = render(DOC, 60, &theme);

    let heading = find_line(&out, "Leaf heading");
    assert!(out.lines[heading]
        .spans
        .iter()
        .any(|span| span.content.contains("Leaf heading")
            && span.style.fg == Some(theme.markdown.heading_1)));

    let paragraph = find_line(&out, "A paragraph with italic text");
    let italic = out.lines[paragraph]
        .spans
        .iter()
        .find(|span| span.content.as_ref() == "italic")
        .expect("italic span");
    assert!(italic.style.add_modifier.contains(Modifier::ITALIC));

    let code = find_line(&out, "fn main() {");
    assert!(text(&out, code).starts_with('│'), "code is framed");
    let fn_span = out.lines[code]
        .spans
        .iter()
        .find(|span| span.content.trim() == "fn")
        .expect("`fn` keyword span");
    assert!(
        matches!(fn_span.style.fg, Some(Color::Rgb(..))),
        "syntect colours the keyword: {fn_span:?}"
    );
    find_line(&out, "println!(\"hi\");");

    assert_eq!(out.links, ["https://example.com/page"]);
    assert_eq!(out.link_spans.len(), 1);
    let link = out.link_spans[0];
    assert_eq!((link.line, link.link), (paragraph, 0));
    let line = text(&out, paragraph);
    let mut col = 0;
    let linked: String = line
        .chars()
        .filter(|ch| {
            let here = col;
            col += ch.to_string().width();
            (link.start_col..link.end_col).contains(&here)
        })
        .collect();
    assert!(linked.ends_with("link"), "link span covers {linked:?}");

    for i in 0..out.lines.len() {
        assert!(text(&out, i).width() <= 60, "line {i} exceeds the width");
    }
    assert!(!text(&out, out.lines.len() - 1).trim().is_empty());
}

#[test]
fn tables_use_the_given_theme() {
    let mut theme = Theme::preset(ThemePreset::Arctic);
    theme.markdown.table_border = Color::Rgb(1, 2, 3);
    let out = render("| a | b |\n|---|---|\n| 1 | 2 |\n", 40, &theme);
    let top = find_line(&out, "┌");
    let border = out.lines[top]
        .spans
        .iter()
        .find(|span| span.content.contains('┌'))
        .unwrap();
    assert_eq!(border.style.fg, Some(Color::Rgb(1, 2, 3)));
}

#[test]
fn body_fits_the_width_from_20_columns() {
    let doc = "\
Supercalifragilisticexpialidocious_and_then_some_more_characters and
https://news.ycombinator.com/item?id=12345678901234567890&very=long&query=string
plus a [long link text that keeps going and going](https://example.com).

> > > A nested quote with enough words in it to wrap around.

- a
  - b
    - c
      - A deeply nested list item with words.

| Column one | Column two | Column three |
|---|---|---|
| some long cell text | more cell text here | x |

```rust
let a_really_long_identifier_name = some_function_call(argument_one, argument_two);
```

$$
\\sum_{i=1}^n i = \\frac{n(n+1)}{2} + \\alpha + \\beta + \\gamma
$$

```mermaid
graph LR
  Alpha --> Beta --> Gamma --> Delta
```
";
    for width in 20..=80 {
        let out = render(doc, width, &Theme::default());
        for i in 0..out.lines.len() {
            let line = text(&out, i);
            assert!(
                line.width() <= usize::from(width),
                "{width} columns, line {i}: {line:?}"
            );
        }
    }
}

#[test]
fn headings_stay_on_one_line() {
    let heading = "A heading that is fairly long for a narrow pane";
    let out = render(&format!("# {heading}\n"), 20, &Theme::default());
    assert_eq!(text(&out, 0), heading);
}

#[test]
fn dollar_amounts_stay_text() {
    let out = render("It costs $5 and $10 today.", 40, &Theme::default());
    assert_eq!(out.lines.len(), 1);
    assert_eq!(text(&out, 0), "It costs $5 and $10 today.");
}

#[test]
fn inline_math() {
    let out = render(r"Math $\alpha$ here.", 40, &Theme::default());
    let line = text(&out, 0);
    if cfg!(feature = "latex") {
        assert!(line.contains('α'), "{line:?}");
    } else {
        assert!(line.contains(r"\alpha"), "{line:?}");
    }
}

#[test]
fn options_turn_off_code_line_numbers() {
    let options = RenderOptions {
        code_line_numbers: false,
        ..RenderOptions::default()
    };
    let numbered = render(DOC, 60, &Theme::default());
    let plain = render_with_options(DOC, 60, &Theme::default(), &options);
    assert!(text(&numbered, find_line(&numbered, "fn main")).starts_with("│1│"));
    assert!(!text(&plain, find_line(&plain, "fn main")).contains("│1│"));
}

#[test]
fn narrow_widths_do_not_panic() {
    for width in 0..=12 {
        render(DOC, width, &Theme::default());
    }
}

#[test]
fn presets_by_name() {
    assert_eq!(ThemePreset::ALL.len(), 4);
    assert_eq!(
        ThemePreset::from_name("ocean"),
        Some(ThemePreset::OceanDark)
    );
    assert_eq!(ThemePreset::from_name("nope"), None);
    assert_eq!(ThemePreset::SolarizedDark.label(), "Solarized Dark");
    assert_eq!(ThemePreset::default(), ThemePreset::OceanDark);
}

#[test]
fn renders_the_same_from_many_threads() {
    let expected: Vec<_> = ThemePreset::ALL
        .iter()
        .map(|&preset| render(DOC, 50, &Theme::preset(preset)).lines)
        .collect();
    let threads: Vec<_> = ThemePreset::ALL
        .iter()
        .map(|&preset| std::thread::spawn(move || render(DOC, 50, &Theme::preset(preset)).lines))
        .collect();
    for (thread, expected) in threads.into_iter().zip(expected) {
        assert_eq!(thread.join().unwrap(), expected);
    }
}
