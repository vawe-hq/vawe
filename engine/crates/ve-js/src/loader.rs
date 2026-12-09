//! Module loading for pages: file urls, `/absolute` urls against the repo root, no network, no bare specifiers.

use deno_core::{ModuleLoadOptions, ModuleLoadReferrer, ModuleLoadResponse, ModuleLoader, ModuleSource, ModuleSourceCode, ModuleSpecifier, ModuleType, ResolutionKind};
use deno_error::JsErrorBox;
use std::path::{Path, PathBuf};

pub struct FsLoader {
    root: PathBuf,
}

impl FsLoader {
    pub fn new(root: PathBuf) -> FsLoader {
        FsLoader { root }
    }
}

pub fn root_url(root: &Path, absolute: &str) -> ModuleSpecifier {
    let path = root.join(absolute.trim_start_matches('/'));
    ModuleSpecifier::from_file_path(&path).unwrap_or_else(|_| ModuleSpecifier::parse("file:///missing").expect("static url"))
}

impl ModuleLoader for FsLoader {
    fn resolve(&self, specifier: &str, referrer: &str, _kind: ResolutionKind) -> Result<ModuleSpecifier, JsErrorBox> {
        if specifier.starts_with('/') && !specifier.starts_with("//") {
            return Ok(root_url(&self.root, specifier));
        }
        if let Ok(url) = ModuleSpecifier::parse(specifier) {
            return Ok(url);
        }
        if !(specifier.starts_with("./") || specifier.starts_with("../")) {
            return Err(JsErrorBox::type_error(format!("Failed to resolve module specifier \"{specifier}\": bare specifiers need an import map")));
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
