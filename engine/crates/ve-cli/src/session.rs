//! `vawe-engine session`: opens a page once and answers JSON lines on stdin with JSON lines on stdout, so a tool can seek the
//! page, run code in it and take pictures of it. The first line out says that the page is open; the end of stdin ends it.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use ve_encode::Frame;

use crate::check::{check_source, unclean_error};
use crate::exit::{CliError, ExitCode};
use crate::render::{FrameRenderer, PageSource, checked_size};

/// A probe that samples a whole film in one call takes longer than one frame of a render may.
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(120);

pub struct Session {
    renderer: FrameRenderer,
    size: (u32, u32),
}

fn bad(message: impl Into<String>) -> CliError {
    CliError::new(ExitCode::Usage, message, "ops: seek {t, layout}, eval {code}, still {out, clip, alpha}, errors {}")
}

fn number(request: &Value, key: &str) -> Result<f64, CliError> {
    request[key].as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad(format!("{key} is not a number")))
}

fn text<'a>(request: &'a Value, key: &str) -> Result<&'a str, CliError> {
    request[key].as_str().ok_or_else(|| bad(format!("{key} is not a string")))
}

/// The part `[x, y, width, height]` of a frame, cut to its edges.
fn cropped(frame: &Frame, clip: &Value) -> Result<Frame, CliError> {
    let edge = |i: usize| clip[i].as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad("clip is not [x, y, width, height]"));
    let (left, top, width, height) = (edge(0)?, edge(1)?, edge(2)?, edge(3)?);
    let within = |v: f64, max: u32| v.round().clamp(0.0, f64::from(max)) as usize;
    let (x0, x1) = (within(left, frame.width), within(left + width, frame.width));
    let (y0, y1) = (within(top, frame.height), within(top + height, frame.height));
    if x1 <= x0 || y1 <= y0 {
        return Err(bad("clip holds no pixel of the frame"));
    }
    let row = frame.width as usize * 4;
    let data = (y0..y1).flat_map(|y| &frame.data[y * row + x0 * 4..y * row + x1 * 4]).copied().collect();
    Ok(Frame { width: (x1 - x0) as u32, height: (y1 - y0) as u32, format: frame.format, data })
}

impl Session {
    pub fn open(page: PageSource, size: (u32, u32)) -> Result<Session, CliError> {
        let report = check_source(&page);
        if !report.is_clean() {
            return Err(unclean_error(&page.path, &report));
        }
        let mut setup = page.setup.clone();
        setup.limits.script_timeout = SCRIPT_TIMEOUT;
        let mut renderer = FrameRenderer::new(&page.with_setup(setup), size)?;
        renderer.own_page_seeks()?;
        Ok(Session { renderer, size })
    }

    pub fn answer(&mut self, request: &Value) -> Result<Value, CliError> {
        match text(request, "op")? {
            "seek" => {
                self.renderer.seek(number(request, "t")? * 1000.0, request["layout"].as_bool() == Some(true))?;
                Ok(Value::Null)
            }
            "eval" => {
                let answer = self.renderer.eval_json(text(request, "code")?)?;
                if answer.is_empty() {
                    return Ok(Value::Null);
                }
                serde_json::from_str(&answer).map_err(|e| CliError::new(ExitCode::Engine, format!("the page answered no JSON: {e}"), "report it with the page"))
            }
            "still" => {
                let frame = self.renderer.frame_now(request["alpha"].as_bool() == Some(true))?;
                let frame = if request["clip"].is_null() { frame } else { cropped(&frame, &request["clip"])? };
                let out = PathBuf::from(text(request, "out")?);
                ve_encode::write_png(&frame, &out)?;
                Ok(json!({ "out": out.display().to_string(), "size": [frame.width, frame.height] }))
            }
            "errors" => Ok(json!({ "problems": self.renderer.problems(), "console": self.renderer.console() })),
            op => Err(bad(format!("unknown op {op:?}"))),
        }
    }

    /// Answers each line of `input` until it ends.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        writeln!(output, "{}", json!({ "ready": true, "size": [self.size.0, self.size.1] }))?;
        output.flush()?;
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let request: Value = serde_json::from_str(&line).unwrap_or_default();
            let reply = match self.answer(&request) {
                Ok(value) => json!({ "id": request["id"], "value": value }),
                Err(e) => json!({ "id": request["id"], "error": e.error, "fix": e.fix }),
            };
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
        Ok(())
    }
}

pub fn run_session(page: PageSource, size: (u32, u32)) -> Result<(), CliError> {
    let size = checked_size(size.0, size.1, "--size")?;
    let mut session = Session::open(page, size)?;
    session
        .serve(std::io::stdin().lock(), std::io::stdout().lock())
        .map_err(|e| CliError::new(ExitCode::Io, format!("the session lost its pipe: {e}"), "run it again"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    const PAGE: &str = "<meta name=duration content=2><style>body{margin:0;background:transparent}#box{width:100px;height:1080px;background:#f00;animation:go 2s linear both}\
        @keyframes go{to{transform:translateX(960px)}}</style><body><div id=box></div><script>window.seek = (t) => { window.drawn = t; };</script>";

    fn session() -> Session {
        Session::open(PageSource::from_html(PAGE, Path::new(".")), (192, 108)).unwrap()
    }

    fn ask(s: &mut Session, request: Value) -> Value {
        s.answer(&request).unwrap_or_else(|e| panic!("{request}: {}", e.error))
    }

    fn left(s: &mut Session) -> f64 {
        ask(s, json!({ "op": "eval", "code": "document.querySelector('#box').getBoundingClientRect().left" })).as_f64().unwrap()
    }

    #[test]
    fn a_seek_moves_the_page_and_an_eval_reads_it() {
        let mut s = session();
        ask(&mut s, json!({ "op": "seek", "t": 1.0 }));
        assert!((left(&mut s) - 480.0).abs() < 0.5, "{}", left(&mut s));
        assert_eq!(ask(&mut s, json!({ "op": "eval", "code": "window.drawn" })), json!(1));
    }

    #[test]
    fn a_seek_from_inside_the_page_moves_css_animations_too() {
        let mut s = session();
        ask(&mut s, json!({ "op": "seek", "t": 0.0 }));
        let code = "(async () => { const at = []; for (const t of [0.5, 1.5]) { await window.__pageSeek(t); \
            at.push(Math.round(document.querySelector('#box').getBoundingClientRect().left)); } return at; })()";
        assert_eq!(ask(&mut s, json!({ "op": "eval", "code": code })), json!([240, 720]));
        ask(&mut s, json!({ "op": "seek", "t": 0.0 }));
        assert_eq!(left(&mut s), 0.0);
    }

    #[test]
    fn a_still_shows_the_page_as_it_stands_cut_and_with_alpha() {
        let dir = std::env::temp_dir().join(format!("ve-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = session();
        ask(&mut s, json!({ "op": "seek", "t": 0.0 }));
        ask(&mut s, json!({ "op": "eval", "code": "void (document.querySelector('#box').style.background = '#00f')" }));
        let out = dir.join("a.png");
        ask(&mut s, json!({ "op": "still", "out": out, "clip": [5, 0, 10, 4] }));
        let frame = ve_encode::read_png(&out).unwrap();
        assert_eq!((frame.width, frame.height), (10, 4));
        assert_eq!((&frame.data[..4], &frame.data[36..40]), (&[0, 0, 255, 255][..], &[255, 255, 255, 255][..]));
        ask(&mut s, json!({ "op": "still", "out": out, "alpha": true }));
        let frame = ve_encode::read_png(&out).unwrap();
        assert_eq!((frame.data[3], frame.data[191 * 4 + 3]), (255, 0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bad_request_is_answered_and_the_session_goes_on() {
        let mut s = session();
        let input = "{\"id\":1,\"op\":\"eval\",\"code\":\"nope.x\"}\n\nnot json\n{\"id\":2,\"op\":\"fly\"}\n{\"id\":3,\"op\":\"eval\",\"code\":\"1+1\"}\n";
        let mut out = Vec::new();
        s.serve(input.as_bytes(), &mut out).unwrap();
        let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0]["ready"], json!(true));
        assert!(lines[1]["error"].as_str().unwrap().contains("nope"), "{}", lines[1]);
        assert!(lines[2]["error"].is_string() && lines[3]["error"].as_str().unwrap().contains("fly"));
        assert_eq!((&lines[4]["id"], &lines[4]["value"]), (&json!(3), &json!(2)));
    }

    #[test]
    fn the_init_script_runs_first_and_an_auto_page_reads_the_length_it_is_given() {
        let html = "<meta name=duration content=auto><body>x<script>window.seen = [window.VAWE_DATA.title, vawe.duration];</script>";
        let setup = ve_render::PageSetup { init: "window.VAWE_DATA = { title: 'hi' };".into(), duration: Some(3.5), ..Default::default() };
        let mut s = Session::open(PageSource::from_html(html, Path::new(".")).with_setup(setup), (192, 108)).unwrap();
        assert_eq!(ask(&mut s, json!({ "op": "eval", "code": "window.seen" })), json!(["hi", 3.5]));
    }
}
