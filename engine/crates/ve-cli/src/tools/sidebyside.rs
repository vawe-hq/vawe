//! Failing frames as one png (engine | chrome | difference heat map) and an html index with one image per row.

use std::path::Path;

use ve_encode::{Frame, PixelFormat};

use crate::exit::{CliError, ExitCode};

fn ramp(diff: u8) -> [u8; 3] {
    let t = (diff as f32 / 255.0).sqrt();
    let band = |lo: f32| ((t * 3.0 - lo).clamp(0.0, 1.0) * 255.0) as u8;
    [band(0.0), band(1.0), band(2.0)]
}

/// Largest channel difference per pixel, black for equal, then red, yellow and white for the largest.
pub fn heatmap(a: &Frame, b: &Frame) -> Frame {
    let mut data = Vec::with_capacity(a.data.len());
    for (p, q) in a.data.as_chunks::<4>().0.iter().zip(b.data.as_chunks::<4>().0) {
        let d = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0);
        let [r, g, bl] = ramp(d);
        data.extend_from_slice(&[r, g, bl, 255]);
    }
    Frame { width: a.width, height: a.height, format: PixelFormat::Rgba8, data }
}

/// Engine, reference and heat map in one row. Both frames must have the same size.
pub fn side_by_side(ours: &Frame, reference: &Frame) -> Frame {
    let (w, h) = (ours.width as usize, ours.height as usize);
    let heat = heatmap(ours, reference);
    let mut data = vec![255u8; w * 3 * h * 4];
    for (panel, f) in [ours, reference, &heat].into_iter().enumerate() {
        for y in 0..h {
            let from = y * w * 4;
            let to = (y * w * 3 + panel * w) * 4;
            data[to..to + w * 4].copy_from_slice(&f.data[from..from + w * 4]);
        }
    }
    Frame { width: (w * 3) as u32, height: h as u32, format: PixelFormat::Rgba8, data }
}

pub struct IndexRow {
    pub title: String,
    pub image: String,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn index_html(rows: &[IndexRow]) -> String {
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>vawe-engine verify</title><style>body{background:#111;color:#eee;font:14px monospace;margin:16px}img{width:100%;display:block;margin:4px 0 24px}h2{font-size:14px;margin:0}</style><h1>engine | chrome | difference</h1>\n",
    );
    for r in rows {
        html.push_str(&format!("<h2>{}</h2><img src=\"{}\">\n", escape(&r.title), escape(&r.image)));
    }
    html
}

pub fn write_index(dir: &Path, rows: &[IndexRow]) -> Result<(), CliError> {
    let path = dir.join("index.html");
    std::fs::write(&path, index_html(rows))
        .map_err(|e| CliError::new(ExitCode::Io, format!("cannot write {}: {e}", path.display()), "check the --out folder is writable"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_by_side_has_three_panels_and_the_heat_map_marks_the_difference() {
        let a = Frame::solid(2, 1, [0, 0, 0, 255]);
        let mut b = a.clone();
        b.data[4..7].copy_from_slice(&[255, 255, 255]);
        let s = side_by_side(&a, &b);
        assert_eq!((s.width, s.height), (6, 1));
        assert_eq!(&s.data[0..4], &[0, 0, 0, 255]);
        assert_eq!(&s.data[12..15], &[255, 255, 255]);
        let heat = &s.data[16..24];
        assert_eq!(&heat[0..3], &[0, 0, 0]);
        assert_eq!(&heat[4..7], &[255, 255, 255]);
    }

    #[test]
    fn index_has_one_image_per_row_and_escapes_titles() {
        let html = index_html(&[IndexRow { title: "a<b @ 1".into(), image: "x.png".into() }]);
        assert!(html.contains("a&lt;b @ 1") && html.contains("src=\"x.png\"") && !html.contains("<p>"));
    }
}
