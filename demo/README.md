# leaf - Features Demo

**leaf** is a terminal-based Markdown previewer with syntax highlighting, LaTeX rendering, Mermaid diagrams, a Git diff viewer, theme support, and interactive navigation.

## Interactive Features

### Watch Mode

**leaf** can monitor your file for changes and automatically reload the preview. The status bar shows a "reloaded" flash indicator when the file is updated. Scroll position is preserved across reloads.

- Press `w` or `Ctrl+W` to toggle watch mode
- Press `r` or `Ctrl+R` to manually reload the file
- Use `--watch` flag on startup: `leaf --watch file.md`

Source: [demo-watch-mode.md](sources/demo-watch-mode.md)

![Watch Mode](images/demo-watch-mode.png)

### Open in Editor

Quickly open the current file in your preferred external editor without leaving **leaf**. When you return, the file is automatically reloaded with the latest changes.

- Press `Ctrl+E` to open in the configured editor
- Press `Shift+E` to pick an editor (nano, vim, nvim, hx, code, subl, emacs, and more)
- Use `--editor` flag on startup: `leaf --editor vim file.md`
- Add `{$line}` in the `editor` setting to open at the visible line: `editor = 'nvim +{$line}'`

Source: [demo-open-editor.md](sources/demo-open-editor.md)

![Open in Editor](images/demo-open-editor.png)

### File Picker

Browse and open Markdown files without leaving **leaf**. Two modes are available: a fuzzy finder for quick search by filename, and a directory browser for navigating the file tree.

- Press `Ctrl+P` for fuzzy file picker
- Press `Shift+P` for directory browser
- Use `--picker` flag on startup: `leaf --picker`
- Start with a filter: `leaf keyword` or `leaf --fuzzy keyword`

Source: [demo-file-picker.md](sources/demo-file-picker.md)

![File Picker](images/demo-file-picker.png)

### File History

Reopen recent files from a picker, most recent first. History is disabled by default: set `file-history-length` in `config.toml` to enable it.

- Press `Ctrl+H` to open the history picker
- Use `--history` flag on startup: `leaf --history`
- Use `leaf --last` to reopen the most recent file

Source: [demo-file-history.md](sources/demo-file-history.md)

![File History](images/demo-file-history.png)

### Table of Contents

A sidebar displays the document's heading structure for quick navigation. **leaf** intelligently normalizes heading levels and highlights the currently visible section.

- Press `t` to toggle the TOC sidebar
- Press `1-9` to jump directly to a heading, `0` then `1-9` to count from the end
- Press `Shift+J`/`Shift+K` to move in the sidebar, `<`/`>` to resize it
- Click on an entry to jump to it

Source: [demo-toc-sidebar.md](sources/demo-toc-sidebar.md)

![Table of Contents](images/demo-toc-sidebar.png)

### Search

Full-text search with visual highlighting of all matches. Navigate between results with match counter feedback in the status bar.

- Press `/` or `Ctrl+F` to start searching
- Press `n` to jump to next match
- Press `Shift+N` to jump to previous match

Source: [demo-search.md](sources/demo-search.md)

![Search](images/demo-search.png)

### Line Numbers & Go to Line

Number the lines of the document and jump to any of them.

- Press `Shift+L` to toggle line numbers
- Press `Ctrl+L` or `:` then type a number, and `Enter` to jump
- Set `main-line-numbers = true` to always show them

Source: [demo-goto-line.md](sources/demo-goto-line.md)

![Line Numbers & Go to Line](images/demo-goto-line.png)

### Links

Open or copy links with the mouse or the keyboard. The address of the focused link is shown in the status bar.

- Press `x` / `Shift+X` to focus the next / previous link
- Press `Ctrl+O` to open the focused link, `Enter` to copy it
- `Ctrl+Click` to open, double-click to copy

Source: [demo-links.md](sources/demo-links.md)

![Links](images/demo-links.png)

### Copy Code Blocks

Focus a code block and copy its content, without the frame or the line numbers.

- Press `y` or `c` to focus the next block, `Shift+Y` or `Shift+C` for the previous one
- Press `Enter` to copy the focused block
- Press `Ctrl+Y` to copy the first visible block, or double-click on any block

Source: [demo-code-copy.md](sources/demo-code-copy.md)

![Copy Code Blocks](images/demo-code-copy.png)

### File Path

Show and copy the path of the current file.

- Press `p` to open the popup
- Press `Shift+R` to copy the relative path, `Shift+A` to copy the absolute path

Source: [demo-path-copy.md](sources/demo-path-copy.md)

![File Path](images/demo-path-copy.png)

### Navigation

Navigate documents with keyboard shortcuts or mouse. The scrollbar on the right supports click and drag for quick positioning.

- `j`/`k` or arrow keys: scroll line by line
- `d`/`u`, `f`/`b`, Space or PageDown/PageUp: scroll by page (distance set with `page-scroll-size`)
- `g`/`Shift+G` or Home/End: jump to top/bottom
- Mouse wheel: scroll 3 lines per tick
- Scrollbar: click and drag for fast navigation

Source: [demo-navigation.md](sources/demo-navigation.md)

![Navigation](images/demo-navigation.png)

### Git Diff Viewer

Read Git diffs with syntax highlighting, a unified or side-by-side layout, a file tree, and before/after previews.

- `leaf --diff`: working tree changes, `leaf --diff cached`: staged changes
- `leaf --diff main..feature`: compare two refs
- `leaf changes.patch` or `git show HEAD | leaf`: open a patch
- Press `n` / `Shift+N` to change file, `v` to change layout, `t` for the file tree, `p` for the preview

Source: [demo-git-diff.patch](sources/demo-git-diff.patch)

![Git Diff Viewer](images/demo-git-diff.png)

![Git Diff Viewer, split layout](images/demo-git-diff-split.png)

**And also:**
- **Auto-update**: run `leaf --update` to check and install the latest version from GitHub with SHA256 verification
- **Stdin support**: pipe Markdown directly with `echo '# Hello' | leaf` (up to 8 MB)
- **Status bar**: displays filename, watch indicator, search status, and scroll percentage
- **Help modal**: press `?` to view all keyboard shortcuts organized by category
- **Text copy**: double-click to copy a word, `Ctrl+Double-Click` to copy a line
- **Mouse capture**: press `Shift+M` to let the terminal handle the mouse and text selection

## Markdown Rendering

### LaTeX / Math

**leaf** renders mathematical formulas directly in the terminal — a rare feature for a terminal viewer. Inline math with `$...$` and display math with `$$...$$` are converted to Unicode symbols.

Supported: fractions, superscripts, subscripts, Greek letters, roots, and more. Code blocks with `latex` or `tex` language are also rendered.

Source: [demo-latex-render.md](sources/demo-latex-render.md)

![LaTeX Rendering](images/demo-latex-render.png)

### Mermaid Diagrams

**leaf** renders Mermaid diagrams as visual ASCII art directly in the terminal. Flowcharts, sequence diagrams, and pie charts are converted from their text definitions into box-drawing representations. Unsupported diagram types fall back to syntax-colored source display.

Source: [demo-mermaid-render.md](sources/demo-mermaid-render.md)

![Mermaid Diagrams](images/demo-mermaid-render.png)

### Code Blocks with Syntax Highlighting

Fenced code blocks are displayed in a decorative frame with language label and line numbers. Syntax highlighting supports 40+ languages (Rust, Python, JavaScript, TypeScript, Go, C/C++, Java, and more) via the syntect library.

Code blocks adapt to the terminal width with intelligent wrapping.

Source: [demo-code-syntax.md](sources/demo-code-syntax.md)

![Code Blocks](images/demo-code-syntax.png)

### Tables

Markdown tables are rendered with Unicode box-drawing borders and column alignment (left, center, right). Cells support inline code and LaTeX math. Tables adapt to the available terminal width.

Source: [demo-table-render.md](sources/demo-table-render.md)

![Tables](images/demo-table-render.png)

### Callouts

GitHub alerts and Obsidian callouts are rendered with an icon and a color for each type. Titles can be customized, and callouts can be nested.

Source: [demo-callouts.md](sources/demo-callouts.md)

![Callouts](images/demo-callouts.png)

### Task Lists

GitHub task lists are rendered with checkboxes, at any level.

Source: [demo-task-list.md](sources/demo-task-list.md)

![Task Lists](images/demo-task-list.png)

### Highlight & HTML Tags

Text can be highlighted with `==text==`. Common HTML tags are rendered with their style: `<b>`, `<i>`, `<s>`, `<u>`, `<mark>`, `<code>`, and `<br>`.

Source: [demo-inline-html.md](sources/demo-inline-html.md)

![Highlight & HTML Tags](images/demo-inline-html.png)

### Footnotes

References are shown as superscript numbers, and the notes are collected at the end of the document.

Source: [demo-footnotes.md](sources/demo-footnotes.md)

![Footnotes](images/demo-footnotes.png)

### Definition Lists

A term followed by lines starting with `:` is rendered as a definition list.

Source: [demo-definition-list.md](sources/demo-definition-list.md)

![Definition Lists](images/demo-definition-list.png)

### Frontmatter

YAML metadata at the top of a file is rendered as a full-width table: horizontal for few keys, vertical for 5 or more.

Source: [demo-frontmatter.md](sources/demo-frontmatter.md)

![Frontmatter](images/demo-frontmatter.png)

### Soft Breaks

Single line breaks inside a paragraph are kept by default. Join them to wrap the text again to the width of the terminal.

- Press `Shift+B` to toggle soft breaks
- Set `keep-soft-breaks = false` to always join them

Source: [demo-soft-breaks.md](sources/demo-soft-breaks.md)

![Soft Breaks, kept](images/demo-soft-breaks.png)

![Soft Breaks, joined](images/demo-soft-breaks-joined.png)

**And also:**
- **Blockquotes**: multi-level nesting with vertical markers, italic text, can contain lists and code
- **Nested lists**: Unicode bullets per level (bullet, circle, triangle), distinct colors, ordered lists with numbering
- **Headings**: H1 underlined with double lines, H2 with single lines, H3 bold, H4+ with distinct colors
- **Inline formatting**: **bold**, *italic*, ~~strikethrough~~, `inline code`, links with a `#` prefix

## Themes and Configuration

### Theme Picker

Choose from 4 built-in themes with live preview as you navigate. Each theme applies to the UI, Markdown elements, and syntax highlighting simultaneously.

- Press `Shift+T` to open the theme picker
- Available themes: Arctic, Forest, Ocean Dark, Solarized Dark
- Press `Esc` to cancel and restore the original theme
- Use `--theme` flag on startup: `leaf --theme forest file.md`

Source: [demo-theme-picker.md](sources/demo-theme-picker.md)

![Theme Picker](images/demo-theme-picker.png)

### Custom Themes

Create a TOML file that inherits from a built-in theme and overrides some colors. This example uses [gruvbox.toml](../gruvbox.toml).

- Use `--theme` with a file: `leaf --theme gruvbox.toml file.md`
- Or save it in `~/.config/leaf/themes/` and use its name: `leaf --theme gruvbox file.md`

Source: [demo-custom-theme.md](sources/demo-custom-theme.md)

![Custom Themes](images/demo-custom-theme.png)

### Configuration

Set your defaults in `config.toml`: theme, editor, content width, sidebar, line numbers, list bullets, scrollbar, and more. See [config.toml](../config.toml) for all settings.

- `leaf --config`: open the configuration file in your editor
- `leaf --config reset`: restore the defaults

Source: [demo-configuration.md](sources/demo-configuration.md)

![Configuration](images/demo-configuration.png)

## Command Line

### Inline Mode

Render Markdown directly to stdout, without the interactive interface.

- `leaf --inline file.md`: print with colors
- `leaf --inline plain file.md`: print without colors
- `leaf --inline ansi:60 file.md`: force colors and a width
- As an fzf preview: `fzf --preview 'leaf --inline ansi {}'`

Source: [demo-inline-mode.md](sources/demo-inline-mode.md)

![Inline Mode](images/demo-inline-mode.png)

### Extra File Types

Open any file from the command line. Code files get syntax highlighting, text files are rendered as Markdown.

- Open a file: `leaf main.py`
- List more types in the file picker: `extras = ["txt", "py", "json"]`

Source: [demo-extra-files.py](sources/demo-extra-files.py)

![Extra File Types](images/demo-extra-files.png)

**And also:**
- **Shell completions**: run `leaf --auto-complete` for bash, zsh, fish, Nushell, and PowerShell
- **Content width**: limit it with `leaf --width 100 file.md`
- **Directories**: `leaf docs/` opens the file picker in a folder
