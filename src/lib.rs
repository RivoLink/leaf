//! Render Markdown to styled [`ratatui`] lines, the way the `leaf` terminal
//! viewer shows it: headings, lists, tables, callouts, footnotes, syntax
//! highlighted code blocks, Mermaid diagrams and (with the `latex` feature)
//! TeX math.
//!
//! ```
//! let theme = leaf::Theme::preset(leaf::ThemePreset::OceanDark);
//! let rendered = leaf::render("# Hello\n\nSee [leaf](https://example.com).", 60, &theme);
//! assert_eq!(rendered.links, ["https://example.com"]);
//! assert!(!rendered.lines.is_empty());
//! ```
//!
//! # Features
//!
//! - `cli` (default): the `leaf` binary and its dependencies. Library users
//!   want `default-features = false`.
//! - `latex` (default): convert TeX math to Unicode with `unicodeit`. The first
//!   conversion installs a process-wide panic hook that silences unicodeit's
//!   panics, and relies on `catch_unwind`, so it needs `panic = "unwind"`.
//!   Without it, math is styled but shown as written.

// Without the binary, the renderer and theme items only it uses go unused.
#![cfg_attr(not(feature = "cli"), allow(dead_code, unused_imports))]

mod markdown;
mod theme;

#[cfg(feature = "cli")]
mod app;
#[cfg(feature = "cli")]
mod cli;
#[cfg(feature = "cli")]
mod cli_main;
#[cfg(feature = "cli")]
mod clipboard;
#[cfg(feature = "cli")]
mod completions;
#[cfg(feature = "cli")]
mod config;
#[cfg(feature = "cli")]
mod diff;
#[cfg(feature = "cli")]
mod editor;
#[cfg(feature = "cli")]
mod inline;
#[cfg(feature = "cli")]
mod picker_width;
#[cfg(feature = "cli")]
mod render;
#[cfg(feature = "cli")]
mod runtime;
#[cfg(feature = "cli")]
mod terminal;
#[cfg(all(test, feature = "cli"))]
mod tests;
#[cfg(feature = "cli")]
mod update;

// The binary's crate-root helpers, reached as `crate::name` across the crate.
#[cfg(feature = "cli")]
use cli_main::*;

/// Entry point of the `leaf` binary.
#[cfg(feature = "cli")]
#[doc(hidden)]
pub use cli_main::main as run_cli;

pub use theme::{MarkdownTheme, ThemePreset};

use ratatui::text::Line;
use std::sync::OnceLock;
use syntect::{
    highlighting::{Theme as SyntaxTheme, ThemeSet},
    parsing::SyntaxSet,
};

impl ThemePreset {
    /// Every built-in preset, in the order leaf's theme picker lists them.
    pub const ALL: [ThemePreset; 4] = theme::THEME_PRESETS;

    /// Looks a preset up by the name leaf's `--theme` flag accepts: `arctic`,
    /// `forest`, `ocean` (`ocean-dark`, `dark`) or `solarized`
    /// (`solarized-dark`).
    pub fn from_name(name: &str) -> Option<Self> {
        theme::parse_theme_preset(name)
    }

    /// Display name, e.g. `"Ocean Dark"`.
    pub fn label(self) -> &'static str {
        theme::theme_preset_label(self)
    }
}

/// Colours for one render: the Markdown palette plus the syntect theme that
/// highlights code blocks.
#[derive(Clone, Debug)]
pub struct Theme {
    /// Colours of Markdown elements. Override fields to customise a preset.
    pub markdown: MarkdownTheme,
    syntax: &'static SyntaxTheme,
}

impl Theme {
    /// A built-in theme, the same one `leaf --theme <name>` uses.
    pub fn preset(preset: ThemePreset) -> Self {
        let app = theme::theme_by_preset(preset);
        Self {
            markdown: app.markdown,
            syntax: theme::syntect_theme(theme_set(), &app.syntax_theme_name),
        }
    }
}

impl Default for Theme {
    /// leaf's default theme, Ocean Dark.
    fn default() -> Self {
        Self::preset(ThemePreset::default())
    }
}

/// Rendering switches, defaulting to leaf's own defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderOptions {
    /// Number the lines of fenced code blocks.
    pub code_line_numbers: bool,
    /// Keep soft line breaks inside paragraphs instead of joining the lines.
    pub keep_soft_breaks: bool,
    /// Text drawn before each link's text, for this render only. `None`
    /// keeps leaf's `#`. `Some(String::new())` draws no marker.
    pub link_marker: Option<String>,
    /// Turn straight quotes, apostrophes, `...` and `--`/`---` into curly
    /// quotes, ellipses and dashes. Off renders the text as written.
    pub smart_punctuation: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            code_line_numbers: true,
            keep_soft_breaks: true,
            link_marker: None,
            smart_punctuation: true,
        }
    }
}

/// The output of [`render`].
#[derive(Clone, Debug, Default)]
pub struct Rendered {
    /// Styled lines, without trailing blank lines. Text, code, tables and
    /// diagrams wrap or shrink to `width` from about 20 columns up. Headings
    /// stay on one line however long they are.
    pub lines: Vec<Line<'static>>,
    /// URLs of the document's links, in order of appearance.
    pub links: Vec<String>,
    /// Where each link sits in [`Rendered::lines`]. A link that wraps has one
    /// span per line.
    pub link_spans: Vec<LinkSpan>,
}

/// A link's position on one rendered line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkSpan {
    /// Index into [`Rendered::lines`].
    pub line: usize,
    /// First display column of the link text.
    pub start_col: usize,
    /// Display column just past the link text.
    pub end_col: usize,
    /// Index into [`Rendered::links`].
    pub link: usize,
}

/// Renders `markdown` for a pane `width` columns wide, with leaf's default
/// [`RenderOptions`].
pub fn render(markdown: &str, width: u16, theme: &Theme) -> Rendered {
    render_with_options(markdown, width, theme, &RenderOptions::default())
}

/// Renders `markdown` for a pane `width` columns wide.
///
/// Links start with a marker, `#` unless [`RenderOptions::link_marker`] says
/// otherwise, and [`LinkSpan`] covers it.
///
/// The first call loads syntect's bundled syntaxes and themes, which later
/// calls share. Rendering keeps no other state, and is safe from any thread.
pub fn render_with_options(
    markdown: &str,
    width: u16,
    theme: &Theme,
    options: &RenderOptions,
) -> Rendered {
    let _marker = options
        .link_marker
        .as_deref()
        .map(markdown::scoped_link_marker);
    let parsed = markdown::parse_markdown_ext(
        markdown,
        syntax_set(),
        theme.syntax,
        usize::from(width.max(1)),
        &theme.markdown,
        false,
        options.code_line_numbers,
        options.keep_soft_breaks,
        &[],
        options.smart_punctuation,
    );
    let mut lines = parsed.lines;
    while lines
        .last()
        .is_some_and(|line| line.spans.iter().all(|span| span.content.trim().is_empty()))
    {
        lines.pop();
    }
    let link_spans = parsed
        .link_spans
        .iter()
        .filter(|span| span.line_idx < lines.len())
        .map(|span| LinkSpan {
            line: span.line_idx,
            start_col: span.start_col,
            end_col: span.end_col,
            link: span.link_id.0,
        })
        .collect();
    Rendered {
        lines,
        links: parsed.link_urls,
        link_spans,
    }
}

fn syntax_set() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme_set() -> &'static ThemeSet {
    static THEMES: OnceLock<ThemeSet> = OnceLock::new();
    THEMES.get_or_init(ThemeSet::load_defaults)
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Theme>();
    assert_send_sync::<RenderOptions>();
    assert_send_sync::<Rendered>();
};

#[cfg(test)]
mod link_marker_tests {
    use super::*;

    fn marker() -> String {
        markdown::with_link_marker(str::to_owned)
    }

    #[test]
    fn a_per_call_marker_restores_the_one_in_effect() {
        markdown::set_link_marker("@");
        let options = RenderOptions {
            link_marker: Some("↗ ".to_string()),
            ..RenderOptions::default()
        };
        let out = render_with_options("[a](https://a.example)", 40, &Theme::default(), &options);
        assert_eq!(out.lines[0].spans[0].content, "↗ ");
        assert_eq!(marker(), "@");
        let out = render("[a](https://a.example)", 40, &Theme::default());
        assert_eq!(out.lines[0].spans[0].content, "@");
        markdown::set_link_marker(markdown::DEFAULT_LINK_MARKER);
    }

    #[test]
    fn the_marker_is_restored_when_rendering_panics() {
        markdown::set_link_marker("@");
        let result = std::panic::catch_unwind(|| {
            let _guard = markdown::scoped_link_marker("x");
            assert_eq!(marker(), "x");
            panic!("render failed");
        });
        assert!(result.is_err());
        assert_eq!(marker(), "@");
        markdown::set_link_marker(markdown::DEFAULT_LINK_MARKER);
    }
}
