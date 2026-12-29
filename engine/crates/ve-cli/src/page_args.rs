//! The flags every command that opens a page takes, and the `PageSource` they make.

use std::path::{Path, PathBuf};

use ve_render::PageSetup;

use crate::exit::CliError;
use crate::params::search_for;
use crate::render::{PageSource, parse_size, size_for_aspect};

#[derive(clap::Args, Clone, Debug, Default)]
pub struct PageArgs {
    /// key=value the page reads as location.search; repeatable
    #[arg(long = "param", value_name = "KEY=VALUE")]
    pub params: Vec<String>,
    /// Seconds; default is the page's <meta name="duration">. A page with the duration "auto" needs it and reads it as vawe.duration
    #[arg(long)]
    pub duration: Option<f64>,
    /// A script file that runs before the scripts of the page
    #[arg(long, value_name = "FILE")]
    pub init: Option<PathBuf>,
    /// WIDTHxHEIGHT of the output; default 1920x1080
    #[arg(long)]
    pub size: Option<String>,
    /// W:H the page renders as, in place of its <meta name="aspect">; without --size it keeps the long edge of 1920
    #[arg(long, value_name = "W:H")]
    pub aspect: Option<String>,
    /// The vawe checkout that /core/... urls resolve against; default $VAWE_ROOT, else the page folder
    #[arg(long)]
    pub root: Option<PathBuf>,
}

impl PageArgs {
    pub fn setup(&self) -> Result<PageSetup, CliError> {
        let init = match &self.init {
            Some(file) => std::fs::read_to_string(file).map_err(|e| CliError::io(file, &e))?,
            None => String::new(),
        };
        let (search, aspect, root) = (search_for(&self.params)?, self.aspect.clone(), self.root.clone());
        Ok(PageSetup { search, aspect, duration: self.duration, init, root, ..PageSetup::default() })
    }

    pub fn output_size(&self) -> Result<(u32, u32), CliError> {
        let default = (1920, 1080);
        match (&self.size, &self.aspect) {
            (Some(size), _) => parse_size(size),
            (None, Some(aspect)) => size_for_aspect(aspect, default),
            (None, None) => Ok(default),
        }
    }

    pub fn load(&self, page: &Path) -> Result<PageSource, CliError> {
        Ok(PageSource::load(page)?.with_setup(self.setup()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(size: Option<&str>, aspect: Option<&str>) -> (u32, u32) {
        PageArgs { size: size.map(Into::into), aspect: aspect.map(Into::into), ..PageArgs::default() }.output_size().unwrap()
    }

    #[test]
    fn the_size_wins_over_the_aspect_and_the_aspect_over_the_default() {
        assert_eq!(size(None, None), (1920, 1080));
        assert_eq!(size(None, Some("9:16")), (1080, 1920));
        assert_eq!(size(Some("540x960"), Some("9:16")), (540, 960));
    }
}
