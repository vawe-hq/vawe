//! Small text helpers for css values: top-level splitting and declaration blocks.

/// Splits `s` at top-level occurrences of `sep` (outside parentheses, brackets and quotes), trimmed, empty parts dropped.
pub fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if c == sep && depth <= 0 => {
                out.push(s[start..i].trim());
                start = i + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// Splits `s` at top-level whitespace.
pub fn split_ws(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start: Option<usize> = None;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                start.get_or_insert(i);
            }
            '(' | '[' => {
                depth += 1;
                start.get_or_insert(i);
            }
            ')' | ']' => depth -= 1,
            c if c.is_whitespace() && depth <= 0 => {
                if let Some(st) = start.take() {
                    out.push(&s[st..i]);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

/// One declaration of a block: lowercase name (custom properties keep their case), value text, `!important`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawDecl {
    pub name: String,
    pub value: String,
    pub important: bool,
}

pub fn parse_declarations(block: &str) -> Vec<RawDecl> {
    let mut out = Vec::new();
    for part in split_top(block, ';') {
        let Some((name, value)) = part.split_once(':') else { continue };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let mut value = value.trim().to_string();
        let mut important = false;
        if let Some(pos) = value.to_ascii_lowercase().rfind("!important") {
            if value[pos + 10..].trim().is_empty() {
                value.truncate(pos);
                value = value.trim().to_string();
                important = true;
            }
        }
        let name = if name.starts_with("--") { name.to_string() } else { name.to_ascii_lowercase() };
        out.push(RawDecl { name, value, important });
    }
    out
}

pub fn serialize_declarations(decls: &[RawDecl]) -> String {
    decls
        .iter()
        .map(|d| format!("{}: {}{};", d.name, d.value, if d.important { " !important" } else { "" }))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_respect_parens_and_quotes() {
        assert_eq!(split_top("a, b(c, d), \"e,f\"", ','), vec!["a", "b(c, d)", "\"e,f\""]);
        assert_eq!(split_ws("1px calc(1px + 2px)  \"a b\" x"), vec!["1px", "calc(1px + 2px)", "\"a b\"", "x"]);
    }

    #[test]
    fn declarations_keep_data_urls() {
        let d = parse_declarations("--A: 1; background: url(\"data:image/svg+xml;utf8,<svg a='1;2'/>\"); color: red !important");
        assert_eq!(d.len(), 3);
        assert_eq!(d[0].name, "--A");
        assert!(d[1].value.contains("1;2"));
        assert!(d[2].important);
    }
}
