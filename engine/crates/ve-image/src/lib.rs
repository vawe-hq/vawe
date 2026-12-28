//! Image files for the renderer: decode PNG, JPEG, WebP, GIF (first frame) and SVG, from the files a page may name or a `data:` URL,
//! and keep the decoded result per worker. Layout reads sizes, paint reads pixels.

pub mod data_url;
pub mod mip;
#[cfg(feature = "svg-sink")]
pub mod sink;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SIDE: u32 = 16384;
const MAX_PIXELS: u64 = 100_000_000;

/// The bytes (kept alive so their address stays unique) and what they decode to.
type DecodedBlob = (Arc<Vec<u8>>, Option<Arc<RasterImage>>);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Decoded pixels, straight (not premultiplied) RGBA8.
#[derive(Debug)]
pub struct RasterImage {
    /// Unique per decoded buffer; compositors key their texture caches on it.
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl RasterImage {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        RasterImage { id: next_id(), width, height, rgba: Arc::new(rgba) }
    }
}

impl PartialEq for RasterImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

#[derive(Debug)]
pub struct SvgImage {
    pub markup: Arc<str>,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub enum Image {
    Raster(Arc<RasterImage>),
    Svg(Arc<SvgImage>),
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Image::Raster(a), Image::Raster(b)) => a.id == b.id,
            (Image::Svg(a), Image::Svg(b)) => Arc::ptr_eq(a, b) || a.markup == b.markup,
            _ => false,
        }
    }
}

impl Image {
    /// The size in css pixels.
    pub fn size(&self) -> (f32, f32) {
        match self {
            Image::Raster(r) => (r.width as f32, r.height as f32),
            Image::Svg(s) => (s.width, s.height),
        }
    }
}

/// The page folder and the root it may also read from.
#[derive(Clone, Debug)]
struct Folders {
    page: PathBuf,
    root: PathBuf,
}

/// Source and reason, in a fixed order.
type Failures = Arc<Mutex<BTreeMap<String, String>>>;

fn note(failed: &Failures, src: &str, why: String) {
    if let Ok(mut f) = failed.lock() {
        f.insert(src.chars().take(120).collect(), why);
    }
}

fn read_file(folders: Option<&Folders>, href: &str) -> Result<Vec<u8>, String> {
    let folders = folders.ok_or("this picture may not read files")?;
    if ve_dom::contain::is_remote(href) {
        return Err("remote urls are not fetched".into());
    }
    let path = ve_dom::contain::resolve_page_file(&folders.root, &folders.page, href).map_err(|e| e.to_string())?;
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_FILE_BYTES) {
        return Err("the file is larger than 256 MB".into());
    }
    std::fs::read(path).map_err(|_| "cannot read the file".into())
}

/// Where a page's images live, and everything decoded from it. Share one per worker (clone the `Arc`).
#[derive(Debug)]
pub struct ImageCache {
    folders: Option<Folders>,
    failed: Failures,
    entries: Mutex<HashMap<String, Option<Image>>>,
    scaled: Mutex<HashMap<(u64, u32, u32), Arc<RasterImage>>>,
    blobs: Mutex<HashMap<(usize, usize), DecodedBlob>>,
    fonts: Mutex<Arc<usvg::fontdb::Database>>,
}

/// The family name an inline svg calls a font file by.
pub fn svg_font_name(blob_id: u64, index: u32) -> String {
    format!("ve-{blob_id}-{index}")
}

impl PartialEq for ImageCache {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl ImageCache {
    /// Files load by the rule of `ve_dom::contain::resolve_page_file`. `data:` URLs always load.
    pub fn new(page_dir: &Path, root: &Path) -> Arc<ImageCache> {
        Self::with(Some(Folders { page: page_dir.to_path_buf(), root: root.to_path_buf() }))
    }

    fn with(folders: Option<Folders>) -> Arc<ImageCache> {
        Arc::new(ImageCache {
            folders,
            failed: Failures::default(),
            entries: Mutex::default(),
            scaled: Mutex::default(),
            blobs: Mutex::default(),
            fonts: Mutex::default(),
        })
    }

    /// A cache that loads `data:` URLs only.
    pub fn without_files() -> Arc<ImageCache> {
        Self::with(None)
    }

    pub fn reads_files(&self) -> bool {
        self.folders.is_some()
    }

    /// The image a css `url(...)` or `src` attribute names, or `None` when it does not load (`failures` has the reason).
    pub fn load(&self, src: &str) -> Option<Image> {
        let src = src.trim();
        if src.is_empty() {
            return None;
        }
        if let Some(hit) = self.entries.lock().ok()?.get(src) {
            return hit.clone();
        }
        let bytes = match src.starts_with("data:") {
            true => data_url::decode(src).ok_or_else(|| "the data: url does not decode".to_string()),
            false => read_file(self.folders.as_ref(), src),
        };
        let image = bytes
            .and_then(|b| self.decode(&b).ok_or_else(|| "not a PNG, JPEG, WebP, GIF or SVG picture the engine can read".into()))
            .map_err(|why| note(&self.failed, src, why))
            .ok();
        self.entries.lock().ok()?.insert(src.to_string(), image.clone());
        image
    }

    /// What `load` and the `<image>` of an svg could not draw, with the reason. Chrome may draw these, so a frame that misses one is wrong.
    pub fn failures(&self) -> Vec<String> {
        self.failed.lock().map(|f| f.iter().map(|(src, why)| format!("image not loaded: {src}: {why}")).collect()).unwrap_or_default()
    }

    fn decode(&self, bytes: &[u8]) -> Option<Image> {
        if looks_like_svg(bytes) {
            let text = std::str::from_utf8(bytes).ok()?;
            let tree = usvg::Tree::from_str(text, &self.svg_options()).ok()?;
            let size = tree.size();
            return Some(Image::Svg(Arc::new(SvgImage { markup: text.into(), width: size.width(), height: size.height() })));
        }
        decode_raster(bytes).map(|r| Image::Raster(Arc::new(r)))
    }

    /// Raster pixels of an `<image>` inside an svg, decoded once while the byte buffer is alive.
    pub fn decode_blob(&self, data: &Arc<Vec<u8>>) -> Option<Arc<RasterImage>> {
        let key = (Arc::as_ptr(data) as usize, data.len());
        let mut blobs = self.blobs.lock().ok()?;
        if blobs.len() > 256 {
            blobs.clear();
        }
        blobs.entry(key).or_insert_with(|| (data.clone(), decode_raster(data).map(Arc::new))).1.clone()
    }

    /// The image for a draw at `w` x `h` device pixels: the mip level Chrome draws it from, which the compositor then
    /// samples bilinearly.
    pub fn mip(&self, image: &Arc<RasterImage>, w: f32, h: f32) -> Arc<RasterImage> {
        let level = mip::level_for((image.width, image.height), (w, h));
        if level == 0 {
            return image.clone();
        }
        let Ok(mut scaled) = self.scaled.lock() else { return image.clone() };
        if scaled.len() > 64 {
            scaled.clear();
        }
        scaled
            .entry((image.id, level, 1))
            .or_insert_with(|| {
                let mut rgba = image.rgba.to_vec();
                mip::premultiply(&mut rgba);
                let (mut out, width, height) = mip::level(&rgba, image.width, image.height, level);
                mip::unpremultiply(&mut out);
                Arc::new(RasterImage { id: next_id(), width, height, rgba: Arc::new(out) })
            })
            .clone()
    }

    /// The mask of an image in `mask-mode: luminance`: black with the alpha `luminance * alpha` (Skia's luma coefficients).
    pub fn luminance(&self, image: &Arc<RasterImage>) -> Arc<RasterImage> {
        let Ok(mut scaled) = self.scaled.lock() else { return image.clone() };
        if scaled.len() > 64 {
            scaled.clear();
        }
        scaled
            .entry((image.id, 0, 0))
            .or_insert_with(|| {
                let mut out = Vec::with_capacity(image.rgba.len());
                for p in image.rgba.chunks_exact(4) {
                    let y = 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
                    out.extend_from_slice(&[0, 0, 0, (y / 255.0 * p[3] as f32).round().clamp(0.0, 255.0) as u8]);
                }
                Arc::new(RasterImage { id: next_id(), width: image.width, height: image.height, rgba: Arc::new(out) })
            })
            .clone()
    }

    /// Lets the text of an inline svg name this font file with `svg_font_name`.
    pub fn add_svg_font(&self, blob_id: u64, index: u32, data: &Arc<Vec<u8>>) {
        use usvg::fontdb;
        let name = svg_font_name(blob_id, index);
        let mut fonts = self.fonts.lock().expect("no panic while the lock is held");
        if fonts.faces().any(|f| f.families[0].0 == name) {
            return;
        }
        // By hand: `load_font_source` refuses a font with no PostScript name.
        Arc::make_mut(&mut fonts).push_face_info(fontdb::FaceInfo {
            id: fontdb::ID::dummy(),
            source: fontdb::Source::Binary(data.clone()),
            index,
            families: vec![(name.clone(), fontdb::Language::English_UnitedStates)],
            post_script_name: name,
            style: fontdb::Style::Normal,
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            monospaced: false,
        });
    }

    /// Options for parsing an svg: `<image href>` loads by the rule of `load`.
    pub fn svg_options(&self) -> usvg::Options<'static> {
        let (folders, failed) = (self.folders.clone(), self.failed.clone());
        let mut opts = usvg::Options { fontdb: self.fonts.lock().expect("no panic while the lock is held").clone(), ..Default::default() };
        opts.font_resolver.select_font = Box::new(|font, fonts| {
            let named = |family: &usvg::FontFamily| match family {
                usvg::FontFamily::Named(name) => fonts.faces().find(|f| f.families[0].0 == *name).map(|f| f.id),
                _ => None,
            };
            font.families().iter().find_map(named)
        });
        opts.image_href_resolver.resolve_string = Box::new(move |href, opts| match read_file(folders.as_ref(), href) {
            Ok(data) => (usvg::ImageHrefResolver::default_data_resolver())("text/plain", Arc::new(data), opts),
            Err(why) => {
                note(&failed, href, why);
                None
            }
        });
        opts
    }
}

/// The file bytes of a raster `<image>` inside an svg.
pub fn raster_bytes(kind: &usvg::ImageKind) -> Option<&Arc<Vec<u8>>> {
    match kind {
        usvg::ImageKind::JPEG(b) | usvg::ImageKind::PNG(b) | usvg::ImageKind::GIF(b) | usvg::ImageKind::WEBP(b) => Some(b),
        usvg::ImageKind::SVG(_) => None,
    }
}

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(head);
    let t = text.trim_start_matches('\u{feff}').trim_start();
    t.starts_with("<?xml") || t.starts_with("<svg") || t.starts_with("<!--") || t.starts_with("<!DOCTYPE svg")
}

/// The pixels of a PNG, JPEG, WebP or GIF file.
pub fn decode_raster(bytes: &[u8]) -> Option<RasterImage> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || w as u64 * h as u64 > MAX_PIXELS {
        return None;
    }
    let rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
    Some(RasterImage { id: next_id(), width: rgba.width(), height: rgba.height(), rgba: Arc::new(rgba.into_raw()) })
}

/// The svg text with its root size set to `w` x `h` pixels and a viewBox that keeps the drawing whole.
pub fn svg_at_size(svg: &SvgImage, w: f32, h: f32) -> Arc<str> {
    let src: &str = &svg.markup;
    let Some(start) = src.find("<svg") else { return src.into() };
    let Some(end) = src[start..].find('>').map(|i| start + i) else { return src.into() };
    let self_closed = src[..end].ends_with('/');
    let attrs_end = if self_closed { end - 1 } else { end };
    let attrs = &src[start + 4..attrs_end];
    let mut kept = String::new();
    let mut view_box = None;
    let mut rest = attrs;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        let Some(close) = after[1..].find(quote) else { break };
        let value = &after[1..1 + close];
        match name {
            "width" | "height" => {}
            "viewBox" => view_box = Some(value.to_string()),
            _ => kept.push_str(&format!(" {name}={quote}{value}{quote}")),
        }
        rest = &after[close + 2..];
    }
    let stretch = if view_box.is_none() && !kept.contains("preserveAspectRatio") { " preserveAspectRatio=\"none\"" } else { "" };
    let vb = view_box.unwrap_or_else(|| format!("0 0 {} {}", svg.width, svg.height));
    let mut out = String::with_capacity(src.len() + 64);
    out.push_str(&src[..start]);
    out.push_str(&format!("<svg{kept} width=\"{w}\" height=\"{h}\" viewBox=\"{vb}\"{stretch}"));
    out.push_str(if self_closed { "/>" } else { ">" });
    out.push_str(&src[end + 1..]);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_1x1() -> Vec<u8> {
        let mut out = Vec::new();
        let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([10, 20, 30, 255]));
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    #[test]
    fn data_url_png_decodes_with_its_size() {
        let b64 = data_url::encode_base64(&png_1x1());
        let cache = ImageCache::without_files();
        let img = cache.load(&format!("data:image/png;base64,{b64}")).unwrap();
        assert_eq!(img.size(), (4.0, 2.0));
    }

    #[test]
    fn every_format_of_the_fixture_decodes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/images");
        let cache = ImageCache::new(&dir, &dir);
        for (file, size) in [
            ("photo.png", (400.0, 300.0)),
            ("photo.jpg", (400.0, 300.0)),
            ("photo.webp", (400.0, 300.0)),
            ("photo.gif", (400.0, 300.0)),
            ("logo.svg", (120.0, 60.0)),
        ] {
            assert_eq!(cache.load(file).unwrap_or_else(|| panic!("{file} did not load")).size(), size, "{file}");
        }
    }

    #[test]
    fn svg_data_url_gives_its_intrinsic_size() {
        let cache = ImageCache::without_files();
        let img =
            cache.load("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='30' height='20'><rect width='30' height='20'/></svg>").unwrap();
        assert_eq!(img.size(), (30.0, 20.0));
    }

    #[test]
    fn files_load_from_the_page_folder_and_the_root_and_a_refused_one_is_reported() {
        let dir = std::env::temp_dir().join(format!("ve-image-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("page")).unwrap();
        std::fs::write(dir.join("page/a.png"), png_1x1()).unwrap();
        std::fs::create_dir_all(dir.join("shared")).unwrap();
        std::fs::write(dir.join("shared/b.png"), png_1x1()).unwrap();
        std::fs::write(dir.join("page/words.png"), "words").unwrap();
        let cache = ImageCache::new(&dir.join("page"), &dir.join("page"));
        assert!(cache.load("a.png").is_some());
        assert!(cache.load("./a.png?x=1").is_some());
        assert!(cache.failures().is_empty());
        for (src, why) in
            [("../shared/b.png", "outside"), ("/etc/hosts", "outside"), ("gone.png", "missing"), ("https://x.test/a.png", "remote"), ("words.png", "not a PNG")]
        {
            assert!(cache.load(src).is_none(), "{src}");
            assert!(cache.failures().iter().any(|f| f.contains(src) && f.contains(why)), "{src}: {:?}", cache.failures());
        }
        let wide = ImageCache::new(&dir.join("page"), &dir);
        assert!(wide.load("../shared/b.png").is_some() && wide.load("/shared/b.png").is_some());
        assert!(wide.failures().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn svg_root_size_is_replaced_and_viewbox_kept() {
        let s = SvgImage { markup: "<svg xmlns=\"x\" width=\"30\" height=\"20\" stroke-width=\"2\"><g/></svg>".into(), width: 30.0, height: 20.0 };
        let out = svg_at_size(&s, 60.0, 40.0);
        assert!(out.contains("stroke-width=\"2\"") && out.contains("width=\"60\" height=\"40\" viewBox=\"0 0 30 20\""), "{out}");
    }
}
