use super::{rendered_non_empty_lines, test_assets, test_md_theme};
use crate::markdown::width::display_width;
use crate::markdown::{parse_markdown, parse_markdown_with_width};
use crate::*;

#[test]
fn inline_latex_renders_with_latex_style() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "The formula $x^2 + y^2 + \\cos(\\alpha)$ is here.\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();

    let latex_line = lines
        .iter()
        .find(|line| line_plain_text(line).contains("x² + y² + cos(α)"))
        .expect("expected a line containing inline latex content");

    let latex_span = latex_line
        .spans
        .iter()
        .find(|span| span.content.contains("x² + y² + cos(α)"))
        .expect("expected a span with latex content");

    assert!(
        latex_span.style.bg.is_some(),
        "inline latex should have a background color"
    );
}

#[test]
fn display_latex_renders_in_framed_block() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "$$E = mc^2 + \\sin(x)$$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("┌─ latex")),
        "expected latex block header"
    );
    assert!(
        rendered
            .iter()
            .any(|line| line.contains("E = mc² + sin(x)")),
        "expected latex content"
    );
    assert!(
        rendered.iter().any(|line| line.contains("└")),
        "expected latex block footer"
    );
}

#[test]
fn fenced_bmatrix_renders_aligned_rows_and_preserves_block_metadata() {
    let (ss, theme) = test_assets();
    let src = r"```latex
T_0^3 = \begin{bmatrix}
\alpha & bb & 0 & x \\
cccc & d & 0 & y \\
0 & 0 & 1 & 0 \\
0 & 0 & 0 & 1
\end{bmatrix}
```
";
    let parsed = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true);
    let rendered = rendered_non_empty_lines(&parsed.lines);
    let matrix_lines: Vec<&String> = rendered
        .iter()
        .filter(|line| line.contains('⎡') || line.contains('⎢') || line.contains('⎣'))
        .collect();

    assert_eq!(matrix_lines.len(), 4, "got {rendered:?}");
    assert!(matrix_lines[0].contains("T₀³"));
    assert!(matrix_lines[0].contains('⎡'));
    assert!(matrix_lines[1].contains('⎢'));
    assert!(matrix_lines[3].contains('⎣'));
    let cell_column = |line: &str, cell: &str| {
        display_width(&line[..line.find(cell).expect("expected matrix cell")])
    };
    assert_eq!(
        cell_column(matrix_lines[0], "bb"),
        cell_column(matrix_lines[1], "d"),
        "matrix columns should align: {matrix_lines:?}"
    );
    assert!(
        cell_column(matrix_lines[0], "α") > cell_column(matrix_lines[1], "cccc"),
        "short cells should be centered within their columns: {matrix_lines:?}"
    );

    assert_eq!(parsed.code_blocks.len(), 1);
    let block = &parsed.code_blocks[0];
    assert!(block.raw_content.contains(r"\begin{bmatrix}"));
    assert!(block.rendered_start < block.rendered_end);
    assert!(block.rendered_end < parsed.lines.len());
}

#[test]
fn display_bmatrix_uses_single_row_brackets() {
    let (ss, theme) = test_assets();
    let src = r"$$
\begin{bmatrix} x & \sin(y) \end{bmatrix}
$$
";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered
            .iter()
            .any(|line| line.contains("[ x") && line.contains("sin(y) ]")),
        "single-row matrix should use square brackets: {rendered:?}"
    );
    assert!(
        rendered.iter().all(|line| !line.contains(r"\sin")),
        "operator commands should render without antislashes: {rendered:?}"
    );
    assert!(
        rendered
            .iter()
            .all(|line| !line.contains('⎡') && !line.contains('⎣')),
        "single-row matrix should not use tall delimiters: {rendered:?}"
    );
}

#[test]
fn bmatrix_parser_keeps_escaped_separators_inside_nested_cells() {
    let (ss, theme) = test_assets();
    let src = r"```latex
\begin{bmatrix}
\text{left \& right} & x \\
y & z
\end{bmatrix}
```
";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);
    let matrix_lines: Vec<&String> = rendered
        .iter()
        .filter(|line| line.contains('⎡') || line.contains('⎢') || line.contains('⎣'))
        .collect();

    assert_eq!(matrix_lines.len(), 2, "got {rendered:?}");
    assert!(matrix_lines[0].contains("left"));
    assert!(matrix_lines[0].contains("right"));
    let x_column =
        display_width(&matrix_lines[0][..matrix_lines[0].find('x').expect("expected x cell")]);
    let z_column =
        display_width(&matrix_lines[1][..matrix_lines[1].find('z').expect("expected z cell")]);
    assert_eq!(
        x_column, z_column,
        "escaped ampersand split a cell: {matrix_lines:?}"
    );
}

#[test]
fn display_math_stacks_fractions_and_operator_limits() {
    let (ss, theme) = test_assets();
    let src = "$$\\sum_{n=1}^{N} \\frac{1}{n+1}$$\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);
    let row = |needle: &str| rendered.iter().position(|line| line.contains(needle));

    let (bar, sum) = (row("─────"), row("∑"));
    assert!(sum.is_some(), "missing sum: {rendered:?}");
    assert!(row("N") < sum && sum < row("n=1"), "limits: {rendered:?}");
    assert!(
        rendered[sum.unwrap_or(0)].contains("∑ ───"),
        "bar should sit on the operator's row: {bar:?} {rendered:?}"
    );
    assert!(
        row(" 1 ") < sum && sum < row("n+1"),
        "fraction: {rendered:?}"
    );
}

#[test]
fn display_math_too_wide_to_stack_stays_on_one_line() {
    let (ss, theme) = test_assets();
    let src = "$$\\frac{a}{b} + cccccccccccccccccccccccccccccc$$\n";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 30, &test_md_theme(), false, false, true)
            .into();
    let rendered = rendered_non_empty_lines(&lines).join("\n");

    assert!(
        rendered.contains("a/b"),
        "expected flat fraction: {rendered}"
    );
}

#[test]
fn bmatrix_wraps_cells_without_exceeding_viewport_width() {
    let (ss, theme) = test_assets();
    let src = r"```latex
\begin{bmatrix}
\alpha_1 + \beta_1 + \gamma_1 + \delta_1 + \epsilon_1 + \zeta_1 + \eta_1 & \alpha_2 + \beta_2 + \gamma_2 + \delta_2 + \epsilon_2 + \zeta_2 + \eta_2 \\
\alpha_3 + \beta_3 + \gamma_3 + \delta_3 + \epsilon_3 + \zeta_3 + \eta_3 & \alpha_4 + \beta_4 + \gamma_4 + \delta_4 + \epsilon_4 + \zeta_4 + \eta_4
\end{bmatrix}
```
";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 50, &test_md_theme(), false, true, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().all(|line| display_width(line) <= 50),
        "wrapped matrix should fit the viewport: {rendered:?}"
    );
    assert!(rendered.iter().any(|line| line.contains('⎡')));
    assert!(rendered.iter().any(|line| line.contains('⎣')));
    assert!(
        rendered.iter().any(|line| line.contains('⎢')),
        "long cells should wrap inside the matrix grid: {rendered:?}"
    );
}

#[test]
fn bmatrix_falls_back_to_source_when_the_grid_cannot_fit() {
    let (ss, theme) = test_assets();
    let src = r"```latex
\begin{bmatrix}
a & b & c & d \\
e & f & g & h
\end{bmatrix}
```
";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 15, &test_md_theme(), false, true, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().all(|line| display_width(line) <= 15),
        "fallback source should still fit the viewport: {rendered:?}"
    );
    assert!(rendered.iter().any(|line| line.contains(r"\begin")));
    assert!(
        rendered.iter().all(|line| !line.contains('⎡')),
        "an impossible grid should fall back to source: {rendered:?}"
    );
}

#[test]
fn bmatrix_in_list_keeps_the_list_prefix() {
    let (ss, theme) = test_assets();
    let src = r"- ```latex
  \begin{bmatrix}
  a & b \\
  c & d
  \end{bmatrix}
  ```
";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered
            .iter()
            .any(|line| line.starts_with("• ") && line.contains('⎡')),
        "matrix block should retain its list prefix: {rendered:?}"
    );
}

#[test]
fn inline_latex_is_searchable() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "Check $\\alpha + \\beta$ here.\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let searchable: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(
        searchable.iter().any(|line| line.contains("α + β")),
        "latex content should be searchable"
    );
}

#[test]
fn latex_that_breaks_unicodeit_keeps_raw_text() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "inline $\\not\\\\h$ math\n\n$$\n\\hat{\\alpha\\beta}\n$$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    for raw in ["\\not\\\\h", "\\hat{\\alpha\\beta}"] {
        assert!(
            rendered.iter().any(|line| line.contains(raw)),
            "{raw} should fall back to raw text, got {rendered:?}"
        );
    }
}

#[test]
fn superscript_fallback_keeps_caret() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "$n^{1-\\varepsilon}$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(
        rendered.iter().any(|line| line.contains("n^(1−ε)")),
        "exponent without a superscript form should keep the caret, got {rendered:?}"
    );
}

#[test]
fn subscript_fallback_keeps_underscore() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "$x_{n\\to\\infty}$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(
        rendered.iter().any(|line| line.contains("x_(n→∞)")),
        "index without a subscript form should keep the underscore, got {rendered:?}"
    );
}

#[test]
fn nested_script_fallback_keeps_both_markers() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "$e^{i\\pi}$ $\\int_{0}^{\\infty}$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(
        rendered
            .iter()
            .any(|line| line.contains("e^(iπ)") && line.contains("∫₀^(∞)")),
        "fallback must not read as multiplication or function application, got {rendered:?}"
    );
}

#[test]
fn convertible_scripts_stay_unicode() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "$n^{abc}$ $x_{max}$ $n^{3}$\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered: Vec<String> = lines.iter().map(line_plain_text).collect();

    assert!(
        rendered
            .iter()
            .any(|line| line.contains("nᵃᵇᶜ") && line.contains("xₘₐₓ") && line.contains("n³")),
        "scripts with a Unicode form should not fall back, got {rendered:?}"
    );
}

#[test]
fn display_latex_in_blockquote_has_quote_prefix() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) =
        parse_markdown("> $$F = ma$$\n", &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    let header = rendered
        .iter()
        .find(|line| line.contains("┌─ latex"))
        .expect("expected latex block header in blockquote");
    assert!(
        header.starts_with('▏'),
        "latex block in blockquote should have quote prefix"
    );
}

#[test]
fn mermaid_block_renders_in_framed_block() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "```mermaid\ngraph TD\n  A --> B\n```\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("┌─ mermaid")),
        "expected mermaid block header"
    );
    assert!(
        rendered.iter().any(|line| line.contains('A')),
        "expected node A in rendered content"
    );
    assert!(
        rendered.iter().any(|line| line.contains('B')),
        "expected node B in rendered content"
    );
    assert!(
        rendered.iter().any(|line| line.contains("└")),
        "expected mermaid block footer"
    );
}

#[test]
fn oversized_horizontal_mermaid_reflows_vertically() {
    let (ss, theme) = test_assets();
    let src = "```mermaid\nflowchart LR\n  A[Collect request] --> B[Validate request] --> C[Store response]\n```\n";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 50, &test_md_theme(), false, true, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().all(|line| display_width(line) <= 50),
        "responsive mermaid render should stay within the viewport: {rendered:?}"
    );
    assert!(
        rendered.iter().all(|line| !line.contains("│1│")),
        "an LR flowchart that fits vertically should remain rendered, not fall back to source"
    );
    assert!(
        rendered.iter().any(|line| line.contains("Collect request"))
            && rendered.iter().any(|line| line.contains("Store response")),
        "responsive render should preserve node labels"
    );
}

#[test]
fn oversized_mermaid_falls_back_instead_of_wrapping_diagram_rows() {
    let (ss, theme) = test_assets();
    let src = format!(
        "```mermaid\nflowchart TD\n  A[{}]\n```\n",
        "oversized ".repeat(10)
    );
    let (lines, _, _, _) =
        parse_markdown_with_width(&src, &ss, &theme, 50, &test_md_theme(), false, true, true)
            .into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("│1│")),
        "a diagram that cannot fit in either orientation should show readable source"
    );
    assert!(
        rendered.iter().any(|line| line.contains("flowchart TD")),
        "fallback should retain the Mermaid source"
    );
}

fn mermaid_header(src: &str, width: usize) -> String {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, width, &test_md_theme(), false, true, true)
            .into();
    rendered_non_empty_lines(&lines)
        .into_iter()
        .find(|line| line.contains("┌─ mermaid"))
        .expect("expected mermaid block header")
}

fn oversized_flowchart() -> String {
    format!(
        "```mermaid\nflowchart TD\n  A[{}]\n```\n",
        "oversized ".repeat(10)
    )
}

#[test]
fn oversized_mermaid_header_says_how_wide_it_needs_to_be() {
    let src = oversized_flowchart();
    let header = mermaid_header(&src, 60);
    let needed: usize = header
        .split("needs ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("expected the needed width in {header:?}"));

    assert!(
        header.contains("not rendered") && header.contains("has 60"),
        "header should say the diagram was not rendered: {header:?}"
    );
    assert!(
        mermaid_header(&src, needed - 1).contains("not rendered"),
        "one column less than needed should still fall back"
    );
    assert!(
        !mermaid_header(&src, needed).contains("not rendered"),
        "the needed width should be enough to render the diagram"
    );
}

#[test]
fn oversized_mermaid_header_drops_detail_to_fit() {
    let src = oversized_flowchart();
    for width in [20, 30, 40, 50, 60] {
        let header = mermaid_header(&src, width);
        assert!(
            display_width(&header) <= width,
            "header should fit {width} columns: {header:?}"
        );
    }
    assert!(mermaid_header(&src, 40).contains("not rendered"));
    assert!(!mermaid_header(&src, 40).contains("needs"));
}

#[test]
fn unsupported_mermaid_header_has_no_width_note() {
    let src = "```mermaid\ngantt\n  title Schedule\n  section Dev\n```\n";
    let header = mermaid_header(src, 80);

    assert!(
        !header.contains("not rendered"),
        "unsupported diagrams are not a width problem: {header:?}"
    );
}

#[test]
fn oversized_class_diagram_uses_vertical_cards() {
    let (ss, theme) = test_assets();
    let src = "```mermaid\nclassDiagram\n  class Client {\n    +BackendCapabilities capabilities\n    +from_profile()\n  }\n  class BackendAdapter {\n    <<Protocol>>\n    +invoke(OperationDef, input, deadline)\n  }\n  Client *-- BackendAdapter\n```\n";
    let (lines, _, _, _) =
        parse_markdown_with_width(src, &ss, &theme, 32, &test_md_theme(), false, true, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().all(|line| display_width(line) <= 32),
        "vertical class cards should stay within the viewport: {rendered:?}"
    );
    assert!(
        rendered.iter().all(|line| !line.contains("│1│")),
        "a valid oversized class diagram should not fall back to source"
    );
    assert!(
        rendered.iter().any(|line| line.contains("BackendAdapter"))
            && rendered.iter().any(|line| line.contains("+invoke"))
            && rendered.iter().any(|line| line.contains("Client *--")),
        "vertical class rendering should preserve classes, members, and relationships"
    );
}

#[test]
fn mermaid_block_in_blockquote_has_quote_prefix() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "> ```mermaid\n> graph LR\n>   X --> Y\n> ```\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    let header = rendered
        .iter()
        .find(|line| line.contains("┌─ mermaid"))
        .expect("expected mermaid block header in blockquote");
    assert!(
        header.starts_with('▏'),
        "mermaid block in blockquote should have quote prefix"
    );
}

#[test]
fn mermaid_content_is_searchable() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "```mermaid\nsequenceDiagram\n  A->>B: Hello\n```\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let searchable = markdown::width::build_searchable_lines(&lines);

    assert!(
        searchable.iter().any(|line| line.contains('A')),
        "mermaid content should be searchable (node A)"
    );
    assert!(
        searchable.iter().any(|line| line.contains("Hello")),
        "mermaid content should be searchable (message Hello)"
    );
}

#[test]
fn mermaid_rendered_block_has_no_gutter() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "```mermaid\ngraph TD\n  A --> B\n  B --> C\n```\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);
    let content_lines: Vec<_> = rendered
        .iter()
        .filter(|l| !l.contains('┌') && !l.contains('└'))
        .collect();

    assert!(
        content_lines.iter().all(|line| !line.contains("│1│")),
        "rendered mermaid should not have numbered gutter"
    );
}

#[test]
fn mermaid_fallback_has_numbered_gutter() {
    let (ss, theme) = test_assets();
    let src = "```mermaid\ngantt\n  title Schedule\n  section Dev\n```\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("│1│")),
        "fallback mermaid should have numbered gutter"
    );
}

#[test]
fn mermaid_pie_renders_bar_chart() {
    let (ss, theme) = test_assets();
    let src = "```mermaid\npie title Languages\n  \"Rust\" : 65\n  \"Go\" : 35\n```\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("┌─ mermaid")),
        "expected mermaid block header for pie"
    );
    assert!(
        rendered.iter().any(|line| line.contains("Languages")),
        "expected pie chart title"
    );
    assert!(
        rendered.iter().any(|line| line.contains("Rust")),
        "expected Rust label in pie chart"
    );
    assert!(
        rendered.iter().any(|line| line.contains('█')),
        "expected bar characters in pie chart"
    );
    assert!(
        rendered.iter().any(|line| line.contains('%')),
        "expected percentage in pie chart"
    );
}

#[test]
fn mermaid_unsupported_type_falls_back_to_colored_source() {
    let (ss, theme) = test_assets();
    let src = "```mermaid\ngantt\n  title Schedule\n  section Phase 1\n```\n";
    let (lines, _, _, _) = parse_markdown(src, &ss, &theme, &test_md_theme(), false, true).into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("┌─ mermaid")),
        "expected mermaid block header"
    );
    assert!(
        rendered.iter().any(|line| line.contains("gantt")),
        "unsupported type should show source (gantt keyword)"
    );
}

#[test]
fn mermaid_empty_block_renders_without_crash() {
    let (ss, theme) = test_assets();
    let (lines, _, _, _) = parse_markdown(
        "```mermaid\n```\n",
        &ss,
        &theme,
        &test_md_theme(),
        false,
        true,
    )
    .into();
    let rendered = rendered_non_empty_lines(&lines);

    assert!(
        rendered.iter().any(|line| line.contains("┌─ mermaid")),
        "expected mermaid block header for empty block"
    );
    assert!(
        rendered.iter().any(|line| line.contains("└")),
        "expected mermaid block footer for empty block"
    );
}
