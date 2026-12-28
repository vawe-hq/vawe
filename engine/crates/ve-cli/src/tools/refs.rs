//! Chrome reference frames from vawe's own `bin/vawe frame <page> --at <s>`, cached by page hash so each is made once.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::meta::fnv1a;

const MAX_LISTED_FILES: usize = 4000;

pub struct ChromeRefs {
    pub cache: PathBuf,
    pub vawe_repo: Option<PathBuf>,
    pub jobs: usize,
}

pub fn default_cache() -> PathBuf {
    match std::env::var_os("VE_REFS_CACHE") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache/vawe-engine/chrome-refs"),
    }
}

/// `$VAWE_REPO`, else the nearest folder above the working directory that holds `bin/vawe`.
pub fn default_repo() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VAWE_REPO") {
        return Some(PathBuf::from(p));
    }
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().find(|d| d.join("bin/vawe").is_file()).map(Path::to_path_buf)
}

/// The page html plus the names and sizes of the files beside it, so an edited asset or kit file makes new references.
pub fn page_hash(page: &Path) -> std::io::Result<u64> {
    let mut bytes = std::fs::read(page)?;
    let mut listed = Vec::new();
    if let Some(dir) = page.parent() {
        list_files(dir, dir, &mut listed);
    }
    listed.sort();
    for (name, len) in listed {
        bytes.extend_from_slice(format!("\n{name}:{len}").as_bytes());
    }
    Ok(fnv1a(&bytes))
}

fn list_files(root: &Path, dir: &Path, out: &mut Vec<(String, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        if out.len() >= MAX_LISTED_FILES {
            return;
        }
        let p = e.path();
        match e.metadata() {
            Ok(m) if m.is_dir() => list_files(root, &p, out),
            Ok(m) => out.push((p.strip_prefix(root).unwrap_or(&p).display().to_string(), m.len())),
            Err(_) => {}
        }
    }
}

pub fn time_key(t: f64) -> String {
    format!("{t:.3}")
}

impl ChromeRefs {
    pub fn path(&self, hash: u64, size: (u32, u32), t: f64) -> PathBuf {
        self.cache.join(format!("{hash:016x}-{}x{}", size.0, size.1)).join(format!("{}.png", time_key(t)))
    }

    /// One result per time: the cached or newly made png, or the reason there is none.
    pub fn ensure(&self, page: &Path, size: (u32, u32), times: &[f64]) -> Vec<Result<PathBuf, String>> {
        let hash = match page_hash(page) {
            Ok(h) => h,
            Err(e) => return times.iter().map(|_| Err(format!("cannot read {}: {e}", page.display()))).collect(),
        };
        let wanted: Vec<PathBuf> = times.iter().map(|t| self.path(hash, size, *t)).collect();
        let missing: Vec<usize> = (0..times.len()).filter(|i| !wanted[*i].exists()).collect();
        let mut made: Vec<Option<String>> = vec![None; times.len()];
        if !missing.is_empty() {
            let Some(repo) = &self.vawe_repo else {
                return times
                    .iter()
                    .zip(&wanted)
                    .map(
                        |(_, p)| {
                            if p.exists() { Ok(p.clone()) } else { Err("no cached Chrome frame and no vawe repo (set --vawe-repo or VAWE_REPO)".to_string()) }
                        },
                    )
                    .collect();
            };
            let next = AtomicUsize::new(0);
            let errors = std::sync::Mutex::new(Vec::new());
            std::thread::scope(|s| {
                for _ in 0..self.jobs.clamp(1, missing.len()) {
                    s.spawn(|| {
                        loop {
                            let k = next.fetch_add(1, Ordering::SeqCst);
                            let Some(&i) = missing.get(k) else { break };
                            if let Err(e) = make_ref(repo, page, size, times[i], &wanted[i]) {
                                errors.lock().unwrap().push((i, e));
                            }
                        }
                    });
                }
            });
            for (i, e) in errors.into_inner().unwrap() {
                made[i] = Some(e);
            }
        }
        wanted
            .into_iter()
            .zip(made)
            .map(|(p, e)| match e {
                Some(e) => Err(e),
                None if p.exists() => Ok(p),
                None => Err("Chrome frame was not written".to_string()),
            })
            .collect()
    }
}

fn make_ref(repo: &Path, page: &Path, size: (u32, u32), t: f64, dest: &Path) -> Result<(), String> {
    let dir = dest.parent().ok_or("bad cache path")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let part = dest.with_extension("part.png");
    let page = page.canonicalize().unwrap_or_else(|_| page.to_path_buf());
    let out = Command::new(repo.join("bin/vawe"))
        .current_dir(repo)
        .arg("frame")
        .arg(&page)
        .args(["--at", &time_key(t), "--size", &format!("{}x{}", size.0, size.1), "--out"])
        .arg(&part)
        .output()
        .map_err(|e| format!("cannot run {}/bin/vawe: {e}", repo.display()))?;
    if !out.status.success() || !part.exists() {
        let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        let last = text.lines().rev().find(|l| l.contains("FAILED") || l.starts_with("error")).or_else(|| text.lines().last()).unwrap_or("no output");
        let _ = std::fs::remove_file(&part);
        return Err(format!("bin/vawe frame at {} s failed: {last}", time_key(t)));
    }
    std::fs::rename(&part, dest).map_err(|e| format!("cannot move the frame into the cache: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_follows_the_page_and_its_neighbours() {
        let dir = std::env::temp_dir().join(format!("ve-refs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, "a").unwrap();
        let h1 = page_hash(&page).unwrap();
        std::fs::write(dir.join("kit.css"), "x").unwrap();
        let h2 = page_hash(&page).unwrap();
        std::fs::write(&page, "b").unwrap();
        let h3 = page_hash(&page).unwrap();
        assert!(h1 != h2 && h2 != h3 && h1 != h3);
        assert_eq!(page_hash(&page).unwrap(), h3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_cache_without_a_repo_is_an_error_per_time() {
        let dir = std::env::temp_dir().join(format!("ve-refs-none-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, "a").unwrap();
        let refs = ChromeRefs { cache: dir.join("cache"), vawe_repo: None, jobs: 1 };
        let r = refs.ensure(&page, (4, 4), &[0.0, 1.0]);
        assert!(r.iter().all(|x| x.is_err()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failing_vawe_reports_the_failure_line() {
        let dir = std::env::temp_dir().join(format!("ve-refs-fail-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        std::fs::write(dir.join("bin/vawe"), "#!/bin/sh\necho 'vawe: frame FAILED (no chrome)'\nexit 1\n").unwrap();
        std::process::Command::new("chmod").args(["+x"]).arg(dir.join("bin/vawe")).status().unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, "a").unwrap();
        let refs = ChromeRefs { cache: dir.join("cache"), vawe_repo: Some(dir.clone()), jobs: 1 };
        let r = refs.ensure(&page, (4, 4), &[0.5]);
        assert!(r[0].as_ref().unwrap_err().contains("no chrome"), "{r:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
