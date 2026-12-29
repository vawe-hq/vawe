//! `vawe-engine`: renders a vawe page.html to mp4 without a browser.

pub mod blur;
pub mod check;
pub mod conformance;
pub mod exit;
pub mod fake;
pub mod meta;
pub mod metrics;
pub mod page_args;
pub mod params;
pub mod pipeline;
pub mod render;
pub mod session;
pub mod sinks;
pub mod tools;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use exit::{CliError, EXIT_HELP, ExitCode};
use page_args::PageArgs;
use ve_encode::Quality;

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
        #[command(flatten)]
        setup: PageArgs,
        /// Start second
        #[arg(long)]
        from: Option<f64>,
        /// End second
        #[arg(long)]
        to: Option<f64>,
        #[arg(long, default_value = "out.mp4")]
        out: PathBuf,
        /// WIDTHxHEIGHT; default 1920x1080
        #[arg(long, conflicts_with = "aspect")]
        size: Option<String>,
        /// W:H; keeps the long edge of 1920
        #[arg(long)]
        aspect: Option<String>,
        /// Lossless-grade x264 (CRF 16) as vawe's final
        #[arg(long = "final", conflicts_with = "draft")]
        final_quality: bool,
        /// Fast encode (the default)
        #[arg(long)]
        draft: bool,
        /// Small shareable encode (x264 fast CRF 24) as vawe dev --small
        #[arg(long, conflicts_with = "final_quality")]
        small: bool,
        /// Most subframes of one frame; 1 turns motion blur off
        #[arg(long, default_value_t = 1)]
        blur: u32,
        /// Worker threads; default from cores and free memory, at most 4
        #[arg(long)]
        workers: Option<usize>,
        /// Encode with h264_videotoolbox
        #[arg(long)]
        videotoolbox: bool,
        /// Use the built-in moving rect instead of the page
        #[arg(long, hide = true)]
        fake: bool,
        /// After the render, print the wall ms per frame and the mean ms per stage of the rendered frames
        #[arg(long)]
        timings: bool,
        /// Write the fnv1a hash of each frame to this file instead of an mp4
        #[arg(long, hide = true)]
        hash_frames: Option<PathBuf>,
        /// Also write camera and object motion measured from the frames to this JSON file
        #[arg(long, value_name = "PATH")]
        motion: Option<PathBuf>,
        /// Also write <out>.prores.mov: ProRes 422 HQ tagged BT.709
        #[arg(long)]
        prores: bool,
        /// Keep the page's transparency: write ProRes 4444 (name --out .mov)
        #[arg(long, conflicts_with_all = ["final_quality", "small", "prores", "videotoolbox"])]
        alpha: bool,
        /// Print "progress <frames written> <frames>" on stderr while it runs
        #[arg(long)]
        progress: bool,
        /// Also write one still PNG at this second during the render
        #[arg(long, value_name = "SECONDS")]
        still_at: Option<f64>,
        /// Output path for --still-at
        #[arg(long, value_name = "PATH")]
        still_out: Option<PathBuf>,
        /// WIDTHxHEIGHT for --still-at (defaults to --size)
        #[arg(long, value_name = "SIZE")]
        still_size: Option<String>,
    },
    /// Render one frame to a png
    Still {
        page: PathBuf,
        #[command(flatten)]
        setup: PageArgs,
        #[arg(long = "t", default_value_t = 0.0)]
        t: f64,
        #[arg(long, default_value = "out.png")]
        out: PathBuf,
        #[arg(long, default_value = "1920x1080")]
        size: String,
        /// Keep the page's transparency instead of painting it over white
        #[arg(long)]
        alpha: bool,
    },
    /// Open a page and answer JSON lines on stdin: {"id":1,"op":"seek","t":4.2}, {"op":"eval","code":"..."}, {"op":"still","out":"a.png"}, {"op":"errors"}
    Session {
        page: PathBuf,
        #[command(flatten)]
        setup: PageArgs,
        #[arg(long, default_value = "1920x1080")]
        size: String,
        /// The rate the page is told it renders at (vawe.renderFps)
        #[arg(long, default_value_t = ve_render::STILL_FPS)]
        fps: f64,
    },
    /// Say whether `render` would refuse a page: unsupported CSS and DOM APIs, else what drawing its start, middle and end reports; exits 3
    Check {
        page: PathBuf,
        /// The vawe checkout that /core/... urls resolve against; default $VAWE_ROOT, else the page folder
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// List the pages of a directory with their check result
    Conformance {
        dir: PathBuf,
        /// Exit 3 when any page uses an unsupported feature or a frame is below --min-ssim
        #[arg(long)]
        strict: bool,
        /// Folder of Chrome reference pngs named <page path with / as __>@<seconds>.png (engine/scripts/chrome-refs.sh makes them)
        #[arg(long)]
        chrome_ref: Option<PathBuf>,
        #[arg(long, default_value_t = 0.98)]
        min_ssim: f64,
    },
    /// Check, render, determinism and Chrome comparison of pages in one table; exit 3 if any page fails
    Verify {
        /// Pages, or folders (a folder with page.html gives that page, else every .html under it)
        paths: Vec<PathBuf>,
        /// Verify the pages listed in verify/golden.txt (paths relative to the vawe repo)
        #[arg(long)]
        golden: bool,
        /// A golden list to use instead of the built-in verify/golden.txt
        #[arg(long, requires = "golden")]
        golden_file: Option<PathBuf>,
        /// Seconds to render, comma separated; default 0, 25%, 50%, 75% and the last frame
        #[arg(long)]
        at: Option<String>,
        /// Frame size; default the page's <meta name="verify-size">, else 480x270
        #[arg(long)]
        size: Option<String>,
        #[arg(long, default_value_t = 0.98)]
        min_ssim: f64,
        /// Folder for the side-by-side pngs and index.html of failing frames
        #[arg(long, default_value = "out/verify")]
        out: PathBuf,
        /// Skip the Chrome comparison (check and determinism only)
        #[arg(long)]
        no_chrome: bool,
        /// Compare every element's box, font, transform, text runs and baseline with Chrome instead of the pixels
        #[arg(long, conflicts_with = "no_chrome")]
        boxes: bool,
        /// Print mean ms per stage for each page
        #[arg(long)]
        timings: bool,
        /// The vawe checkout whose bin/vawe makes Chrome frames; default $VAWE_REPO, else the checkout around the working directory
        #[arg(long)]
        vawe_repo: Option<PathBuf>,
        /// Where Chrome frames are cached by page hash; default $VE_REFS_CACHE or ~/.cache/vawe-engine/chrome-refs
        #[arg(long)]
        refs_cache: Option<PathBuf>,
        /// Chrome frames made at the same time
        #[arg(long, default_value_t = 2)]
        chrome_jobs: usize,
        /// The vawe checkout that /core/... urls resolve against; default $VAWE_ROOT, else each page folder
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Print ms per frame
    Bench {
        page: PathBuf,
        #[arg(long, default_value_t = 60)]
        frames: u64,
        #[arg(long, default_value = "1920x1080")]
        size: String,
    },
    /// Score a page against a reference mp4 in RAM (SSIM + motion velocity correlation + color)
    Parity {
        page: PathBuf,
        /// Reference mp4 to compare against
        #[arg(long = "vs", value_name = "REF.MP4")]
        vs: PathBuf,
        #[arg(long, default_value = "320x180")]
        size: String,
        #[arg(long, default_value_t = 15.0)]
        fps: f64,
        #[arg(long)]
        from: Option<f64>,
        #[arg(long)]
        to: Option<f64>,
        /// Fail (exit 3) if the worst single shot SSIM is below this floor (e.g. 0.55)
        #[arg(long)]
        min_worst_ssim: Option<f64>,
        /// Fail (exit 3) if optical-flow motion parity correlation is below this floor (e.g. 0.45)
        #[arg(long)]
        min_motion: Option<f64>,
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Auto-tune `const PARAMS = { ... }` literals in a page against a reference mp4 in RAM
    Tune {
        page: PathBuf,
        /// Reference mp4 to tune against
        #[arg(long = "vs", value_name = "REF.MP4")]
        vs: PathBuf,
        /// Parameter bound as key=min:max:step (repeatable)
        #[arg(long = "param", value_name = "KEY=MIN:MAX:STEP", required = true)]
        params: Vec<String>,
        #[arg(long, default_value_t = 2)]
        rounds: usize,
        #[arg(long, default_value = "320x180")]
        size: String,
        #[arg(long, default_value_t = 15.0)]
        fps: f64,
        #[arg(long)]
        from: Option<f64>,
        #[arg(long)]
        to: Option<f64>,
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Extract directional optical-flow camera pan/zoom/rotation & object groups from a reference mp4
    Track {
        video: PathBuf,
        #[arg(long, default_value = "480x270")]
        size: String,
        #[arg(long, default_value_t = 30.0)]
        fps: f64,
        #[arg(long, default_value = "camera-track.json")]
        out: PathBuf,
    },
    /// Extract foreground element bounding boxes [x,y,w,h] and hex colors at comma-separated seconds
    Boxes {
        video: PathBuf,
        #[arg(long, value_name = "S1,S2,...")]
        at: String,
        #[arg(long, default_value = "320x180")]
        size: String,
        #[arg(long, default_value = "layout-boxes.json")]
        out: PathBuf,
    },
}

fn dispatch(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Render {
            page,
            fps,
            setup,
            from,
            to,
            out,
            size,
            aspect,
            final_quality,
            draft: _,
            small,
            blur,
            workers,
            videotoolbox,
            fake,
            timings,
            hash_frames,
            motion,
            prores,
            alpha,
            progress,
            still_at,
            still_out,
            still_size,
        } => {
            if fps.is_nan() || fps <= 0.0 {
                return Err(CliError::new(ExitCode::Usage, "--fps must be above 0", "use for example --fps 60"));
            }
            if blur == 0 || workers == Some(0) {
                return Err(CliError::new(ExitCode::Usage, "--blur and --workers must be at least 1", "use --blur 1 for no motion blur"));
            }
            let default_size = render::parse_size("1920x1080")?;
            let size = match (size, aspect) {
                (Some(s), _) => render::parse_size(&s)?,
                (None, Some(a)) => render::size_for_aspect(&a, default_size)?,
                (None, None) => default_size,
            };
            let quality = if final_quality {
                Quality::Final
            } else if small {
                Quality::Small
            } else {
                Quality::Draft
            };
            let still = match (still_at, still_out) {
                (Some(t), Some(p)) => Some((t, p, still_size.as_deref().map(render::parse_size).transpose()?)),
                (None, None) => None,
                _ => {
                    return Err(CliError::new(
                        ExitCode::Usage,
                        "--still-at and --still-out must be passed together",
                        "pass both --still-at <s> and --still-out <file.png>",
                    ));
                }
            };
            let opts = render::RenderOpts {
                fps,
                from,
                to,
                size,
                quality,
                blur,
                workers,
                videotoolbox,
                fake,
                prores,
                alpha,
                timings,
                progress,
                hash_frames,
                motion,
                still,
            };
            render::run_render(&page, setup.setup()?, &opts, &out)
        }
        Command::Still { page, setup, t, out, size, alpha } => {
            let mut page = setup.load(&page)?;
            page.setup.clear = alpha;
            render::run_still(&page, t, render::parse_size(&size)?, &out)
        }
        Command::Session { page, setup, size, fps } => session::run_session(setup.load(&page)?.with_fps(fps), render::parse_size(&size)?),
        Command::Check { page, root } => check::run_check(&page, root.as_deref()),
        Command::Conformance { dir, strict, chrome_ref, min_ssim } => conformance::run_conformance(&dir, strict, chrome_ref.as_deref(), min_ssim),
        Command::Verify {
            paths,
            golden,
            golden_file,
            at,
            size,
            min_ssim,
            out,
            no_chrome,
            boxes,
            timings,
            vawe_repo,
            refs_cache,
            chrome_jobs,
            root: core_root,
        } => {
            let repo = vawe_repo.or_else(tools::refs::default_repo);
            let (pages, root, skipped) = if golden {
                let repo = repo.clone().ok_or_else(|| {
                    CliError::new(ExitCode::Usage, "--golden needs the vawe repo", "run it inside a vawe checkout, or pass --vawe-repo <checkout>")
                })?;
                let (pages, skipped) = tools::verify::golden_pages(golden_file.as_deref(), &repo)?;
                (pages, Some(repo), skipped)
            } else {
                (tools::verify::discover(&paths)?, None, Vec::new())
            };
            for p in &skipped {
                eprintln!("skipped: not in this checkout: {}", p.display());
            }
            let opts = tools::verify::VerifyOpts {
                size: size.as_deref().map(render::parse_size).transpose()?,
                at: at.map(|a| tools::verify::parse_times(&a)).transpose()?,
                min_ssim,
                out,
                chrome: !no_chrome,
                timings,
                root: core_root,
            };
            let refs = tools::refs::ChromeRefs { cache: refs_cache.unwrap_or_else(tools::refs::default_cache), vawe_repo: repo, jobs: chrome_jobs };
            let result = if boxes { tools::boxes::run_boxes(&pages, &opts, &refs) } else { tools::verify::run_verify(&pages, root.as_deref(), &opts, &refs) };
            if !skipped.is_empty() {
                println!("{} golden page(s) skipped: not in this checkout", skipped.len());
            }
            result
        }
        Command::Bench { page, frames, size } => render::run_bench(&page, frames, render::parse_size(&size)?),
        Command::Parity { page, vs, size, fps, from, to, min_worst_ssim, min_motion, root } => {
            tools::parity::run_parity(&page, &vs, render::parse_size(&size)?, fps, from, to, min_worst_ssim, min_motion, root.as_deref())
        }
        Command::Tune { page, vs, params, rounds, size, fps, from, to, root } => {
            let bounds: Result<Vec<_>, _> = params.iter().map(|s| tools::parity::parse_bound(s)).collect();
            tools::parity::run_tune(&page, &vs, &bounds?, rounds, render::parse_size(&size)?, fps, from, to, root.as_deref())
        }
        Command::Track { video, size, fps, out } => tools::parity::run_track(&video, render::parse_size(&size)?, fps, &out),
        Command::Boxes { video, at, size, out } => {
            let times = tools::verify::parse_times(&at)?;
            tools::parity::run_boxes(&video, &times, render::parse_size(&size)?, &out)
        }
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
