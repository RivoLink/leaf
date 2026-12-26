use anyhow::{bail, Context, Result};
use ratatui::{
    backend::{Backend as _, ClearType, CrosstermBackend},
    Terminal,
};
use std::{
    fs::OpenOptions,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
};
use syntect::{highlighting::ThemeSet, parsing::SyntaxSet};

mod app;
mod cli;
mod clipboard;
mod completions;
mod config;
mod diff;
mod editor;
mod inline;
mod markdown;
mod picker_width;
mod render;
mod runtime;
mod terminal;
#[cfg(test)]
mod tests;
mod theme;
mod update;

use app::{mode::detect_mode, App, AppConfig, AppMode};
use cli::{parse_cli, print_usage, print_version, CliOptions};
use markdown::{
    hash_str, parse_markdown_with_width_and_bullets, read_file_state, DEFAULT_RENDER_WIDTH,
};
use runtime::run;
use terminal::{finish_with_restore, TerminalSession};
use theme::{
    app_theme, current_syntect_theme, resolve_theme_selection, set_theme_selection,
    validate_theme_syntax,
};
use update::run_update;

const MAX_STDIN_BYTES: usize = 8 * 1024 * 1024;

#[cfg(test)]
pub(crate) use config::{config_path, LeafConfig};
#[cfg(test)]
pub(crate) use editor::{
    binary_name, classify, expand_editor_placeholders, format_editor_tab_title, resolve_editor,
    selection_modifier_label, split_editor_cmd, try_new_tab_command, EditorKind, LaunchStrategy,
    TerminalEmulator,
};
#[cfg(test)]
pub(crate) use markdown::toc::{normalize_toc, toc_levels, TocEntry};
#[cfg(test)]
pub(crate) use markdown::{display_width, line_plain_text};
#[cfg(test)]
pub(crate) use read_stdin_limited as read_stdin_with_limit;
#[cfg(test)]
pub(crate) use render::wrap_path_lines;
#[cfg(test)]
pub(crate) use resolve_main_line_numbers as test_resolve_main_line_numbers;
#[cfg(test)]
pub(crate) use resolve_tab_title_length_n as test_resolve_tab_title_length_n;
#[cfg(test)]
pub(crate) use resolve_toc_on_startup as test_resolve_toc_on_startup;
#[cfg(test)]
pub(crate) use runtime::should_handle_key;
#[cfg(test)]
pub(crate) use theme::{
    parse_theme_color, parse_theme_preset, theme_preset_label, CustomThemeConfig, ThemePreset,
    ThemeSelection, THEME_PRESETS,
};
#[cfg(test)]
pub(crate) use update::{
    asset_name_for_target, build_download_url, expected_asset_download_url,
    extract_tag_from_release_url, find_expected_checksum, is_newer_version, validate_download_size,
    validate_sha256_hex,
};

fn read_stdin_bytes_limited<R: Read>(reader: &mut R, max_bytes: usize) -> Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(max_bytes.min(8192));
    let limit = u64::try_from(max_bytes)
        .ok()
        .and_then(|value| value.checked_add(1))
        .context("stdin size limit is too large")?;
    reader
        .take(limit)
        .read_to_end(&mut buf)
        .context("Cannot read stdin")?;
    if buf.len() > max_bytes {
        bail!(
            "stdin exceeds the maximum supported size of {} bytes",
            max_bytes
        );
    }
    Ok(buf)
}

#[cfg(test)]
fn read_stdin_limited<R: Read>(reader: &mut R, max_bytes: usize) -> Result<String> {
    let buf = read_stdin_bytes_limited(reader, max_bytes)?;
    String::from_utf8(buf).context("stdin is not valid UTF-8")
}

fn run_git_diff_subprocess(spec: &app::DiffSpec) -> Result<String> {
    let mut cmd = std::process::Command::new("git");
    cmd.args(["-c", "core.quotePath=false", "diff"]).args([
        "--no-color",
        "--no-ext-diff",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--submodule=short",
        "--no-relative",
        "--no-textconv",
    ]);
    match &spec.source {
        app::DiffSource::Working => {}
        app::DiffSource::Cached => {
            cmd.arg("--cached");
        }
        app::DiffSource::Ref(rev) => {
            cmd.arg(rev);
        }
        app::DiffSource::Revs(from, to) => {
            cmd.arg(from).arg(to);
        }
        app::DiffSource::Patch(_) => bail!("a patch input cannot be re-read with git diff"),
    }
    if !spec.paths.is_empty() {
        cmd.arg("--").args(&spec.paths);
    }
    let output = cmd
        .output()
        .context("Failed to spawn `git diff` (is git installed?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let trimmed = stderr.trim();
        if trimmed.is_empty() {
            bail!("`git diff` failed with status {}", output.status);
        }
        bail!("{}", trimmed);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn apply_diff_positional(spec: &mut app::DiffSpec, spec_explicit: bool, arg: String) {
    match &spec.source {
        app::DiffSource::Ref(from)
            if spec_explicit && !std::path::Path::new(&arg).exists() && is_git_revision(&arg) =>
        {
            spec.source = app::DiffSource::Revs(from.clone(), arg);
        }
        _ => spec.paths = vec![arg],
    }
}

fn is_git_revision(arg: &str) -> bool {
    if arg.starts_with('-') {
        return false;
    }
    std::process::Command::new("git")
        .args(["rev-parse", "--verify", "--quiet"])
        .arg(format!("{arg}^{{commit}}"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn read_text_file_lossy(path: &std::path::Path) -> Result<String> {
    app::mode::read_text_file(path).with_context(|| format!("Cannot read: {}", path.display()))
}

fn resolve_configured_width(
    cli_width: Option<usize>,
    config_width: Option<usize>,
) -> Option<usize> {
    if let Some(w) = cli_width {
        return Some(w);
    }
    if let Ok(val) = std::env::var("LEAF_WIDTH") {
        if let Ok(w) = val.parse::<usize>() {
            if w >= 20 {
                return Some(w);
            }
        }
    }
    config_width.map(|w| w.max(20))
}

fn env_bool(name: &str) -> Option<bool> {
    match std::env::var(name).ok()?.as_str() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn resolve_main_line_numbers(config_value: Option<bool>) -> bool {
    env_bool("LEAF_MAIN_LINE_NUMBERS")
        .or(config_value)
        .unwrap_or(false)
}

fn resolve_toc_on_startup(config_value: Option<bool>) -> bool {
    env_bool("LEAF_TOC_ON_STARTUP")
        .or(config_value)
        .unwrap_or(false)
}

fn resolve_keep_soft_breaks(config_value: Option<bool>) -> bool {
    env_bool("LEAF_KEEP_SOFT_BREAKS")
        .or(config_value)
        .unwrap_or(true)
}

fn resolve_code_line_numbers(config_value: Option<bool>) -> bool {
    env_bool("LEAF_CODE_LINE_NUMBERS")
        .or(config_value)
        .unwrap_or(true)
}

const LEAF_TAB_PREFIX_LEN: usize = 6;
const MIN_TAB_TITLE_LENGTH: i32 = 20;

pub(crate) fn is_valid_tab_title_length(n: i32) -> bool {
    n == -1 || n >= MIN_TAB_TITLE_LENGTH
}

pub(crate) fn resolve_tab_title_length_n(config_value: Option<i32>) -> Option<i32> {
    if let Ok(val) = std::env::var("LEAF_TAB_TITLE_LENGTH") {
        if let Ok(n) = val.parse::<i32>() {
            if is_valid_tab_title_length(n) {
                return Some(n);
            }
        }
    }
    let n = config_value.unwrap_or(-1);
    is_valid_tab_title_length(n).then_some(n)
}

pub(crate) fn max_filename_len_for_prefix(n: i32, prefix_len: usize) -> Option<usize> {
    (n >= MIN_TAB_TITLE_LENGTH).then(|| (n as usize).saturating_sub(prefix_len))
}

pub(crate) fn tab_title_n_to_max_filename_len(n: i32) -> Option<usize> {
    max_filename_len_for_prefix(n, LEAF_TAB_PREFIX_LEN)
}

pub(crate) fn resolve_file_picker_width(
    config_value: Option<picker_width::PickerWidthSpec>,
) -> picker_width::PickerWidthSpec {
    resolve_picker_width(
        "LEAF_FILE_PICKER_WIDTH",
        config_value,
        picker_width::DEFAULT_PICKER_WIDTH,
    )
}

pub(crate) fn resolve_toc_filelist_width(
    config_value: Option<picker_width::PickerWidthSpec>,
) -> picker_width::PickerWidthSpec {
    resolve_picker_width(
        "LEAF_TOC_FILELIST_WIDTH",
        config_value,
        picker_width::DEFAULT_TOC_FILELIST_WIDTH,
    )
}

fn resolve_picker_width(
    env_var: &str,
    config_value: Option<picker_width::PickerWidthSpec>,
    default: picker_width::PickerWidthSpec,
) -> picker_width::PickerWidthSpec {
    if let Ok(val) = std::env::var(env_var) {
        if let Some(spec) = picker_width::parse_picker_width_spec(&val) {
            return spec;
        }
    }
    config_value.unwrap_or(default)
}

fn append_config_warning(warning: &mut Option<String>, next: Option<String>) {
    let Some(next) = next else {
        return;
    };
    match warning {
        Some(existing) => {
            existing.push_str("; ");
            existing.push_str(&next);
        }
        None => *warning = Some(next),
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut options = parse_cli(&args)?;

    if options.print_help {
        print_usage();
        return Ok(());
    }
    if options.print_version {
        print_version();
        return Ok(());
    }
    if options.update {
        run_update()?;
        return Ok(());
    }
    if let Some(ref config_action) = options.config {
        match config_action {
            cli::ConfigAction::Open => config::run_config()?,
            cli::ConfigAction::Reset => config::reset_config()?,
            cli::ConfigAction::Remove => config::remove_config()?,
        }
        return Ok(());
    }
    if let Some(ref history_action) = options.history {
        match history_action {
            cli::HistoryAction::Edit => {
                config::edit_history()?;
                return Ok(());
            }
            cli::HistoryAction::Remove => {
                config::remove_history()?;
                return Ok(());
            }
            cli::HistoryAction::List { count } => {
                let entries = app::load_history();
                if entries.is_empty() {
                    eprintln!("{}", app::history::MSG_NO_FILE_HISTORY);
                    return Ok(());
                }
                for entry in entries.iter().take(count.unwrap_or(usize::MAX)) {
                    println!("{}", entry.path.display());
                }
                return Ok(());
            }
            cli::HistoryAction::Picker => {}
        }
    }
    if options.last {
        let entries = app::load_history();
        let Some(entry) = entries.into_iter().next() else {
            eprintln!("{}", app::history::MSG_NO_FILE_HISTORY);
            return Ok(());
        };
        if !entry.path.is_file() {
            eprintln!("{}", app::history::MSG_FILE_NO_LONGER_AVAILABLE);
            return Ok(());
        }
        options.file_arg = Some(entry.path.display().to_string());
    }
    if let Some(ref ac_arg) = options.auto_complete {
        completions::run_auto_complete(ac_arg)?;
        return Ok(());
    }
    let CliOptions {
        picker,
        watch: watch_from_cli,
        no_mouse,
        debug_input,
        file_arg,
        theme: cli_theme,
        editor: cli_editor,
        inline: mut inline_spec,
        width: cli_width,
        history,
        fuzzy: _fuzzy,
        fuzzy_query,
        diff: mut diff_spec,
        diff_spec_explicit,
        ..
    } = options;
    let mut fuzzy_initial_query = fuzzy_query;

    let overrides = config::CliOverrides {
        width: cli_width,
        theme: cli_theme.clone(),
    };
    let (user_config, mut config_warning) = config::load_config(&overrides);

    let themes_dir = config::themes_dir();
    let theme_selection = if let Some(theme_name) = cli_theme.as_deref() {
        resolve_theme_selection(theme_name, &user_config.themes, None, themes_dir.as_deref())
            .map_err(|message| anyhow::anyhow!("{message}"))?
    } else if let Some(theme_name) = std::env::var("LEAF_THEME")
        .ok()
        .filter(|s| !s.is_empty())
        .as_deref()
    {
        resolve_theme_selection(theme_name, &user_config.themes, None, themes_dir.as_deref())
            .unwrap_or_default()
    } else if let Some(theme_name) = user_config.theme.as_deref() {
        resolve_theme_selection(
            theme_name,
            &user_config.themes,
            user_config.config_dir.as_deref(),
            themes_dir.as_deref(),
        )
        .unwrap_or_default()
    } else {
        theme::ThemeSelection::default()
    };

    let watch_from_config = user_config.watch.unwrap_or(false);
    let max_width = resolve_configured_width(cli_width, user_config.width);
    let main_line_numbers = resolve_main_line_numbers(user_config.main_line_numbers);
    let code_line_numbers = resolve_code_line_numbers(user_config.code_line_numbers);
    let keep_soft_breaks_pref = resolve_keep_soft_breaks(user_config.keep_soft_breaks);
    let tab_title_length = resolve_tab_title_length_n(user_config.tab_title_length);
    let tab_title_max_filename_len = tab_title_length.and_then(tab_title_n_to_max_filename_len);
    let file_picker_width = resolve_file_picker_width(user_config.file_picker_width);
    let toc_filelist_width = resolve_toc_filelist_width(user_config.toc_filelist_width);
    let toc_on_startup = resolve_toc_on_startup(user_config.toc_on_startup);
    if let Some(prefix) = &user_config.hyper_link_prefix {
        markdown::set_link_marker(prefix);
    }

    let raw_file_history_length = user_config.file_history_length.unwrap_or(0);
    let mut history_clamped_from: Option<i32> = None;
    let effective_file_history_length = if raw_file_history_length > config::FILE_HISTORY_LENGTH_MAX
    {
        history_clamped_from = Some(raw_file_history_length);
        Some(config::FILE_HISTORY_LENGTH_MAX)
    } else if raw_file_history_length > 0 {
        Some(raw_file_history_length)
    } else {
        None
    };

    let mut open_history_picker = false;
    if matches!(history, Some(cli::HistoryAction::Picker)) {
        match effective_file_history_length {
            None => {
                eprintln!("{}", app::history::MSG_HISTORY_DISABLED);
                return Ok(());
            }
            Some(_) => {
                let entries = app::load_history();
                if entries.is_empty() {
                    eprintln!("{}", app::history::MSG_NO_FILE_HISTORY);
                    return Ok(());
                }
                open_history_picker = true;
            }
        }
    }

    if let Some(ref mut spec) = inline_spec {
        if spec.width.is_none() {
            spec.width = max_width;
        }
    }

    let resolved_editor =
        editor::resolve_editor(cli_editor.as_deref(), user_config.editor.as_deref());
    runtime::debug_log(debug_input, &format!("main start args={args:?}"));

    if debug_input {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open("leaf-debug.log")
            .context("Cannot create leaf-debug.log")?;
        writeln!(file, "leaf debug input log").ok();
    }

    let mut open_browser_picker_dir = None;
    let mut open_fuzzy_picker_dir = None;
    let mut dir_arg = None;
    let cli_forced_diff = diff_spec.is_some();
    let mut mode_hint: Option<AppMode> = None;
    let (src, filename, filepath) = if let Some(f) = file_arg {
        let path = PathBuf::from(&f);
        if picker && !path.is_dir() {
            anyhow::bail!("--picker cannot be combined with a file path");
        }
        if let Some(spec) = diff_spec.as_mut() {
            let label = f.clone();
            apply_diff_positional(spec, diff_spec_explicit, f);
            mode_hint = Some(AppMode::Diff);
            (String::new(), label, None)
        } else if path.is_dir() {
            let label = app::path_label(&path);
            if picker {
                open_browser_picker_dir = Some(path.clone());
            } else {
                open_fuzzy_picker_dir = Some(path.clone());
            }
            dir_arg = Some(path);
            (String::new(), label, None)
        } else if path.is_file() {
            let content = read_text_file_lossy(&path)?;
            let name = app::path_label(&path);
            (content, name, Some(path))
        } else if cli::is_valid_fuzzy_query(&f) {
            let cwd = std::env::current_dir().context("Cannot read current directory")?;
            let label = app::path_label(&cwd);
            open_fuzzy_picker_dir = Some(cwd);
            fuzzy_initial_query = Some(f);
            (String::new(), label, None)
        } else {
            anyhow::bail!("Not a valid file, directory or keyword: {}", f);
        }
    } else {
        if io::stdin().is_terminal() {
            let cwd = std::env::current_dir().context("Cannot read current directory")?;
            let label = app::path_label(&cwd);
            if cli_forced_diff {
                mode_hint = Some(AppMode::Diff);
                (String::new(), label, None)
            } else if picker {
                open_browser_picker_dir = Some(cwd);
                (String::new(), label, None)
            } else {
                open_fuzzy_picker_dir = Some(cwd);
                (String::new(), label, None)
            }
        } else {
            if watch_from_cli {
                eprintln!("Error: --watch requires a file path (stdin cannot be watched)");
                std::process::exit(1);
            }
            let bytes = if diff_spec_explicit {
                Vec::new()
            } else {
                let mut stdin = io::stdin().lock();
                read_stdin_bytes_limited(&mut stdin, MAX_STDIN_BYTES)?
            };
            if bytes.is_empty() && !cli_forced_diff {
                println!("No content to display");
                return Ok(());
            }

            let stdin_mode = if cli_forced_diff {
                AppMode::Diff
            } else {
                app::mode::detect_mode_from_bytes(&bytes)
            };
            mode_hint = Some(stdin_mode);
            if bytes.is_empty() {
                let cwd = std::env::current_dir().context("Cannot read current directory")?;
                (String::new(), app::path_label(&cwd), None)
            } else {
                let buf = if matches!(stdin_mode, AppMode::Diff) {
                    String::from_utf8_lossy(&bytes).into_owned()
                } else {
                    String::from_utf8(bytes).context("stdin is not valid UTF-8")?
                };
                (buf, "stdin".to_string(), None)
            }
        }
    };

    let is_file_input = filepath.is_some();
    let watch = watch_from_cli || (watch_from_config && is_file_input);

    let ss_arc = std::sync::Arc::new(two_face::syntax::extra_newlines());
    let ss: &SyntaxSet = &ss_arc;
    let ts = ThemeSet::load_defaults();
    append_config_warning(
        &mut config_warning,
        validate_theme_syntax(&theme_selection, &ts),
    );
    set_theme_selection(theme_selection);
    let theme = current_syntect_theme(&ts).clone();
    runtime::debug_log(
        debug_input,
        &format!(
            "main input_ready filename={filename} filepath={} picker={} watch={}",
            filepath
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "<none>".to_string()),
            picker,
            watch
        ),
    );

    let last_file_state = filepath.as_ref().and_then(read_file_state);
    let last_content_hash = hash_str(&src);

    let ext = filepath
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let plain_text_file = App::is_plain_text_extension(ext);
    let keep_soft_breaks = App::default_keep_soft_breaks(keep_soft_breaks_pref, plain_text_file);
    let syntax_key = filepath
        .as_deref()
        .map(markdown::syntax_key)
        .unwrap_or_default();

    let app_mode = match mode_hint {
        Some(m) => m,
        None => detect_mode(filepath.as_deref(), cli_forced_diff, &src),
    };

    let from_git = matches!(app_mode, AppMode::Diff) && cli_forced_diff && src.is_empty();
    let src = match diff_spec.as_ref() {
        Some(spec) if from_git => run_git_diff_subprocess(spec)?,
        _ => src,
    };
    let (src, file_mode) = match app_mode {
        AppMode::Diff => (src, false),
        AppMode::Document => App::wrap_as_code_block(src, &syntax_key, ss),
    };

    if let Some(ref spec) = inline_spec {
        if src.is_empty() && filepath.is_none() {
            bail!("--inline requires a file path or stdin input");
        }

        let is_tty = io::stdout().is_terminal();
        let width = inline::render_width(spec, is_tty);
        let format = inline::resolve_format(spec, is_tty);

        let at = app_theme();
        let list_bullet_symbols = user_config.resolved_list_bullet_symbols();
        let mut parsed = parse_markdown_with_width_and_bullets(
            &src,
            ss,
            &theme,
            width,
            &at.markdown,
            file_mode,
            code_line_numbers,
            keep_soft_breaks,
            &list_bullet_symbols,
        );

        while parsed.lines.last().is_some_and(|l| {
            l.spans.is_empty() || l.spans.iter().all(|s| s.content.trim().is_empty())
        }) {
            parsed.lines.pop();
        }
        let lines = parsed.lines;

        let stdout = io::stdout();
        let mut writer = io::BufWriter::new(stdout.lock());
        inline::write_lines(&lines, format, width, &mut writer)?;
        return Ok(());
    }

    let diff_files = matches!(app_mode, AppMode::Diff).then(|| diff::parse_unified_diff(&src));
    let at = app_theme();
    let list_bullet_symbols = user_config.resolved_list_bullet_symbols();
    let parsed = if diff_files.is_some() {
        crate::markdown::ParseResult::default()
    } else {
        parse_markdown_with_width_and_bullets(
            &src,
            ss,
            &theme,
            DEFAULT_RENDER_WIDTH,
            &at.markdown,
            file_mode,
            code_line_numbers,
            keep_soft_breaks,
            &list_bullet_symbols,
        )
    };
    let crate::markdown::ParseResult {
        lines,
        toc,
        link_spans,
        link_urls,
        line_number_map,
        source_line_map,
        paragraph_map,
        code_blocks,
    } = parsed;
    let input_label = filename.clone();
    let mut app = App::new_with_source(
        lines,
        toc,
        AppConfig {
            filename,
            source: src,
            debug_input,
            watch,
            filepath,
            last_file_state,
        },
    );
    app.set_scrollbar_thumb_symbol(user_config.resolved_scrollbar_thumb_symbol().to_string());
    app.set_list_bullet_symbols(list_bullet_symbols);
    app.set_diff_line_numbers(main_line_numbers);
    app.set_links(link_urls, link_spans);
    app.set_code_blocks(code_blocks);
    app.set_line_maps(line_number_map, source_line_map, paragraph_map);
    app.set_mode(app_mode);
    app.set_syntax_set(std::sync::Arc::clone(&ss_arc));
    if let Some(files) = diff_files {
        if files.is_empty() {
            if cli_forced_diff {
                println!("No changes to display");
            } else {
                println!("No diff content found in {input_label}");
            }
            return Ok(());
        }
        let spec = diff_spec
            .filter(|_| from_git)
            .unwrap_or_else(|| app::DiffSpec::patch(input_label.clone()));
        app.install_diff(
            files,
            spec,
            std::sync::Arc::clone(&ss_arc),
            std::sync::Arc::new(theme),
        );
    }
    app.set_last_content_hash(last_content_hash);
    app.set_watch_from_config(watch_from_config);
    app.set_max_width(max_width);
    app.set_tab_title_max_filename_len(tab_title_max_filename_len);
    app.set_tab_title_length(tab_title_length);
    app.set_file_picker_width(file_picker_width);
    app.set_toc_width(toc_filelist_width);
    app.set_toc_visible(toc_on_startup);
    app.set_file_history_length(effective_file_history_length);
    if let Some(was) = history_clamped_from {
        app.set_history_flash(app::HistoryFlash::LengthCapped { was });
    }
    if effective_file_history_length.is_some() {
        let (history_err_tx, history_err_rx) = std::sync::mpsc::channel();
        app::history::set_history_error_sender(history_err_tx);
        app.set_history_error_receiver(history_err_rx);
    }
    app.set_page_scroll_size(user_config.resolved_page_scroll_size());
    app.set_sidebar_position(user_config.resolved_toc_sidebar_position());
    app.set_extras(user_config.extras);
    app.set_fuzzy_match_path(user_config.fuzzy_match_path.unwrap_or(false));
    app.set_file_mode(file_mode);
    app.set_editor_config(Some(resolved_editor));
    app.set_picker_ignored_dirs(user_config.picker_ignored_dirs);
    app.set_line_numbers_visible(main_line_numbers);
    app.set_code_line_numbers(code_line_numbers);
    app.set_keep_soft_breaks(keep_soft_breaks_pref);
    app.set_plain_text_file(plain_text_file);
    app.set_scroll_with_enter(user_config.scroll_with_enter.unwrap_or(false));
    app.set_mouse_capture(!no_mouse);
    app.set_config_warning(config_warning);
    if let Some(dir) = dir_arg {
        app.set_dir_arg(dir);
    }
    if let Some(dir) = open_browser_picker_dir {
        app.queue_file_picker(dir);
    }
    if let Some(dir) = open_fuzzy_picker_dir {
        app.queue_fuzzy_file_picker_with_query(dir, fuzzy_initial_query.take());
    }
    if open_history_picker {
        app.queue_history_picker();
    }

    if let Some(n) = effective_file_history_length {
        if let Some(fp) = app.filepath() {
            app::history::record_open(fp.to_path_buf(), n as usize);
        }
    }
    runtime::debug_log(
        debug_input,
        &format!(
            "main app_ready pending_picker={} picker_loading={}",
            app.has_pending_picker(),
            app.is_picker_loading()
        ),
    );

    let mut stdout = io::stdout();
    terminal::set_tab_title(app.title_filename(), app.tab_title_max_filename_len());
    runtime::debug_log(debug_input, "terminal enter start");
    let mut session = TerminalSession::enter(&mut stdout, app.is_mouse_capture_enabled())?;
    runtime::debug_log(debug_input, "terminal enter done");
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;
    runtime::debug_log(debug_input, "terminal new done");
    terminal.backend_mut().clear_region(ClearType::All)?;
    runtime::debug_log(debug_input, "terminal clear done");
    let initial_draw_result = (|| -> Result<()> {
        let area = terminal.size()?;
        runtime::debug_log(
            debug_input,
            &format!(
                "initial_draw size width={} height={}",
                area.width, area.height
            ),
        );
        runtime::prepare_initial_picker_state(area.width, &mut app, ss, &ts)?;
        runtime::debug_log(debug_input, "initial_draw draw start");
        terminal.draw(|f| render::ui(f, &mut app))?;
        runtime::debug_log(debug_input, "initial_draw draw done");
        session.finish_initial_draw(&mut terminal)?;
        runtime::debug_log(debug_input, "initial_draw sync end done");
        Ok(())
    })();
    let run_result = match initial_draw_result {
        Ok(()) => {
            runtime::debug_log(debug_input, "run loop start");
            run(&mut terminal, &mut app, ss, &ts, true)
        }
        Err(err) => Err(err),
    };
    runtime::debug_log(debug_input, "run loop end");
    let restore_result = session.restore(&mut terminal);
    finish_with_restore(run_result, restore_result)
}
