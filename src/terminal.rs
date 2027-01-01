use anyhow::Result;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, BeginSynchronizedUpdate, EndSynchronizedUpdate,
        EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io::{self, Write};
use std::path::Path;

pub(crate) fn format_tab_title_filename(filename: &str, max_len: usize) -> String {
    if filename.len() <= max_len || filename.chars().count() <= max_len {
        return filename.to_string();
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    let keep = max_len
        .saturating_sub(3)
        .saturating_sub(ext.chars().count());
    let prefix: String = filename.chars().take(keep).collect();
    format!("{prefix}...{ext}")
}

fn format_tab_title(filename: Option<&str>, tab_title_length: Option<i32>) -> String {
    if tab_title_length == Some(0) {
        return "leaf".to_string();
    }

    let Some(name) = filename.filter(|name| !name.is_empty()) else {
        return "leaf".to_string();
    };
    let display = tab_title_length
        .and_then(crate::tab_title_n_to_max_filename_len)
        .map(|max_len| format_tab_title_filename(name, max_len))
        .unwrap_or_else(|| name.to_string());
    format!("leaf: {display}")
}

pub(crate) fn set_tab_title(filename: Option<&str>, tab_title_length: Option<i32>) {
    let title = format_tab_title(filename, tab_title_length);
    let mut stdout = io::stdout();
    let _ = write!(stdout, "\x1b]0;{title}\x07");
    let _ = stdout.flush();
}

pub(crate) struct TerminalSession {
    raw_enabled: bool,
    screen_enabled: bool,
    synchronized_update: bool,
    alternate_screen_enabled: bool,
    mouse_capture_cleanup_needed: bool,
}

fn configure_mouse_capture<W: Write>(writer: &mut W, enabled: bool) -> io::Result<()> {
    if enabled {
        execute!(writer, EnableMouseCapture)
    } else {
        execute!(writer, DisableMouseCapture)
    }
}

pub(crate) fn cleanup_terminal_state<F, G>(
    screen_enabled: &mut bool,
    raw_enabled: &mut bool,
    mut leave_screen: F,
    mut disable_raw: G,
) -> Result<()>
where
    F: FnMut() -> Result<()>,
    G: FnMut() -> Result<()>,
{
    let mut error = None;

    if *screen_enabled {
        if let Err(err) = leave_screen() {
            error = Some(err);
        }
        *screen_enabled = false;
    }

    if *raw_enabled {
        if let Err(err) = disable_raw() {
            if error.is_none() {
                error = Some(err);
            }
        }
        *raw_enabled = false;
    }

    if let Some(err) = error {
        Err(err)
    } else {
        Ok(())
    }
}

impl TerminalSession {
    pub(crate) fn enter(stdout: &mut io::Stdout, mouse_capture: bool) -> Result<Self> {
        enable_raw_mode()?;
        let mut session = Self {
            raw_enabled: true,
            screen_enabled: false,
            synchronized_update: false,
            alternate_screen_enabled: false,
            mouse_capture_cleanup_needed: false,
        };
        execute!(stdout, BeginSynchronizedUpdate)?;
        session.synchronized_update = true;
        execute!(stdout, EnterAlternateScreen)?;
        session.screen_enabled = true;
        session.alternate_screen_enabled = true;
        // Shift+M can turn capture on later, so always turn it off on exit.
        session.mouse_capture_cleanup_needed = true;
        configure_mouse_capture(stdout, mouse_capture)?;
        Ok(session)
    }

    pub(crate) fn finish_initial_draw(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        if self.synchronized_update {
            execute!(terminal.backend_mut(), EndSynchronizedUpdate)?;
            self.synchronized_update = false;
        }
        Ok(())
    }

    pub(crate) fn suspend(stdout: &mut io::Stdout, mouse_capture: bool) -> Result<()> {
        if mouse_capture {
            execute!(stdout, DisableMouseCapture, LeaveAlternateScreen)?;
        } else {
            execute!(stdout, LeaveAlternateScreen)?;
        }
        disable_raw_mode()?;
        Ok(())
    }

    pub(crate) fn resume(stdout: &mut io::Stdout, mouse_capture: bool) -> Result<()> {
        enable_raw_mode()?;
        if mouse_capture {
            let _ = execute!(stdout, EnterAlternateScreen, EnableMouseCapture);
        } else {
            let _ = execute!(stdout, EnterAlternateScreen);
        }
        Ok(())
    }

    #[cfg(unix)]
    pub(crate) fn suspend_job(
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        mouse_capture: bool,
    ) -> Result<()> {
        use nix::{
            sys::signal::{kill, Signal},
            unistd::Pid,
        };

        let mut stdout = io::stdout();
        Self::suspend(&mut stdout, mouse_capture)?;
        terminal.show_cursor()?;
        // Stop the whole job, as the terminal would for a cooked-mode Ctrl-Z.
        kill(Pid::from_raw(0), Signal::SIGTSTP)?;

        // After `bg`, re-entering raw mode raises SIGTTOU, which stops us again
        // until `fg`, before anything is drawn.
        Self::resume(&mut stdout, mouse_capture)?;
        // Resize resets the render buffers without querying the cursor position.
        let size = terminal.size()?;
        terminal.resize(ratatui::layout::Rect::new(0, 0, size.width, size.height))?;
        Ok(())
    }

    pub(crate) fn restore(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        if self.synchronized_update {
            execute!(terminal.backend_mut(), EndSynchronizedUpdate)?;
            self.synchronized_update = false;
        }
        if self.mouse_capture_cleanup_needed {
            execute!(terminal.backend_mut(), DisableMouseCapture)?;
            self.mouse_capture_cleanup_needed = false;
        }
        let alternate_screen_enabled = self.alternate_screen_enabled;
        cleanup_terminal_state(
            &mut self.screen_enabled,
            &mut self.raw_enabled,
            || {
                if alternate_screen_enabled {
                    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                }
                Ok(())
            },
            || {
                disable_raw_mode()?;
                Ok(())
            },
        )?;
        terminal.show_cursor()?;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if self.synchronized_update {
            let mut stdout = io::stdout();
            let _ = execute!(stdout, EndSynchronizedUpdate);
            self.synchronized_update = false;
        }
        if self.mouse_capture_cleanup_needed {
            let mut stdout = io::stdout();
            let _ = execute!(stdout, DisableMouseCapture);
            self.mouse_capture_cleanup_needed = false;
        }
        let alternate_screen_enabled = self.alternate_screen_enabled;
        let _ = cleanup_terminal_state(
            &mut self.screen_enabled,
            &mut self.raw_enabled,
            || {
                let mut stdout = io::stdout();
                if alternate_screen_enabled {
                    execute!(stdout, LeaveAlternateScreen)?;
                }
                Ok(())
            },
            || {
                disable_raw_mode()?;
                Ok(())
            },
        );
    }
}

pub(crate) fn finish_with_restore(
    run_result: Result<()>,
    restore_result: Result<()>,
) -> Result<()> {
    match (run_result, restore_result) {
        (Err(run_err), Err(restore_err)) => {
            Err(run_err.context(format!("terminal restore also failed: {restore_err}")))
        }
        (Err(run_err), Ok(())) => Err(run_err),
        (Ok(()), Err(restore_err)) => Err(restore_err),
        (Ok(()), Ok(())) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: usize = 15;

    #[test]
    fn configure_mouse_capture_disables_existing_capture_when_disabled() {
        let mut actual = Vec::new();
        configure_mouse_capture(&mut actual, false).unwrap();

        let mut expected = Vec::new();
        execute!(expected, DisableMouseCapture).unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn format_tab_title_filename_short_unchanged() {
        assert_eq!(format_tab_title_filename("readme.md", MAX), "readme.md");
        assert_eq!(
            format_tab_title_filename("notes-2026.md", MAX),
            "notes-2026.md"
        );
        assert_eq!(format_tab_title_filename("script.rs", MAX), "script.rs");
        assert_eq!(format_tab_title_filename("stdin", MAX), "stdin");
        assert_eq!(format_tab_title_filename("README", MAX), "README");
        assert_eq!(format_tab_title_filename(".gitignore", MAX), ".gitignore");
        assert_eq!(format_tab_title_filename(".env", MAX), ".env");
    }

    #[test]
    fn format_tab_title_filename_at_limit_unchanged() {
        let name = "abcdefghijklmno";
        assert_eq!(name.chars().count(), MAX);
        assert_eq!(format_tab_title_filename(name, MAX), name);
    }

    #[test]
    fn format_tab_title_filename_truncates_with_extension() {
        assert_eq!(
            format_tab_title_filename("chapitre-1-introduction.md", MAX),
            "chapitre-1...md"
        );
        assert_eq!(
            format_tab_title_filename("verylongfilename.markdown", MAX),
            "very...markdown"
        );
    }

    #[test]
    fn format_tab_title_filename_md_output_is_exactly_max_len() {
        let out = format_tab_title_filename("chapitre-1-introduction.md", MAX);
        assert_eq!(out.chars().count(), MAX);
    }

    #[test]
    fn format_tab_title_filename_truncates_without_extension() {
        assert_eq!(
            format_tab_title_filename("verylongfilenamewithoutextension", MAX),
            "verylongfile..."
        );
    }

    #[test]
    fn format_tab_title_filename_utf8_boundary_safe() {
        let name = "résumé-tres-long-fichier.md";
        let out = format_tab_title_filename(name, MAX);
        assert!(out.ends_with("...md"));
        assert!(out.chars().count() <= MAX);
    }

    #[test]
    fn format_tab_title_zero_hides_filename() {
        assert_eq!(format_tab_title(Some("readme.md"), Some(0)), "leaf");
    }

    #[test]
    fn format_tab_title_keeps_existing_full_title_behavior() {
        assert_eq!(
            format_tab_title(Some("readme.md"), Some(-1)),
            "leaf: readme.md"
        );
        assert_eq!(format_tab_title(None, None), "leaf");
    }

    #[test]
    fn format_tab_title_respects_total_length_limit() {
        let title = format_tab_title(Some("verylongfilename.markdown"), Some(20));
        assert_eq!(title, "leaf: ver...markdown");
        assert_eq!(title.chars().count(), 20);
    }
}
