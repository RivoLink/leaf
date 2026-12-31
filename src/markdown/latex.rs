use std::{cell::Cell, panic, sync::Once};
use unicode_width::UnicodeWidthStr;

use super::width::{display_width, iter_cluster_widths};

const BMATRIX_BEGIN: &str = r"\begin{bmatrix}";
const BMATRIX_END: &str = r"\end{bmatrix}";
const LATEX_OPERATOR_COMMANDS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "arccot", "arcsec",
    "arccsc", "sinh", "cosh", "tanh", "coth", "sech", "csch", "log", "ln", "exp", "lim", "min",
    "max",
];

pub(crate) fn to_unicode(text: &str) -> String {
    let operators_replaced = replace_operator_commands(text);
    let paired = mark_unmappable_script_pairs(&operators_replaced);
    let preprocessed = strip_command_spaces(&paired);
    let converted = replace_or_keep(&preprocessed);
    postprocess(&converted)
}

pub(super) fn render_bmatrix(text: &str, max_width: usize) -> Option<String> {
    let (prefix, body, suffix) = extract_bmatrix(text)?;
    let rows = parse_bmatrix_rows(body)?;

    let prefix = to_unicode(prefix.trim()).trim().to_string();
    let suffix = to_unicode(suffix.trim()).trim().to_string();
    if prefix.contains('\n') || suffix.contains('\n') {
        return None;
    }

    let prefix_width = if prefix.is_empty() {
        0
    } else {
        display_width(&prefix) + 1
    };
    let suffix_width = if suffix.is_empty() {
        0
    } else {
        display_width(&suffix) + 1
    };
    let matrix_width = max_width.checked_sub(prefix_width + suffix_width)?;
    let column_count = rows.first()?.len();
    let cell_width = matrix_width.checked_sub(2 * display_width("⎡") + column_count + 1)?;
    let layout = wrap_bmatrix_rows(&rows, cell_width)?;

    render_wrapped_bmatrix(&prefix, &suffix, max_width, layout)
}

fn parse_bmatrix_rows(body: &str) -> Option<Vec<Vec<String>>> {
    let mut raw_rows = split_matrix_parts(body.trim(), MatrixSeparator::Row)?;
    while raw_rows.last().is_some_and(|row| row.trim().is_empty()) {
        raw_rows.pop();
    }
    if raw_rows.is_empty() {
        return None;
    }

    let mut rows = Vec::with_capacity(raw_rows.len());
    for raw_row in raw_rows {
        let raw_cells = split_matrix_parts(raw_row, MatrixSeparator::Cell)?;
        rows.push(
            raw_cells
                .into_iter()
                .map(|cell| to_unicode(cell.trim()))
                .collect::<Vec<_>>(),
        );
    }

    let column_count = rows.iter().map(Vec::len).max()?;
    for row in &mut rows {
        row.resize(column_count, String::new());
    }
    Some(rows)
}

struct BmatrixLayout {
    column_widths: Vec<usize>,
    rows: Vec<Vec<Vec<String>>>,
}

fn wrap_bmatrix_rows(rows: &[Vec<String>], cell_width: usize) -> Option<BmatrixLayout> {
    let column_count = rows.first()?.len();
    let natural_widths: Vec<usize> = (0..column_count)
        .map(|column| {
            rows.iter()
                .map(|row| display_width(&row[column]))
                .max()
                .unwrap_or(0)
        })
        .collect();
    let column_widths = allocate_column_widths(&natural_widths, cell_width)?;
    let wrapped_rows: Vec<Vec<Vec<String>>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .zip(&column_widths)
                .map(|(cell, width)| wrap_matrix_cell(cell, *width))
                .collect::<Option<Vec<_>>>()
        })
        .collect::<Option<_>>()?;
    Some(BmatrixLayout {
        column_widths,
        rows: wrapped_rows,
    })
}

fn render_wrapped_bmatrix(
    prefix: &str,
    suffix: &str,
    max_width: usize,
    layout: BmatrixLayout,
) -> Option<String> {
    let column_count = layout.column_widths.len();
    let row_heights: Vec<usize> = layout
        .rows
        .iter()
        .map(|row| row.iter().map(Vec::len).max().unwrap_or(1))
        .collect();
    let total_lines: usize = row_heights.iter().sum();
    let indent_width = if prefix.is_empty() {
        0
    } else {
        display_width(prefix) + 1
    };
    let indent = " ".repeat(indent_width);
    let mut rendered = String::new();
    let mut line_index = 0;

    for (row_index, (row, height)) in layout.rows.iter().zip(&row_heights).enumerate() {
        for cell_line in 0..*height {
            if !rendered.is_empty() {
                rendered.push('\n');
            }
            let line_start = rendered.len();
            if row_index == 0 && cell_line == 0 {
                rendered.push_str(prefix);
                if !prefix.is_empty() {
                    rendered.push(' ');
                }
            } else {
                rendered.push_str(&indent);
            }

            let (left_bracket, right_bracket) = bmatrix_brackets(line_index, total_lines);
            rendered.push_str(left_bracket);
            rendered.push(' ');
            for (column, (cell, width)) in row.iter().zip(&layout.column_widths).enumerate() {
                let value = cell.get(cell_line).map_or("", String::as_str);
                let padding = width.saturating_sub(display_width(value));
                let left_padding = padding / 2;
                rendered.push_str(&" ".repeat(left_padding));
                rendered.push_str(value);
                rendered.push_str(&" ".repeat(padding - left_padding));
                if column + 1 < column_count {
                    rendered.push(' ');
                }
            }
            rendered.push(' ');
            rendered.push_str(right_bracket);
            if row_index + 1 == layout.rows.len() && cell_line + 1 == *height && !suffix.is_empty()
            {
                rendered.push(' ');
                rendered.push_str(suffix);
            }

            if display_width(&rendered[line_start..]) > max_width {
                return None;
            }
            line_index += 1;
        }
    }

    Some(rendered)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MatrixSeparator {
    Row,
    Cell,
}

fn extract_bmatrix(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.find(BMATRIX_BEGIN)?;
    let body_start = start + BMATRIX_BEGIN.len();
    let remaining = &text[body_start..];
    let end = find_bmatrix_end(remaining)?;
    let suffix_start = end + BMATRIX_END.len();
    let body = &remaining[..end];
    let suffix = &remaining[suffix_start..];
    if body.contains(BMATRIX_BEGIN) || suffix.contains(BMATRIX_BEGIN) {
        return None;
    }
    Some((&text[..start], body, suffix))
}

fn find_bmatrix_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let end = BMATRIX_END.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;

    while i < bytes.len() {
        if depth == 0 && bytes[i..].starts_with(end) {
            return Some(i);
        }
        if bytes[i] == b'\\' {
            if bytes
                .get(i + 1)
                .is_some_and(|next| matches!(next, b'{' | b'}'))
            {
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        match bytes[i] {
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            b'}' => return None,
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_matrix_parts(input: &str, separator: MatrixSeparator) -> Option<Vec<&str>> {
    let bytes = input.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' {
            if bytes
                .get(i + 1)
                .is_some_and(|next| matches!(next, b'&' | b'{' | b'}'))
            {
                i += 2;
                continue;
            }
            if separator == MatrixSeparator::Row && depth == 0 && bytes.get(i + 1) == Some(&b'\\') {
                parts.push(&input[start..i]);
                i += 2;
                start = i;
                continue;
            }
            i += 1;
            continue;
        }

        match bytes[i] {
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            b'}' => return None,
            b'&' if separator == MatrixSeparator::Cell && depth == 0 => {
                parts.push(&input[start..i]);
                i += 1;
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    parts.push(&input[start..]);
    Some(parts)
}

fn allocate_column_widths(natural_widths: &[usize], available_width: usize) -> Option<Vec<usize>> {
    if natural_widths.is_empty() || natural_widths.len() > available_width {
        return None;
    }

    let mut widths = vec![1; natural_widths.len()];
    let mut remaining = available_width - widths.len();
    while remaining > 0 {
        let next = (0..natural_widths.len())
            .filter(|&column| widths[column] < natural_widths[column])
            .max_by_key(|&column| natural_widths[column] - widths[column]);
        let Some(column) = next else {
            break;
        };
        widths[column] += 1;
        remaining -= 1;
    }
    Some(widths)
}

fn wrap_matrix_cell(text: &str, width: usize) -> Option<Vec<String>> {
    if width == 0 {
        return None;
    }

    let mut lines = Vec::new();
    let mut line = String::new();
    let mut line_width = 0usize;
    for word in text.split_whitespace() {
        let word_width = display_width(word);
        if word_width <= width {
            let separator_width = usize::from(line_width > 0);
            if line_width + separator_width + word_width > width {
                lines.push(std::mem::take(&mut line));
                line_width = 0;
            }
            if line_width > 0 {
                line.push(' ');
                line_width += 1;
            }
            line.push_str(word);
            line_width += word_width;
            continue;
        }

        if line_width > 0 {
            lines.push(std::mem::take(&mut line));
            line_width = 0;
        }
        for (cluster, cluster_width) in iter_cluster_widths(word) {
            if cluster_width > width {
                return None;
            }
            if line_width + cluster_width > width {
                lines.push(std::mem::take(&mut line));
                line_width = 0;
            }
            line.push_str(cluster);
            line_width += cluster_width;
        }
        if line_width > 0 {
            lines.push(std::mem::take(&mut line));
            line_width = 0;
        }
    }
    if line_width > 0 || lines.is_empty() {
        lines.push(line);
    }
    Some(lines)
}

fn bmatrix_brackets(line: usize, total_lines: usize) -> (&'static str, &'static str) {
    if total_lines == 1 {
        ("[", "]")
    } else if line == 0 {
        ("⎡", "⎤")
    } else if line + 1 == total_lines {
        ("⎣", "⎦")
    } else {
        ("⎢", "⎥")
    }
}

// unicodeit 0.2 panics on certain inputs (e.g. \not\\h)
fn replace_or_keep(text: &str) -> String {
    thread_local! {
        static SILENCE_PANIC: Cell<bool> = const { Cell::new(false) };
    }
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !SILENCE_PANIC.get() {
                previous(info);
            }
        }));
    });

    SILENCE_PANIC.set(true);
    let result = panic::catch_unwind(|| unicodeit::replace(text));
    SILENCE_PANIC.set(false);
    result.unwrap_or_else(|_| text.to_string())
}

fn strip_command_spaces(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if chars[i] == '\\' && i + 1 < len && chars[i + 1].is_ascii_alphabetic() {
            let cmd_start = i + 1;
            let mut cmd_end = cmd_start;
            while cmd_end < len && chars[cmd_end].is_ascii_alphabetic() {
                cmd_end += 1;
            }
            let cmd = &chars[cmd_start..cmd_end];
            let is_left = cmd == ['l', 'e', 'f', 't'];

            if is_left || cmd == ['r', 'i', 'g', 'h', 't'] {
                if !is_left && result.ends_with(' ') {
                    result.pop();
                }
                i = cmd_end;
                if i < len && chars[i] == '.' {
                    i += 1;
                } else if is_left && i < len {
                    result.push(chars[i]);
                    i += 1;
                    if i < len && chars[i - 1] == '\\' && !chars[i].is_ascii_alphabetic() {
                        result.push(chars[i]);
                        i += 1;
                    }
                    if i < len && chars[i] == ' ' {
                        i += 1;
                    }
                }
                continue;
            }

            result.push('\\');
            for c in &chars[cmd_start..cmd_end] {
                result.push(*c);
            }
            i = cmd_end;
            if i < len && chars[i] == ' ' {
                let next = chars.get(i + 1).copied().unwrap_or(' ');
                let is_binop = cmd == ['c', 'd', 'o', 't']
                    || cmd == ['t', 'i', 'm', 'e', 's']
                    || cmd == ['d', 'i', 'v']
                    || cmd == ['p', 'm']
                    || cmd == ['m', 'p']
                    || cmd == ['i', 'n']
                    || cmd == ['c', 'a', 'p']
                    || cmd == ['c', 'u', 'p'];
                if !is_binop && (next.is_ascii_alphabetic() || next == '\\' || next == '{') {
                    i += 1;
                }
            }
            continue;
        }
        result.push(chars[i]);
        i += 1;
    }

    result
}

fn replace_operator_commands(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < input.len() {
        if input[i..].starts_with(r"\text{") {
            let brace_start = i + 6;
            if let Some((_, end)) = read_brace_group(input, brace_start) {
                result.push_str(&input[i..end]);
                i = end;
                continue;
            }
        }

        if input[i..].starts_with(r"\\") {
            result.push_str(r"\\");
            i += 2;
            continue;
        }

        if let Some((operator, end)) = operator_command_at(input, i) {
            result.push_str(operator);
            i = end;
            continue;
        }

        let ch = input[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }

    result
}

fn operator_command_at(input: &str, start: usize) -> Option<(&str, usize)> {
    if !input[start..].starts_with('\\') {
        return None;
    }

    let command_start = start + 1;
    let command_end = input[command_start..]
        .find(|character: char| !character.is_ascii_alphabetic())
        .map_or(input.len(), |offset| command_start + offset);
    let command = &input[command_start..command_end];
    if !LATEX_OPERATOR_COMMANDS.contains(&command) {
        return None;
    }

    Some((command, command_end))
}

fn postprocess(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < input.len() {
        if input[i..].starts_with("\\text{") {
            let brace_start = i + 6;
            if let Some((content, end)) = read_brace_group(input, brace_start) {
                result.push_str(content.trim());
                i = end;
                continue;
            }
        }

        if input[i..].starts_with("\\begin{cases}") {
            let after = i + 13;
            if let Some(rel) = input[after..].find("\\end{cases}") {
                let body = &input[after..after + rel];
                let last_line = result.rsplit('\n').next().unwrap_or(&result);
                let pad = UnicodeWidthStr::width(last_line);
                result.push_str(&render_cases(body, pad));
                i = after + rel + 11;
                continue;
            }
        }

        if input[i..].starts_with("\\frac{") {
            if let Some((output, end)) = parse_frac(input, i) {
                result.push_str(&output);
                i = end;
                continue;
            }
            result.push_str("\\frac{");
            i += 6;
            continue;
        }

        if input[i..].starts_with("\\binom{") {
            if let Some((output, end)) = parse_binom(input, i) {
                result.push_str(&output);
                i = end;
                continue;
            }
        }

        if input[i..].starts_with("√{") {
            let brace_start = i + '√'.len_utf8() + 1;
            if let Some((group, end)) = read_brace_group(input, brace_start) {
                result.push('√');
                result.push('(');
                result.push_str(&postprocess(group));
                result.push(')');
                i = end;
                continue;
            }
        }

        if input[i..].starts_with("^{") {
            if let Some((output, end)) = convert_script(input, i + 2, ScriptKind::Superscript) {
                result.push_str(&output);
                i = end;
                continue;
            }
            result.push_str("^{");
            i += 2;
            continue;
        }

        if input[i..].starts_with("_{") {
            if let Some((output, end)) = convert_script(input, i + 2, ScriptKind::Subscript) {
                result.push_str(&output);
                i = end;
                continue;
            }
            result.push_str("_{");
            i += 2;
            continue;
        }

        if let Some((output, end)) = plain_script_at(input, i) {
            result.push_str(&output);
            i = end;
            continue;
        }

        let ch = input[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }

    result
}

fn parse_two_groups(
    input: &str,
    start: usize,
    prefix_len: usize,
) -> Option<(String, String, usize)> {
    let after = start + prefix_len;
    let (a, after_a) = read_brace_group(input, after)?;
    if after_a >= input.len() || input.as_bytes()[after_a] != b'{' {
        return None;
    }
    let (b, after_b) = read_brace_group(input, after_a + 1)?;
    Some((postprocess(a), postprocess(b), after_b))
}

fn parse_frac(input: &str, start: usize) -> Option<(String, usize)> {
    let (num, den, end) = parse_two_groups(input, start, 6)?;
    let mut out = String::new();
    wrap_if_multi(&mut out, &num);
    out.push('/');
    wrap_if_multi(&mut out, &den);
    Some((out, end))
}

fn parse_binom(input: &str, start: usize) -> Option<(String, usize)> {
    let (n, k, end) = parse_two_groups(input, start, 7)?;
    Some((format!("C({n},{k})"), end))
}

fn wrap_if_multi(out: &mut String, s: &str) {
    if s.chars().count() > 1 && s.contains(['+', '-', '−', '=', ' ', '<', '>', '/']) {
        out.push('(');
        out.push_str(s);
        out.push(')');
    } else {
        out.push_str(s);
    }
}

#[derive(Clone, Copy)]
enum ScriptKind {
    Superscript,
    Subscript,
}

impl ScriptKind {
    fn marker(self) -> char {
        match self {
            Self::Superscript => '^',
            Self::Subscript => '_',
        }
    }

    fn convert(self, ch: char) -> char {
        match self {
            Self::Superscript => to_superscript(ch),
            Self::Subscript => to_subscript(ch),
        }
    }
}

fn convert_script(input: &str, brace_start: usize, kind: ScriptKind) -> Option<(String, usize)> {
    let (group, end) = read_brace_group(input, brace_start)?;
    let group = postprocess(group);
    let mut mapped = String::with_capacity(group.len());
    for g in group.chars() {
        let m = kind.convert(g);
        if m == g && !g.is_ascii_digit() {
            return Some((format!("{}({group})", kind.marker()), end));
        }
        mapped.push(m);
    }
    Some((mapped, end))
}

// Stand-ins for `_` and `^` that neither unicodeit nor `postprocess` will map.
const PLAIN_SUBSCRIPT: char = '\u{E000}';
const PLAIN_SUPERSCRIPT: char = '\u{E001}';

fn plain_script(marker: char, body: &str) -> String {
    format!("{marker}({body})")
}

fn plain_script_at(input: &str, start: usize) -> Option<(String, usize)> {
    let stand_in = input[start..].chars().next()?;
    let marker = match stand_in {
        PLAIN_SUBSCRIPT => '_',
        PLAIN_SUPERSCRIPT => '^',
        _ => return None,
    };
    let brace_start = start + stand_in.len_utf8() + 1;
    let (group, end) = read_brace_group(input, brace_start)?;
    Some((plain_script(marker, &postprocess(group)), end))
}

/// Returns the marker, argument and end of the `_x`, `^{..}` or `^\name` at `start`.
fn script_argument(input: &str, start: usize) -> Option<(char, &str, usize)> {
    let marker = input[start..].chars().next()?;
    if !matches!(marker, '_' | '^') {
        return None;
    }
    let at = start + 1;
    let first = input[at..].chars().next()?;
    match first {
        '{' => {
            let (group, end) = read_brace_group(input, at + 1)?;
            Some((marker, group, end))
        }
        '\\' => {
            let len = input[at + 1..]
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(input.len() - at - 1);
            (len > 0).then(|| (marker, &input[at..at + 1 + len], at + 1 + len))
        }
        _ => {
            let end = at + first.len_utf8();
            Some((marker, &input[at..end], end))
        }
    }
}

/// Converts the script on its own to see whether its marker survives.
fn has_script_form(marker: char, argument: &str) -> bool {
    let script = strip_command_spaces(&format!("{marker}{{{argument}}}"));
    !postprocess(&replace_or_keep(&script)).contains(marker)
}

/// Keeps both limits of `_a^b` in the same style when either has no Unicode form.
fn mark_unmappable_script_pairs(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut i = 0;

    while i < input.len() {
        let escaped = result.ends_with('\\');
        if let Some((first, a, middle)) = script_argument(input, i).filter(|_| !escaped) {
            if let Some((second, b, end)) = script_argument(input, middle) {
                if first != second && !(has_script_form(first, a) && has_script_form(second, b)) {
                    for (marker, argument) in [(first, a), (second, b)] {
                        result.push(if marker == '_' {
                            PLAIN_SUBSCRIPT
                        } else {
                            PLAIN_SUPERSCRIPT
                        });
                        result.push_str(&format!("{{{argument}}}"));
                    }
                    i = end;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }

    result
}

fn read_brace_group(input: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = input.as_bytes();
    let mut depth: u32 = 1;
    let mut i = start;
    while i < bytes.len() && depth > 0 {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        if depth > 0 {
            i += 1;
        }
    }
    if depth == 0 {
        Some((&input[start..i], i + 1))
    } else {
        None
    }
}

fn render_cases(body: &str, prefix_width: usize) -> String {
    let rows: Vec<&str> = body
        .split("\\\\")
        .map(|r| r.trim())
        .filter(|r| !r.is_empty())
        .collect();

    if rows.is_empty() {
        return "{ }".to_string();
    }

    let parsed: Vec<(String, Option<String>)> = rows
        .iter()
        .map(|row| {
            let parts: Vec<&str> = row.splitn(2, '&').collect();
            let value = postprocess(parts[0].trim());
            let condition = parts.get(1).map(|p| postprocess(p.trim()));
            (value, condition)
        })
        .collect();

    let max_first_col = parsed
        .iter()
        .map(|(v, _)| UnicodeWidthStr::width(v.as_str()))
        .max()
        .unwrap_or(0);

    let padding = " ".repeat(prefix_width);
    let mut out = String::new();

    for (idx, (value, condition)) in parsed.iter().enumerate() {
        let brace = if parsed.len() == 1 {
            "{"
        } else if idx == 0 {
            "\u{23A7}"
        } else if idx == parsed.len() - 1 {
            "\u{23A9}"
        } else {
            "\u{23AA}"
        };

        if idx > 0 {
            out.push('\n');
            out.push_str(&padding);
        }
        out.push_str(brace);
        out.push(' ');
        out.push_str(value);

        if let Some(cond) = condition {
            let val_width = UnicodeWidthStr::width(value.as_str());
            let col_pad = max_first_col - val_width + 2;
            out.push_str(&" ".repeat(col_pad));
            out.push_str(cond);
        }
    }

    out
}

pub(super) fn to_superscript(ch: char) -> char {
    match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' | '−' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        _ => ch,
    }
}

fn to_subscript(ch: char) -> char {
    match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' | '−' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'x' => 'ₓ',
        _ => ch,
    }
}

#[cfg(test)]
mod tests {
    use super::to_unicode;

    #[test]
    fn converts_named_operator_commands() {
        assert_eq!(
            to_unicode(r"\sin(x)+\cos(x)+\tan(x)+\cot(x)+\sec(x)+\csc(x)"),
            "sin(x)+cos(x)+tan(x)+cot(x)+sec(x)+csc(x)"
        );
        assert_eq!(
            to_unicode(r"\arcsin(x)+\arccos(x)+\arctan(x)+\arccot(x)+\arcsec(x)+\arccsc(x)"),
            "arcsin(x)+arccos(x)+arctan(x)+arccot(x)+arcsec(x)+arccsc(x)"
        );
        assert_eq!(
            to_unicode(r"\sinh(x)+\cosh(x)+\tanh(x)+\coth(x)+\sech(x)+\csch(x)"),
            "sinh(x)+cosh(x)+tanh(x)+coth(x)+sech(x)+csch(x)"
        );
        assert_eq!(
            to_unicode(r"\log(x)+\ln(x)+\exp(x)+\lim+\min+\max"),
            "log(x)+ln(x)+exp(x)+lim+min+max"
        );
    }

    #[test]
    fn preserves_operator_spacing_command_boundaries_and_text() {
        assert_eq!(to_unicode(r"\sin x + \cos \alpha"), "sin x + cos α");
        assert_eq!(
            to_unicode(r"\cosine + \cosh + \cos"),
            r"\cosine + cosh + cos"
        );
        assert_eq!(to_unicode(r"\text{\cos}"), r"\cos");
        assert_eq!(super::replace_operator_commands(r"\\sin"), r"\\sin");
    }
}
