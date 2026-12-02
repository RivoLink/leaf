use super::common::app_helpers::{draw_app, markdown_app, sync_app_width};
use super::lock_theme_test_state;
use crate::app::App;
use crate::render::osc8_target;
use ratatui::buffer::{Buffer, CellDiffOption};

const DOC: &str = "Go to [leaf](https://leaf.test/a) or [top](#top) or [notes](notes.md).

[a long wrapped link label that spans several rows](https://wrap.test)

- item [甲乙丙](https://wide.test) tail
";

fn app_with(enabled: bool, width: u16, height: u16) -> App {
    let mut app = markdown_app(DOC, usize::from(width), "links.md", None);
    app.set_terminal_hyperlinks(enabled);
    draw_app(&mut app, width, height);
    sync_app_width(&mut app, width);
    app
}

/// Cells carrying an OSC 8 link, as (x, y, url, visible symbol).
fn hyperlink_cells(buffer: &Buffer) -> Vec<(u16, u16, String, String)> {
    let area = buffer.area;
    let mut cells = Vec::new();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let symbol = buffer[(x, y)].symbol();
            let Some(rest) = symbol.strip_prefix("\x1b]8;") else {
                continue;
            };
            let (params, rest) = rest.split_once(';').unwrap();
            assert!(params.starts_with("id=leaf-"), "{params}");
            let (url, rest) = rest.split_once("\x1b\\").unwrap();
            let visible = rest.strip_suffix("\x1b]8;;\x1b\\").unwrap();
            cells.push((x, y, url.to_string(), visible.to_string()));
        }
    }
    cells
}

fn link_text(cells: &[(u16, u16, String, String)], url: &str) -> String {
    cells
        .iter()
        .filter(|(_, _, u, _)| u == url)
        .map(|(_, _, _, s)| s.as_str())
        .collect()
}

#[test]
fn absolute_links_get_osc8_hyperlinks() {
    let _guard = lock_theme_test_state();
    let mut app = app_with(true, 40, 20);
    let buffer = draw_app(&mut app, 40, 20);
    let cells = hyperlink_cells(&buffer);

    assert!(link_text(&cells, "https://leaf.test/a").ends_with("leaf"));
    let wrapped = link_text(&cells, "https://wrap.test").replace(' ', "");
    assert!(wrapped.ends_with("spansseveralrows"), "{wrapped}");
    let rows: std::collections::BTreeSet<u16> = cells
        .iter()
        .filter(|(_, _, u, _)| u == "https://wrap.test")
        .map(|(_, y, _, _)| *y)
        .collect();
    assert!(rows.len() > 1, "wrapped link should span rows: {rows:?}");
    assert!(link_text(&cells, "https://wide.test").ends_with("甲乙丙"));

    let urls: std::collections::BTreeSet<&str> =
        cells.iter().map(|(_, _, u, _)| u.as_str()).collect();
    assert!(!urls.contains("#top"));
    assert!(!urls.contains("notes.md"));
}

#[test]
fn hyperlink_cells_keep_their_display_width() {
    let _guard = lock_theme_test_state();
    let mut app = app_with(true, 40, 20);
    let buffer = draw_app(&mut app, 40, 20);
    for (x, y, _, visible) in hyperlink_cells(&buffer) {
        let expected = if visible == "甲" || visible == "乙" || visible == "丙" {
            2
        } else {
            1
        };
        match buffer[(x, y)].diff_option {
            CellDiffOption::ForcedWidth(width) => assert_eq!(width.get(), expected, "{visible}"),
            other => panic!("expected forced width at ({x}, {y}), got {other:?}"),
        }
    }
}

#[test]
fn hyperlinks_disabled_leaves_cells_plain() {
    let _guard = lock_theme_test_state();
    let mut app = app_with(false, 40, 20);
    let buffer = draw_app(&mut app, 40, 20);
    assert!(hyperlink_cells(&buffer).is_empty());
}

#[test]
fn osc8_target_accepts_urls_with_scheme() {
    assert_eq!(
        osc8_target("https://a.test/x?y=1;z").as_deref(),
        Some("https://a.test/x?y=1;z")
    );
    assert_eq!(
        osc8_target("mailto:me@a.test").as_deref(),
        Some("mailto:me@a.test")
    );
}

#[test]
fn osc8_target_rejects_relative_and_unsafe_destinations() {
    for url in [
        "#top",
        "notes.md",
        "./notes.md",
        "C:\\docs\\a.md",
        "https:",
        "1http://a.test",
        "https://a.test/\x1b]8;;evil\x1b\\",
        "https://a.test/\x07",
    ] {
        assert_eq!(osc8_target(url), None, "{url:?}");
    }
    assert_eq!(
        osc8_target(&format!("https://a.test/{}", "x".repeat(4096))),
        None
    );
}

#[test]
fn osc8_target_percent_encodes_non_ascii() {
    assert_eq!(
        osc8_target("https://a.test/ä").as_deref(),
        Some("https://a.test/%C3%A4")
    );
}
