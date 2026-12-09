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

    #[cfg(unix)]
    #[test]
    fn symlink_out_of_root_is_refused() {
        let (top, root) = tree();
        std::os::unix::fs::symlink(top.join("secret.txt"), root.join("link.txt")).unwrap();
        assert_eq!(resolve_contained(&root, &root, "link.txt"), Err(ContainError));
    }
}
