//! Module loading for pages: file urls, `/absolute` urls against the repo root, no network, no bare specifiers.

use deno_core::{ModuleLoadOptions, ModuleLoadReferrer, ModuleLoadResponse, ModuleLoader, ModuleSource, ModuleSourceCode, ModuleSpecifier, ModuleType, ResolutionKind};
use deno_error::JsErrorBox;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ve_dom::contain::ContainError;

pub struct FsLoader {
    root: PathBuf,
    page_url: Option<ModuleSpecifier>,
    imports: BTreeMap<String, String>,
}

impl FsLoader {
    pub fn new(root: PathBuf, page_url: Option<ModuleSpecifier>, imports: BTreeMap<String, String>) -> FsLoader {
        FsLoader { root, page_url, imports }
    }

    /// The import map entry for a bare specifier: an exact key, else the longest key that ends in `/`.
    fn mapped(&self, specifier: &str) -> Option<String> {
        if let Some(target) = self.imports.get(specifier) {
            return Some(target.clone());
        }
        self.imports.iter().filter(|(k, _)| k.ends_with('/') && specifier.starts_with(k.as_str())).max_by_key(|(k, _)| k.len()).map(|(k, v)| format!("{v}{}", &specifier[k.len()..]))
    }

    fn resolve_target(&self, target: &str) -> Result<ModuleSpecifier, JsErrorBox> {
        if target.starts_with('/') && !target.starts_with("//") {
            return Ok(root_url(&self.root, target));
        }
        if let Ok(url) = ModuleSpecifier::parse(target) {
            return Ok(url);
        }
        let base = self.page_url.as_ref().ok_or_else(|| JsErrorBox::type_error(format!("import map target {target} has no page to resolve against")))?;
        base.join(target).map_err(|e| JsErrorBox::type_error(format!("bad import map target {target}: {e}")))
    }
}

/// The `imports` of every `<script type="importmap">` in the page, later maps winning.
pub fn import_map(scripts: &[String]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for text in scripts {
        let Ok(value) = deno_core::serde_json::from_str::<deno_core::serde_json::Value>(text) else { continue };
        if let Some(imports) = value.get("imports").and_then(|v| v.as_object()) {
            out.extend(imports.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))));
        }
    }
    out
}

/// The file that an import of `specifier` from the module or page at `referrer` (an absolute path) loads, resolved as `FsLoader`
/// resolves it: `/x` against `root`, `./` and `../` against the referrer's url, so `..` is lexical as in a browser; the file
/// must be inside `root`. Bare specifiers are the import map's and are refused here.
pub fn module_path(root: &Path, referrer: &Path, specifier: &str) -> Result<PathBuf, ContainError> {
    let url = if specifier.starts_with('/') && !specifier.starts_with("//") {
        root_url(root, specifier)
    } else if specifier.starts_with("./") || specifier.starts_with("../") {
        ModuleSpecifier::from_file_path(referrer).map_err(|_| ContainError)?.join(specifier).map_err(|_| ContainError)?
    } else {
        return Err(ContainError);
    };
    let path = url.to_file_path().map_err(|_| ContainError)?;
    ve_dom::contain::resolve_contained(root, root, &path.to_string_lossy())?;
    Ok(path)
}

pub fn root_url(root: &Path, absolute: &str) -> ModuleSpecifier {
    let path = root.join(absolute.trim_start_matches('/'));
    ModuleSpecifier::from_file_path(&path).unwrap_or_else(|_| ModuleSpecifier::parse("file:///missing").expect("static url"))
}

impl ModuleLoader for FsLoader {
    fn resolve(&self, specifier: &str, referrer: &str, _kind: ResolutionKind) -> Result<ModuleSpecifier, JsErrorBox> {
        if let Some(target) = self.mapped(specifier) {
            return self.resolve_target(&target);
        }
        if specifier.starts_with('/') && !specifier.starts_with("//") {
            return Ok(root_url(&self.root, specifier));
        }
        if let Ok(url) = ModuleSpecifier::parse(specifier) {
            return Ok(url);
        }
        if !(specifier.starts_with("./") || specifier.starts_with("../")) {
            return Err(JsErrorBox::type_error(format!("Failed to resolve module specifier \"{specifier}\": bare specifiers need an entry in the page's import map")));
        }
        let base = ModuleSpecifier::parse(referrer).map_err(|e| JsErrorBox::type_error(format!("bad referrer {referrer}: {e}")))?;
        base.join(specifier).map_err(|e| JsErrorBox::type_error(format!("cannot resolve {specifier} from {referrer}: {e}")))
    }

    fn load(&self, spec: &ModuleSpecifier, _referrer: Option<&ModuleLoadReferrer>, _options: ModuleLoadOptions) -> ModuleLoadResponse {
        let loaded = (|| {
            if spec.scheme() != "file" {
                return Err(JsErrorBox::generic("cannot load module: only file urls load"));
            }
            let outside = || JsErrorBox::generic("cannot load module: file is missing or outside the page folder");
            let url_path = spec.to_file_path().map_err(|_| outside())?;
            let path = ve_dom::contain::resolve_contained(&self.root, &self.root, &url_path.to_string_lossy()).map_err(|_| outside())?;
            let text = std::fs::read_to_string(path).map_err(|_| outside())?;
            Ok(ModuleSource::new(ModuleType::JavaScript, ModuleSourceCode::String(text.into()), spec, None))
        })();
        ModuleLoadResponse::Sync(loaded)
    }
}
