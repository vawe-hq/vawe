//! `--param key=value`: the page reads the pairs as `location.search`, as on vawe's Chrome path (`paramsQuery` in harness/lib/page-params.mjs).

use crate::exit::{CliError, ExitCode};

fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The query string, with its `?`, for the given `key=value` items: keys sorted, form-encoded; empty for none.
/// A repeated key is refused because the page reads one value per key.
pub fn search_for(items: &[String]) -> Result<String, CliError> {
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for item in items {
        let usage = |msg: String| CliError::new(ExitCode::Usage, msg, "use for example --param look=riso");
        let Some((key, value)) = item.split_once('=').filter(|(k, _)| !k.is_empty()) else {
            return Err(usage(format!("--param needs key=value, got {item:?}")));
        };
        if pairs.iter().any(|(k, _)| *k == key) {
            return Err(usage(format!("--param {key} is given twice: a page reads one value per key")));
        }
        pairs.push((key, value));
    }
    if pairs.is_empty() {
        return Ok(String::new());
    }
    pairs.sort_by(|a, b| a.0.cmp(b.0));
    Ok(format!("?{}", pairs.iter().map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v))).collect::<Vec<_>>().join("&")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Result<String, CliError> {
        search_for(&items.iter().map(|i| i.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn sorts_keys_and_encodes_like_url_search_params() {
        assert_eq!(s(&[]).unwrap(), "");
        assert_eq!(s(&["look=riso"]).unwrap(), "?look=riso");
        assert_eq!(s(&["b=2", "a=x y&z=é"]).unwrap(), "?a=x+y%26z%3D%C3%A9&b=2");
        assert_eq!(s(&["k="]).unwrap(), "?k=");
        assert_eq!(s(&["k=a=b"]).unwrap(), "?k=a%3Db");
    }

    #[test]
    fn refuses_a_missing_key_a_missing_equals_and_a_repeated_key() {
        for bad in [&["=v"][..], &["novalue"][..], &["a=1", "a=2"][..]] {
            assert_eq!(s(bad).unwrap_err().code, ExitCode::Usage, "{bad:?}");
        }
    }
}
