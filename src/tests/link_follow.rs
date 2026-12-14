use super::{lock_theme_test_state, test_assets, test_theme_set, unique_temp_dir};
use crate::app::{classify_link, App, AppConfig, LinkAction, LinkFlash};
use crate::markdown::LinkId;
use ratatui::layout::Rect;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn classify_link_splits_anchors_documents_and_external() {
    let base = Path::new("/docs/sub");
    let document = |path: &str, anchor: Option<&str>| LinkAction::Document {
        path: PathBuf::from(path),
        anchor: anchor.map(str::to_string),
    };
    for (dest, expected) in [
        ("#x", LinkAction::Anchor("x".to_string())),
        ("b.md", document("/docs/sub/b.md", None)),
        (
            "../c.MD#intro",
            document("/docs/sub/../c.MD", Some("intro")),
        ),
        ("/abs/d.markdown", document("/abs/d.markdown", None)),
        ("https://x.test/a.md", LinkAction::External),
        ("mailto:a@b", LinkAction::External),
        ("file:///a.md", LinkAction::External),
        ("docs/a.pdf", LinkAction::External),
    ] {
        assert_eq!(classify_link(dest, base), expected, "{dest}");
    }
}

fn padding(count: usize) -> String {
    (0..count).map(|i| format!("para {i}\n\n")).collect()
}

fn write_docs(prefix: &str, a_source: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = unique_temp_dir(prefix);
    fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.md");
    let b = dir.join("b.md");
    fs::write(&a, a_source).unwrap();
    fs::write(
        &b,
        format!("# B\n\n{}## Second\n\n{}", padding(60), padding(20)),
    )
    .unwrap();
    (dir, a, b)
}

fn app_at(path: &Path) -> App {
    let (ss, _theme) = test_assets();
    let mut app = App::new_with_source(
        Vec::new(),
        Vec::new(),
        AppConfig {
            filename: "picker".to_string(),
            source: String::new(),
            debug_input: false,
            watch: false,
            filepath: None,
            last_file_state: None,
        },
    );
    assert!(app.load_path(path.to_path_buf(), &ss, test_theme_set()));
    app.content_area = Rect::new(0, 0, 80, 10);
    app
}

fn follow(app: &mut App) {
    app.open_link_with(LinkId(0), |url| panic!("opener called with {url}"));
}

fn back_scrolls(app: &App) -> (Vec<usize>, usize) {
    let (back, forward) = app.nav_stacks();
    (back.iter().map(|e| e.scroll).collect(), forward.len())
}

fn has_target_not_found(app: &App) -> bool {
    matches!(app.link_flash(), Some((LinkFlash::TargetNotFound, _)))
}

#[test]
fn same_document_anchor_scrolls_without_opener() {
    let _guard = lock_theme_test_state();
    let source = format!(
        "[go](#target)\n\n{}## Target\n\n{}",
        padding(60),
        padding(20)
    );
    let (dir, a, _b) = write_docs("leaf-link-anchor", &source);
    let mut app = app_at(&a);
    app.scroll_to(3);

    follow(&mut app);

    let line = app.anchor_line("target").unwrap();
    assert!(line >= 60);
    assert_eq!(app.scroll(), line);
    assert_eq!(back_scrolls(&app), (vec![3], 0));
    assert_eq!(app.nav_stacks().0[0].path, a);
    assert!(app.link_flash().is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn document_link_loads_file_and_back_forward_restore_places() {
    let _guard = lock_theme_test_state();
    let (ss, _theme) = test_assets();
    let ts = test_theme_set();
    let (dir, a, b) = write_docs(
        "leaf-link-doc",
        &format!("[b](b.md#second)\n\n{}", padding(40)),
    );
    let mut app = app_at(&a);
    app.scroll_to(5);

    follow(&mut app);
    assert_eq!(
        app.pending_link_nav(),
        Some(&(b.clone(), Some("second".to_string())))
    );
    assert_eq!(app.filepath(), Some(a.as_path()));

    assert!(app.apply_pending_link_nav(&ss, ts));
    let second = app.anchor_line("second").unwrap();
    assert!(second >= 60);
    assert_eq!(app.filepath(), Some(b.as_path()));
    assert_eq!(app.scroll(), second);
    assert!(app.pending_link_nav().is_none());
    assert_eq!(back_scrolls(&app), (vec![5], 0));

    assert!(app.nav_back(&ss, ts));
    assert_eq!(app.filepath(), Some(a.as_path()));
    assert_eq!(app.scroll(), 5);
    assert_eq!(back_scrolls(&app), (vec![], 1));

    assert!(app.nav_forward(&ss, ts));
    assert_eq!(app.filepath(), Some(b.as_path()));
    assert_eq!(app.scroll(), second);
    assert_eq!(back_scrolls(&app), (vec![5], 0));

    assert!(app.nav_back(&ss, ts));
    follow(&mut app);
    assert!(app.apply_pending_link_nav(&ss, ts));
    assert_eq!(app.filepath(), Some(b.as_path()));
    assert_eq!(back_scrolls(&app), (vec![5], 0));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn missing_targets_flash_and_change_nothing() {
    let _guard = lock_theme_test_state();
    let (ss, _theme) = test_assets();
    let ts = test_theme_set();
    for destination in ["nope.md", "#nowhere"] {
        let source = format!("[x]({destination})\n\n{}", padding(40));
        let (dir, a, _b) = write_docs("leaf-link-missing", &source);
        let mut app = app_at(&a);
        app.scroll_to(4);

        follow(&mut app);
        app.apply_pending_link_nav(&ss, ts);

        assert!(has_target_not_found(&app), "{destination}");
        assert_eq!(app.filepath(), Some(a.as_path()));
        assert_eq!(app.scroll(), 4);
        assert_eq!(back_scrolls(&app), (vec![], 0));
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn back_with_empty_stack_or_deleted_file() {
    let _guard = lock_theme_test_state();
    let (ss, _theme) = test_assets();
    let ts = test_theme_set();
    let (dir, a, b) = write_docs("leaf-link-back", &format!("[b](b.md)\n\n{}", padding(40)));
    let mut app = app_at(&a);
    app.scroll_to(2);

    assert!(!app.nav_back(&ss, ts));
    assert!(!app.nav_forward(&ss, ts));
    assert_eq!(app.filepath(), Some(a.as_path()));
    assert_eq!(app.scroll(), 2);
    assert!(app.link_flash().is_none());

    follow(&mut app);
    assert!(app.apply_pending_link_nav(&ss, ts));
    app.scroll_to(7);
    fs::remove_file(&a).unwrap();

    assert!(app.nav_back(&ss, ts));
    assert!(has_target_not_found(&app));
    assert_eq!(app.filepath(), Some(b.as_path()));
    assert_eq!(app.scroll(), 7);
    assert_eq!(back_scrolls(&app), (vec![], 0));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn stdin_document_resolves_against_working_directory_and_pushes_nothing() {
    let _guard = lock_theme_test_state();
    let (ss, _theme) = test_assets();
    let (dir, _a, b) = write_docs("leaf-link-stdin", "");

    let mut app = super::common::app_helpers::markdown_app("[b](b.md)", 80, "stdin", None);
    follow(&mut app);
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(app.pending_link_nav(), Some(&(cwd.join("b.md"), None)));

    let source = format!("[b]({})", b.display());
    let mut app = super::common::app_helpers::markdown_app(&source, 200, "stdin", None);
    follow(&mut app);
    assert!(app.apply_pending_link_nav(&ss, test_theme_set()));
    assert_eq!(app.filepath(), Some(b.as_path()));
    assert_eq!(back_scrolls(&app), (vec![], 0));
    let _ = fs::remove_dir_all(dir);
}
