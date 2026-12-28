//! Exit codes mirror harness/lib/exit-codes.mjs of the vawe repo, same numbers and same causes.
//! Code 4 is "browser or render slot" there; here it is the engine (GPU, ffmpeg or V8 lost).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ExitCode {
    Ok = 0,
    Error = 1,
    Usage = 2,
    Contract = 3,
    Engine = 4,
    Io = 5,
    Refused = 6,
}

pub const EXIT_HELP: &str = "exit codes: 0 ok, 1 other error, 2 bad flag or argument, 3 the page breaks the contract or uses an unsupported feature, 4 engine (GPU, ffmpeg or V8), 5 file or IO, 6 refused by a gate";

#[derive(Debug)]
pub struct CliError {
    pub code: ExitCode,
    pub error: String,
    pub fix: String,
}

impl CliError {
    pub fn new(code: ExitCode, error: impl Into<String>, fix: impl Into<String>) -> Self {
        CliError { code, error: error.into(), fix: fix.into() }
    }

    pub fn io(path: &std::path::Path, e: &std::io::Error) -> Self {
        CliError::new(ExitCode::Io, format!("cannot read {}: {e}", path.display()), "check the path and the file permissions")
    }

    pub fn report(&self) {
        for line in self.error.lines() {
            eprintln!("error: {line}");
        }
        eprintln!("fix: {}", self.fix);
    }
}

impl From<ve_encode::EncodeError> for CliError {
    fn from(e: ve_encode::EncodeError) -> Self {
        match e {
            ve_encode::EncodeError::FfmpegMissing => CliError::new(ExitCode::Engine, e.to_string(), "install ffmpeg (brew install ffmpeg)"),
            ve_encode::EncodeError::Io(_) | ve_encode::EncodeError::Png(_) => CliError::new(ExitCode::Io, e.to_string(), "check the output path is writable"),
            _ => CliError::new(ExitCode::Engine, e.to_string(), "run again; if it repeats, report it with the page"),
        }
    }
}

impl From<ve_comp::CompError> for CliError {
    fn from(e: ve_comp::CompError) -> Self {
        CliError::new(ExitCode::Engine, e.to_string(), "run again; if it repeats, report it with the page")
    }
}

impl From<ve_layout::LayoutError> for CliError {
    fn from(e: ve_layout::LayoutError) -> Self {
        CliError::new(ExitCode::Error, e.to_string(), "report it with the page")
    }
}

impl From<ve_render::RenderError> for CliError {
    fn from(e: ve_render::RenderError) -> Self {
        match e {
            ve_render::RenderError::Js(_) => CliError::new(ExitCode::Contract, e.to_string(), "fix the page script, or run vawe-engine check on the page"),
            ve_render::RenderError::Unfaithful(_) => CliError::new(
                ExitCode::Contract,
                e.to_string(),
                "use the supported subset (ARCHITECTURE.md), put the fonts next to the page and fix script errors, or render this page with the Chrome pipeline (bin/vawe --engine chrome)",
            ),
            ve_render::RenderError::Io(_) => CliError::new(ExitCode::Io, e.to_string(), "check the path"),
            _ => CliError::new(ExitCode::Engine, e.to_string(), "run again; if it repeats, report it with the page"),
        }
    }
}
