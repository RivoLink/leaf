use std::{
    collections::BTreeMap,
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::{Deserialize, Deserializer};
use unicode_segmentation::UnicodeSegmentation;

use crate::picker_width::{parse_picker_width_spec, PickerWidthSpec};
use crate::theme::{resolve_theme_selection, CustomThemeConfig};

const DEFAULT_CONFIG: &str = include_str!("../config.toml");
pub(crate) const DEFAULT_SCROLLBAR_THUMB_SYMBOL: &str = "█";

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum ListBulletSymbolsSetting {
    #[default]
    Unset,
    Valid(Vec<String>),
    Invalid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SidebarPosition {
    #[default]
    Left,
    Right,
}

impl SidebarPosition {
    pub(crate) fn border_x(self, panel: ratatui::layout::Rect) -> u16 {
        match self {
            Self::Left => panel.x.saturating_add(panel.width).saturating_sub(1),
            Self::Right => panel.x,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SidebarPositionSetting {
    #[default]
    Unset,
    Valid(SidebarPosition),
    Invalid,
}

pub(crate) fn parse_sidebar_position(value: &str) -> Option<SidebarPosition> {
    match value {
        "left" => Some(SidebarPosition::Left),
        "right" => Some(SidebarPosition::Right),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageScrollSize {
    Rows(usize),
    Percent(usize),
    KeepRows(usize),
}

impl Default for PageScrollSize {
    fn default() -> Self {
        Self::Rows(20)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PageScrollSizeSetting {
    #[default]
    Unset,
    Valid(PageScrollSize),
    Invalid,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct LeafConfig {
    pub(crate) theme: Option<String>,
    pub(crate) editor: Option<String>,
    pub(crate) watch: Option<bool>,
    pub(crate) width: Option<usize>,
    pub(crate) extras: Vec<String>,
    #[serde(rename = "picker-ignored-dirs")]
    pub(crate) picker_ignored_dirs: Option<Vec<String>>,
    #[serde(rename = "main-line-numbers")]
    pub(crate) main_line_numbers: Option<bool>,
    #[serde(rename = "code-line-numbers")]
    pub(crate) code_line_numbers: Option<bool>,
    #[serde(
        rename = "tab-title-length",
        deserialize_with = "deserialize_lenient_i32"
    )]
    pub(crate) tab_title_length: Option<i32>,
    #[serde(
        rename = "file-picker-width",
        deserialize_with = "deserialize_lenient_picker_width"
    )]
    pub(crate) file_picker_width: Option<PickerWidthSpec>,
    #[serde(
        rename = "toc-filelist-width",
        deserialize_with = "deserialize_lenient_picker_width"
    )]
    pub(crate) toc_filelist_width: Option<PickerWidthSpec>,
    #[serde(rename = "toc-on-startup")]
    pub(crate) toc_on_startup: Option<bool>,
    #[serde(
        rename = "toc-sidebar-position",
        deserialize_with = "deserialize_sidebar_position"
    )]
    pub(crate) toc_sidebar_position: SidebarPositionSetting,
    #[serde(
        rename = "file-history-length",
        deserialize_with = "deserialize_lenient_i32"
    )]
    pub(crate) file_history_length: Option<i32>,
    #[serde(rename = "hyper-link-prefix")]
    pub(crate) hyper_link_prefix: Option<String>,
    #[serde(rename = "scrollbar-thumb-symbol")]
    pub(crate) scrollbar_thumb_symbol: Option<String>,
    #[serde(
        rename = "list-bullet-symbols",
        deserialize_with = "deserialize_list_bullet_symbols"
    )]
    pub(crate) list_bullet_symbols: ListBulletSymbolsSetting,
    #[serde(rename = "keep-soft-breaks")]
    pub(crate) keep_soft_breaks: Option<bool>,
    #[serde(rename = "scroll-with-enter")]
    pub(crate) scroll_with_enter: Option<bool>,
    #[serde(rename = "fuzzy-match-path")]
    pub(crate) fuzzy_match_path: Option<bool>,
    #[serde(
        rename = "page-scroll-size",
        deserialize_with = "deserialize_page_scroll_size"
    )]
    pub(crate) page_scroll_size: PageScrollSizeSetting,
    pub(crate) themes: BTreeMap<String, CustomThemeConfig>,
    #[serde(skip)]
    pub(crate) config_dir: Option<PathBuf>,
}

impl LeafConfig {
    pub(crate) fn resolved_page_scroll_size(&self) -> PageScrollSize {
        match self.page_scroll_size {
            PageScrollSizeSetting::Valid(size) => size,
            PageScrollSizeSetting::Unset | PageScrollSizeSetting::Invalid => {
                PageScrollSize::default()
            }
        }
    }

    pub(crate) fn resolved_toc_sidebar_position(&self) -> SidebarPosition {
        match self.toc_sidebar_position {
            SidebarPositionSetting::Valid(position) => position,
            SidebarPositionSetting::Unset | SidebarPositionSetting::Invalid => {
                SidebarPosition::default()
            }
        }
    }

    pub(crate) fn resolved_scrollbar_thumb_symbol(&self) -> &str {
        self.scrollbar_thumb_symbol
            .as_deref()
            .unwrap_or(DEFAULT_SCROLLBAR_THUMB_SYMBOL)
    }

    pub(crate) fn resolved_list_bullet_symbols(&self) -> Vec<String> {
        match &self.list_bullet_symbols {
            ListBulletSymbolsSetting::Valid(symbols) if !symbols.is_empty() => symbols.clone(),
            _ => crate::markdown::DEFAULT_LIST_BULLET_SYMBOLS
                .iter()
                .map(|symbol| (*symbol).to_owned())
                .collect(),
        }
    }

    pub(crate) fn validate_scrollbar_thumb_symbol(&mut self) -> Option<&'static str> {
        if self
            .scrollbar_thumb_symbol
            .as_deref()
            .is_some_and(|symbol| !is_valid_scrollbar_thumb_symbol(symbol))
        {
            self.scrollbar_thumb_symbol = None;
            Some("scrollbar-thumb-symbol is invalid, using default")
        } else {
            None
        }
    }

    pub(crate) fn validate_list_bullet_symbols(&mut self) -> Option<&'static str> {
        let invalid = match &self.list_bullet_symbols {
            ListBulletSymbolsSetting::Unset => false,
            ListBulletSymbolsSetting::Valid(symbols) => !symbols
                .iter()
                .all(|symbol| is_valid_list_bullet_symbol(symbol)),
            ListBulletSymbolsSetting::Invalid => true,
        };
        if invalid {
            self.list_bullet_symbols = ListBulletSymbolsSetting::Invalid;
            Some("list-bullet-symbols is invalid, using defaults")
        } else {
            None
        }
    }
}

pub(crate) const FILE_HISTORY_LENGTH_MAX: i32 = 50;

pub(crate) fn parse_page_scroll_size(value: &str) -> Option<PageScrollSize> {
    if let Some(percent) = value.strip_suffix('%') {
        return parse_positive_usize(percent).map(PageScrollSize::Percent);
    }

    let rows = value.strip_suffix("rows")?;
    if let Some(keep) = rows.strip_prefix('-') {
        parse_positive_usize(keep).map(PageScrollSize::KeepRows)
    } else {
        parse_positive_usize(rows).map(PageScrollSize::Rows)
    }
}

fn parse_positive_usize(value: &str) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse::<usize>().ok().filter(|n| *n > 0)
}

fn deserialize_page_scroll_size<'de, D>(deserializer: D) -> Result<PageScrollSizeSetting, D::Error>
where
    D: Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    Ok(match value.as_str().and_then(parse_page_scroll_size) {
        Some(size) => PageScrollSizeSetting::Valid(size),
        None => PageScrollSizeSetting::Invalid,
    })
}

fn deserialize_sidebar_position<'de, D>(deserializer: D) -> Result<SidebarPositionSetting, D::Error>
where
    D: Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    Ok(match value.as_str().and_then(parse_sidebar_position) {
        Some(position) => SidebarPositionSetting::Valid(position),
        None => SidebarPositionSetting::Invalid,
    })
}

fn deserialize_list_bullet_symbols<'de, D>(
    deserializer: D,
) -> Result<ListBulletSymbolsSetting, D::Error>
where
    D: Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    let Some(values) = value.as_array() else {
        return Ok(ListBulletSymbolsSetting::Invalid);
    };

    let mut symbols = Vec::with_capacity(values.len());
    for value in values {
        let Some(symbol) = value.as_str() else {
            return Ok(ListBulletSymbolsSetting::Invalid);
        };
        symbols.push(symbol.to_owned());
    }
    Ok(ListBulletSymbolsSetting::Valid(symbols))
}

fn deserialize_lenient_i32<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    Ok(value.as_integer().and_then(|n| i32::try_from(n).ok()))
}

fn deserialize_lenient_picker_width<'de, D>(
    deserializer: D,
) -> Result<Option<PickerWidthSpec>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = toml::Value::deserialize(deserializer)?;
    Ok(value.as_str().and_then(parse_picker_width_spec))
}

#[derive(Default)]
pub(crate) struct CliOverrides {
    pub(crate) width: Option<usize>,
    pub(crate) theme: Option<String>,
}

pub(crate) fn is_valid_hyper_link_prefix(prefix: &str) -> bool {
    prefix.graphemes(true).take(2).count() <= 1 && !prefix.chars().any(char::is_whitespace)
}

pub(crate) fn is_valid_scrollbar_thumb_symbol(symbol: &str) -> bool {
    is_valid_visible_single_cell_symbol(symbol)
}

pub(crate) fn is_valid_list_bullet_symbol(symbol: &str) -> bool {
    is_valid_visible_single_cell_symbol(symbol)
}

fn is_valid_visible_single_cell_symbol(symbol: &str) -> bool {
    let mut graphemes = symbol.graphemes(true);
    let Some(grapheme) = graphemes.next() else {
        return false;
    };
    if graphemes.next().is_some()
        || grapheme
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return false;
    }

    crate::markdown::width::rendered_cluster_width(grapheme) == 1
}

pub(crate) fn load_config(overrides: &CliOverrides) -> (LeafConfig, Option<String>) {
    let Some(path) = config_path() else {
        return (LeafConfig::default(), None);
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return (LeafConfig::default(), None),
    };
    let mut config = match toml::from_str::<LeafConfig>(&content) {
        Ok(c) => c,
        Err(_) => {
            return (
                LeafConfig::default(),
                Some("Could not parse config.toml, using defaults".to_string()),
            );
        }
    };
    config.config_dir = path.parent().map(Path::to_path_buf);

    let mut warnings: Vec<String> = Vec::new();
    if config.page_scroll_size == PageScrollSizeSetting::Invalid {
        warnings.push("page-scroll-size is invalid, using default (20rows)".to_string());
    }
    if config.toc_sidebar_position == SidebarPositionSetting::Invalid {
        warnings.push("toc-sidebar-position is invalid, using default (left)".to_string());
    }
    if let Some(warning) = config.validate_scrollbar_thumb_symbol() {
        warnings.push(warning.to_string());
    }
    if let Some(warning) = config.validate_list_bullet_symbols() {
        warnings.push(warning.to_string());
    }

    let leaf_theme_overrides = std::env::var("LEAF_THEME").is_ok_and(|s| !s.is_empty());
    if overrides.theme.is_none() && !leaf_theme_overrides {
        if let Some(ref name) = config.theme {
            if let Err(message) = resolve_theme_selection(
                name,
                &config.themes,
                config.config_dir.as_deref(),
                themes_dir().as_deref(),
            ) {
                warnings.push(format!("{message} in config, using default"));
            }
        }
    }

    let leaf_width_overrides =
        std::env::var("LEAF_WIDTH").is_ok_and(|v| v.parse::<usize>().is_ok_and(|w| w >= 20));
    if overrides.width.is_none() && !leaf_width_overrides {
        if let Some(w) = config.width.filter(|&w| w < 20) {
            warnings.push(format!(
                "width={w} in config is below minimum (20), will use 20"
            ));
        }
    }

    let leaf_tab_title_env_overrides = std::env::var("LEAF_TAB_TITLE_LENGTH")
        .is_ok_and(|v| v.parse::<i32>().is_ok_and(crate::is_valid_tab_title_length));
    if !leaf_tab_title_env_overrides {
        if let Some(n) = config.tab_title_length {
            if (0..20).contains(&n) {
                warnings.push("tab-title-length is invalid, no truncation applied".to_string());
            }
        }
    }

    if config
        .hyper_link_prefix
        .as_deref()
        .is_some_and(|p| !is_valid_hyper_link_prefix(p))
    {
        config.hyper_link_prefix = None;
        warnings.push(
            "hyper-link-prefix must be a single non-space character, using \"#\"".to_string(),
        );
    }

    let warning = if warnings.is_empty() {
        None
    } else {
        Some(warnings.join("; "))
    };
    (config, warning)
}

pub(crate) fn config_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("APPDATA")
            .ok()
            .map(|dir| PathBuf::from(dir).join("leaf").join("config.toml"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let base = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("HOME").ok().map(|h| format!("{h}/.config")))?;
        Some(PathBuf::from(base).join("leaf").join("config.toml"))
    }
}

pub(crate) fn themes_dir() -> Option<PathBuf> {
    config_path().and_then(|p| p.parent().map(|d| d.join("themes")))
}

pub(crate) fn history_path() -> Option<PathBuf> {
    config_path().and_then(|p| p.parent().map(|d| d.join("history.toml")))
}

pub(crate) fn run_config() -> anyhow::Result<()> {
    let path = config_path().context("Cannot determine config directory")?;

    if !path.exists() {
        println!("Creating default config.toml...");
        write_default_config(&path)?;
    }

    println!("Configuration file: {}", path.display());
    open_config_in_editor(&path)
}

pub(crate) fn reset_config() -> anyhow::Result<()> {
    let path = config_path().context("Cannot determine config directory")?;

    let (old_config, _) = load_config(&CliOverrides::default());
    let editor = crate::editor::resolve_editor(None, old_config.editor.as_deref());

    if !confirm("Reset leaf configuration to defaults?")? {
        println!("Reset cancelled.");
        return Ok(());
    }

    write_default_config(&path)?;
    println!("Configuration reset: {}", path.display());
    launch_editor(&editor, &path);
    Ok(())
}

pub(crate) fn remove_config() -> anyhow::Result<()> {
    let dir = config_path()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .context("Cannot determine config directory")?;

    if !dir.exists() {
        println!("No configuration to remove: {}", dir.display());
        return Ok(());
    }

    if !confirm("Remove leaf configuration?")? {
        println!("Remove cancelled.");
        return Ok(());
    }

    std::fs::remove_dir_all(&dir)
        .with_context(|| format!("Cannot remove config directory: {}", dir.display()))?;
    println!("Configuration removed: {}", dir.display());
    Ok(())
}

pub(crate) fn edit_history() -> anyhow::Result<()> {
    let path = history_path().context("Cannot determine history file path")?;

    if !path.exists() {
        println!("No file history to edit: {}", path.display());
        return Ok(());
    }

    println!("File history: {}", path.display());
    open_config_in_editor(&path)
}

pub(crate) fn remove_history() -> anyhow::Result<()> {
    let path = history_path().context("Cannot determine history file path")?;

    if !path.exists() {
        println!("No file history to remove: {}", path.display());
        return Ok(());
    }

    if !confirm("Remove file history?")? {
        println!("Remove cancelled.");
        return Ok(());
    }

    std::fs::remove_file(&path)
        .with_context(|| format!("Cannot remove file history: {}", path.display()))?;
    println!("File history removed: {}", path.display());
    Ok(())
}

pub(crate) fn confirm(prompt: &str) -> anyhow::Result<bool> {
    print!("{prompt} (y/N): ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim().eq_ignore_ascii_case("y"))
}

fn write_default_config(dest: &Path) -> anyhow::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Cannot create config directory: {}", parent.display()))?;
    }
    std::fs::write(dest, DEFAULT_CONFIG)
        .with_context(|| format!("Cannot write config file: {}", dest.display()))
}

pub(crate) fn open_config_in_editor(path: &Path) -> anyhow::Result<()> {
    let (config, _) = load_config(&CliOverrides::default());
    let editor = crate::editor::resolve_editor(None, config.editor.as_deref());
    launch_editor(&editor, path);
    Ok(())
}

fn launch_editor(editor: &str, path: &Path) {
    let expanded = crate::editor::expand_editor_placeholders(editor, 1, path);
    if try_launch_editor(&expanded, path) {
        return;
    }
    if let Some(fallback) = crate::editor::resolve_fallback_editor(&expanded) {
        try_launch_editor(fallback, path);
    }
}

fn try_launch_editor(editor: &str, path: &Path) -> bool {
    let (bin, args) = crate::editor::split_editor_cmd(editor);
    std::process::Command::new(bin)
        .args(args)
        .arg(path)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
