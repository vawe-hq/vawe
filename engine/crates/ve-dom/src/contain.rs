//! One rule for every file a page can name: the file must resolve inside the page root.

use std::path::{Path, PathBuf};

/// Deliberately generic: it never carries a host path, an OS error or file content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainError;

impl std::fmt::Display for ContainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("file is missing or outside the page folder")
    }
}

impl std::error::Error for ContainError {}

/// Resolves `url` (relative to `base`, or `/x` relative to `root`) to a canonical path inside `root`.
/// Symlinks are followed before the check. `file:` and other schemes are refused, and so is a missing file.
pub fn resolve_contained(root: &Path, base: &Path, url: &str) -> Result<PathBuf, ContainError> {
    let u = url.split(['?', '#']).next().unwrap_or(url);
    if u.is_empty() || u.contains("://") || u.len() >= 5 && u[..5].eq_ignore_ascii_case("file:") || u.contains('\0') {
        return Err(ContainError);
    }
    let root_c = root.canonicalize().map_err(|_| ContainError)?;
    let abs = Path::new(u);
    let candidate = if u.starts_with('/') {
        if abs.starts_with(&root_c) || abs.starts_with(root) { abs.to_path_buf() } else { root.join(u.trim_start_matches('/')) }
    } else {
        base.join(u)
    };
    let real = candidate.canonicalize().map_err(|_| ContainError)?;
    if real.starts_with(&root_c) { Ok(real) } else { Err(ContainError) }
}

pub fn is_inside(root: &Path, dir: &Path) -> bool {
    match (root.canonicalize(), dir.canonicalize()) {
        (Ok(root), Ok(dir)) => dir.starts_with(root),
        _ => false,
    }
}

/// Resolves `url` as vawe serves a page kept outside `root`: the page folder is laid over `root` at `/`, so `..` stops at `/`
/// and a file missing from the page folder comes from `root`.
pub fn resolve_overlaid(root: &Path, page_dir: &Path, url: &str) -> Result<PathBuf, ContainError> {
    if url.contains("://") {
        return Err(ContainError);
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in url.split(['?', '#']).next().unwrap_or(url).split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(name),
        }
    }
    let served = parts.join("/");
    resolve_contained(page_dir, page_dir, &served).or_else(|_| resolve_contained(root, root, &served))
}

/// The file a page in `page_dir` names with `url`: inside `root`, inside the page folder, or by `resolve_overlaid` for a page outside `root`.
pub fn resolve_page_file(root: &Path, page_dir: &Path, url: &str) -> Result<PathBuf, ContainError> {
    resolve_contained(root, page_dir, url)
        .or_else(|_| resolve_contained(page_dir, page_dir, url))
        .or_else(|e| if is_inside(root, page_dir) { Err(e) } else { resolve_overlaid(root, page_dir, url) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> (PathBuf, PathBuf) {
        let top = std::env::temp_dir().join(format!("ve-contain-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&top);
        let root = top.join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub/a.txt"), "a").unwrap();
        std::fs::write(top.join("secret.txt"), "SECRET").unwrap();
        (top, root)
    }

    #[test]
    fn inside_is_allowed() {
        let (_top, root) = tree();
        let base = root.join("sub");
        assert!(resolve_contained(&root, &base, "a.txt?x#y").is_ok());
        assert!(resolve_contained(&root, &base, "/sub/a.txt").is_ok());
        assert!(resolve_contained(&root, &base, "../sub/a.txt").is_ok());
    }

    #[test]
    fn traversal_absolute_and_file_urls_are_refused() {
        let (top, root) = tree();
        let base = root.join("sub");
        let secret = top.join("secret.txt");
        for url in ["../../secret.txt", "../../../../../etc/passwd", "file:///etc/passwd", "FILE:///etc/passwd", "http://x/a.txt"] {
            assert_eq!(resolve_contained(&root, &base, url), Err(ContainError), "{url}");
        }
        assert_eq!(resolve_contained(&root, &base, secret.to_str().unwrap()), Err(ContainError));
        assert_eq!(resolve_contained(&root, &base, &format!("file://{}", secret.display())), Err(ContainError));
        assert_eq!(resolve_contained(&root, &base, "/etc/passwd"), Err(ContainError));
        assert!(!ContainError.to_string().contains("SECRET"));
    }

    #[test]
    fn a_page_outside_the_root_is_laid_over_it() {
        let (top, root) = tree();
        let page = top.join("project/films/hello");
        std::fs::create_dir_all(page.join("kit")).unwrap();
        std::fs::write(page.join("kit/own.js"), "own").unwrap();
        std::fs::write(top.join("project/secret.txt"), "SECRET").unwrap();
        let read = |url: &str| resolve_page_file(&root, &page, url).map(|p| std::fs::read_to_string(p).unwrap());
        assert_eq!(read("../../sub/a.txt?v=1").unwrap(), "a");
        assert_eq!(read("/sub/a.txt").unwrap(), "a");
        assert_eq!(read("./kit/own.js").unwrap(), "own");
        for url in ["../../secret.txt", "../../../secret.txt", "../../../../../etc/passwd", "file:///etc/passwd"] {
            assert_eq!(read(url), Err(ContainError), "{url}");
        }
        assert_eq!(resolve_page_file(&root, &root.join("sub"), "../../sub/a.txt"), Err(ContainError), "a page inside the root is not laid over it");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_out_of_root_is_refused() {
        let (top, root) = tree();
        std::os::unix::fs::symlink(top.join("secret.txt"), root.join("link.txt")).unwrap();
        assert_eq!(resolve_contained(&root, &root, "link.txt"), Err(ContainError));
    }
}
