//! A linked stylesheet's `url()` values are relative to the stylesheet (CSS Values 4, 4.5.1), but the engine resolves every
//! url against the page folder; rebasing the urls of the sheet's text at load keeps the sheet's meaning.

use cssparser::{ParseError, Parser, Token};

/// `css` with every relative `url()` rewritten from `href` (the stylesheet's url, relative to the page) to the page.
pub fn rebase_urls(css: &str, href: &str) -> String {
    let href = href.split(['?', '#']).next().unwrap_or(href);
    let dir = &href[..href.rfind('/').map_or(0, |i| i + 1)];
    if dir.is_empty() {
        return css.to_string();
    }
    let mut parser = Parser::new(css);
    let mut edits = Vec::new();
    collect_urls(&mut parser, &mut edits);
    let mut out = String::with_capacity(css.len());
    let mut at = 0;
    for (start, end, url) in edits {
        if let Some(rebased) = rebase(dir, &url) {
            out.push_str(&css[at..start]);
            out.push_str("url(");
            cssparser::serialize_string(&rebased, &mut out).expect("writing to a String cannot fail");
            out.push(')');
            at = end;
        }
    }
    out.push_str(&css[at..]);
    out
}

/// The byte span of each `url(...)` in source order, with its url.
fn collect_urls(parser: &mut Parser<'_>, edits: &mut Vec<(usize, usize, String)>) {
    loop {
        let start = parser.position();
        let token = match parser.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => return,
        };
        match token {
            Token::UnquotedUrl(url) => edits.push((start.byte_index(), parser.position().byte_index(), url.to_string())),
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                let url = parser.parse_nested_block(|p| -> Result<String, ParseError<()>> { Ok(p.expect_string()?.to_string()) });
                match url {
                    Ok(url) => edits.push((start.byte_index(), parser.position().byte_index(), url)),
                    Err(_) => continue,
                }
            }
            Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                let _ = parser.parse_nested_block(|p| -> Result<(), ParseError<()>> {
                    collect_urls(p, edits);
                    Ok(())
                });
            }
            _ => {}
        }
    }
}

/// `url` resolved against `dir` (ending in `/`) with `.` and `..` segments removed as a URL parser does; `None` when `url` does
/// not depend on the sheet's place: empty, a fragment, root-absolute or with a scheme.
fn rebase(dir: &str, url: &str) -> Option<String> {
    let scheme = url.find(':').is_some_and(|i| !url[..i].contains(['/', '?', '#']));
    if url.is_empty() || url.starts_with('#') || url.starts_with('/') || scheme {
        return None;
    }
    let (path, rest) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
    let rooted = dir.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    let joined = format!("{dir}{path}");
    let parts: Vec<&str> = joined.split('/').collect();
    for (i, seg) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        match *seg {
            "" if !last => {}
            "." => {
                if last {
                    segments.push("");
                }
            }
            ".." => {
                if segments.last().is_some_and(|s| *s != "..") {
                    segments.pop();
                } else if !rooted {
                    segments.push("..");
                }
                if last {
                    segments.push("");
                }
            }
            s => segments.push(s),
        }
    }
    let path = segments.join("/");
    Some(if rooted { format!("/{path}{rest}") } else { format!("{path}{rest}") })
}

#[cfg(test)]
mod tests {
    use super::rebase_urls;

    #[test]
    fn relative_urls_move_from_the_sheet_to_the_page() {
        let css = "a{background:url(img/a.png)} b{background-image:url('../img/b.png?x#y')} @font-face{src:url( \"f.woff2\" ) format('woff2')}";
        assert_eq!(
            rebase_urls(css, "css/site.css"),
            "a{background:url(\"css/img/a.png\")} b{background-image:url(\"img/b.png?x#y\")} @font-face{src:url(\"css/f.woff2\") format('woff2')}"
        );
    }

    #[test]
    fn urls_that_do_not_depend_on_the_sheet_stay() {
        let css = "a{background:url(data:image/png;base64,AAA=),url(/core/x.png),url(https://x/y.png),url(#m),url()} p{content:\"url(no.png)\"}";
        assert_eq!(rebase_urls(css, "css/site.css"), css);
    }

    #[test]
    fn a_sheet_beside_the_page_changes_nothing() {
        let css = "a{background:url(a.png)}";
        assert_eq!(rebase_urls(css, "site.css?v=2"), css);
    }

    #[test]
    fn a_root_absolute_sheet_gives_root_absolute_urls() {
        assert_eq!(rebase_urls("a{mask:url(../img/m.svg) center}", "/core/css/x.css"), "a{mask:url(\"/core/img/m.svg\") center}");
        assert_eq!(rebase_urls("a{mask:url(../../../m.svg)}", "/core/x.css"), "a{mask:url(\"/m.svg\")}");
    }

    #[test]
    fn dot_dot_past_the_page_folder_is_kept() {
        assert_eq!(rebase_urls("a{background:url(../../a.png)}", "css/x.css"), "a{background:url(\"../a.png\")}");
    }
}
