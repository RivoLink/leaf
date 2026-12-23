use ratatui::style::Color;
use syntect::highlighting::ThemeSet;
use two_face::theme::EmbeddedThemeName;

/// Syntect's bundled themes, plus the terminal-palette `ansi` theme.
pub(crate) fn load_syntax_themes() -> ThemeSet {
    let mut themes = ThemeSet::load_defaults();
    themes.themes.insert(
        "ansi".to_string(),
        two_face::theme::extra()
            .get(EmbeddedThemeName::Ansi)
            .clone(),
    );
    themes
}

/// Converts a syntect colour, honouring bat's alpha-channel convention:
/// alpha 0 is a palette index held in `r`, alpha 1 is the terminal default.
pub(crate) fn syntect_to_color(c: syntect::highlighting::Color) -> Color {
    match c.a {
        0 => Color::Indexed(c.r),
        1 => Color::Reset,
        _ => Color::Rgb(c.r, c.g, c.b),
    }
}
