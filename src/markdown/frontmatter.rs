const FRONTMATTER_VERTICAL_THRESHOLD: usize = 5;

pub(super) fn extract_frontmatter(src: &str) -> (&str, Option<Vec<(String, String)>>) {
    let Some(rest) = src
        .strip_prefix("---\n")
        .or_else(|| src.strip_prefix("---\r\n"))
    else {
        return (src, None);
    };

    let open_len = src.len() - rest.len();
    let mut line_start = open_len;
    while line_start < src.len() {
        let (line_end, next_line_start) =
            find_line_ending(src, line_start).unwrap_or((src.len(), src.len()));
        let fence = &src[line_start..line_end];
        if fence == "---" || fence == "..." {
            let fm_block = &src[open_len..line_start];
            let content = &src[next_line_start..];
            let pairs = parse_pairs(fm_block);
            if pairs.is_empty() {
                return (content, None);
            }
            return (content, Some(pairs));
        }
        if next_line_start == src.len() {
            break;
        }
        line_start = next_line_start;
    }

    (src, None)
}

pub(super) fn count_line_breaks(src: &str) -> usize {
    let mut count = 0;
    let mut line_start = 0;

    while let Some((_, next_line_start)) = find_line_ending(src, line_start) {
        count += 1;
        line_start = next_line_start;
    }

    count
}

pub(super) fn is_vertical(pairs: &[(String, String)]) -> bool {
    pairs.len() >= FRONTMATTER_VERTICAL_THRESHOLD
}

fn find_line_ending(src: &str, start: usize) -> Option<(usize, usize)> {
    let line_end = start + src[start..].find(['\r', '\n'])?;
    let ending_len =
        if src.as_bytes()[line_end] == b'\r' && src.as_bytes().get(line_end + 1) == Some(&b'\n') {
            2
        } else {
            1
        };

    Some((line_end, line_end + ending_len))
}

fn parse_pairs(block: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let lines: Vec<&str> = block.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }

        let Some(colon_pos) = trimmed.find(':') else {
            i += 1;
            continue;
        };

        let key = trimmed[..colon_pos].trim().to_string();
        let raw_value = trimmed[colon_pos + 1..].trim();

        if key.is_empty() {
            i += 1;
            continue;
        }

        if raw_value == ">-" || raw_value == ">" || raw_value == "|" || raw_value == "|-" {
            let mut parts: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && is_indented(lines[i]) {
                let part = lines[i].trim();
                if !part.is_empty() {
                    parts.push(part);
                }
                i += 1;
            }
            pairs.push((key, parts.join(" ")));
        } else if raw_value.is_empty() {
            let mut items: Vec<&str> = Vec::new();
            i += 1;
            while i < lines.len() && is_indented(lines[i]) {
                let part = lines[i].trim();
                if let Some(item) = part.strip_prefix("- ") {
                    items.push(item.trim());
                } else if !part.is_empty() {
                    items.push(part);
                }
                i += 1;
            }
            if items.is_empty() {
                pairs.push((key, String::new()));
            } else {
                pairs.push((key, items.join(", ")));
            }
        } else {
            pairs.push((key, strip_quotes(raw_value).to_string()));
            i += 1;
        }
    }

    pairs
}

fn is_indented(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
}

fn strip_quotes(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        return &s[1..s.len() - 1];
    }
    s
}

#[cfg(test)]
mod tests {
    use super::extract_frontmatter;

    #[test]
    fn frontmatter_lone_cr_fence_preserves_blank_body_line() {
        let src = "---\r\ntitle: Demo\r\n---\r\r\nbody\r\n";
        let (body, pairs) = extract_frontmatter(src);

        assert_eq!(body, "\r\nbody\r\n");
        assert_eq!(
            pairs.unwrap(),
            vec![("title".to_string(), "Demo".to_string())]
        );
    }
}
