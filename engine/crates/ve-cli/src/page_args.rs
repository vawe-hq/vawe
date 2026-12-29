//! The flags every command that opens a page takes, and the `PageSource` they make.

use std::path::{Path, PathBuf};

use ve_render::PageSetup;

use crate::exit::CliError;
use crate::params::search_for;
use crate::render::PageSource;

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
        Ok(PageSetup { search: search_for(&self.params)?, duration: self.duration, init, root: self.root.clone(), ..PageSetup::default() })
    }

    pub fn load(&self, page: &Path) -> Result<PageSource, CliError> {
        Ok(PageSource::load(page)?.with_setup(self.setup()?))
    }
}
