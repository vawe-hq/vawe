//! `vawe-engine`: renders a vawe page.html to mp4 without a browser.

pub mod check;
pub mod conformance;
pub mod exit;
pub mod render;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use exit::{CliError, EXIT_HELP, ExitCode};

#[derive(Parser)]
#[command(name = "vawe-engine", version, about = "Render a vawe page to mp4 without a browser", after_help = EXIT_HELP)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render a page to an mp4
    Render {
        page: PathBuf,
        #[arg(long, default_value_t = 60.0)]
        fps: f64,
        /// Seconds; default is the page's <meta name="duration">
        #[arg(long)]
        duration: Option<f64>,
        #[arg(long, default_value = "out.mp4")]
        out: PathBuf,
        #[arg(long, default_value = "1920x1080")]
        size: String,
    },
    /// Render one frame to a png
    Still {
        page: PathBuf,
        #[arg(long = "t", default_value_t = 0.0)]
        t: f64,
        #[arg(long, default_value = "out.png")]
        out: PathBuf,
        #[arg(long, default_value = "1920x1080")]
        size: String,
    },
    /// List the unsupported CSS properties and DOM APIs a page uses; exits 3 if any
    Check { page: PathBuf },
    /// List the pages of a directory with their check result
    Conformance {
        dir: PathBuf,
        /// Exit 3 when any page uses an unsupported feature
        #[arg(long)]
        strict: bool,
    },
    /// Print ms per frame
    Bench {
        page: PathBuf,
        #[arg(long, default_value_t = 60)]
        frames: u64,
        #[arg(long, default_value = "1920x1080")]
        size: String,
    },
}

fn dispatch(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Render { page, fps, duration, out, size } => {
            if fps.is_nan() || fps <= 0.0 {
                return Err(CliError::new(ExitCode::Usage, "--fps must be above 0", "use for example --fps 60"));
            }
            let opts = render::RenderOpts { fps, duration, size: render::parse_size(&size)? };
            render::run_render(&page, &opts, &out)
        }
        Command::Still { page, t, out, size } => render::run_still(&page, t, render::parse_size(&size)?, &out),
        Command::Check { page } => check::run_check(&page),
        Command::Conformance { dir, strict } => conformance::run_conformance(&dir, strict),
        Command::Bench { page, frames, size } => render::run_bench(&page, frames, render::parse_size(&size)?),
    }
}

/// Runs the CLI and returns the process exit code.
pub fn run() -> i32 {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { ExitCode::Usage as i32 } else { 0 };
        }
    };
    match dispatch(cli) {
        Ok(()) => ExitCode::Ok as i32,
        Err(e) => {
            e.report();
            e.code as i32
        }
    }
}
