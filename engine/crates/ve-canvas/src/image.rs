//! Decoding image files into the premultiplied bitmaps a canvas draws.

use tiny_skia::Pixmap;

pub fn decode(bytes: &[u8]) -> Option<Pixmap> {
    let image = ve_image::decode_raster(bytes)?;
    from_rgba(image.width, image.height, &image.rgba)
}

pub fn bitmap_from_premultiplied(w: u32, h: u32, rgba: Vec<u8>) -> Option<Pixmap> {
    Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(w, h)?)
}

fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w, h)?;
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
        let a = s[3] as u32;
        let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        d.copy_from_slice(&[pm(s[0]), pm(s[1]), pm(s[2]), s[3]]);
    }
    Some(pm)
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = B64.iter().position(|b| *b == c)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits & 0xff) as u8);
        }
    }
    Some(out)
}

/// A `data:` url's payload when it is base64 encoded.
pub fn data_url_bytes(url: &str) -> Option<Vec<u8>> {
    let rest = url.strip_prefix("data:")?;
    let (head, body) = rest.split_once(',')?;
    head.ends_with(";base64").then(|| base64_decode(body)).flatten()
}

pub fn png_data_url(pm: &Pixmap) -> Option<String> {
    let mut un = Vec::with_capacity(pm.data().len());
    for s in pm.data().chunks_exact(4) {
        let a = s[3] as u32;
        let u = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
        un.extend_from_slice(&[u(s[0]), u(s[1]), u(s[2]), s[3]]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, pm.width(), pm.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().ok()?.write_image_data(&un).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64_encode(&out)))
}
