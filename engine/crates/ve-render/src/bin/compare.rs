//! `compare <ours.png> <reference.png> <side.png>`: prints `ssim psnr`; writes ours | reference | difference.

use std::fs::File;
use std::io::BufWriter;

struct Img {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

fn read(path: &str) -> Result<Img, Box<dyn std::error::Error>> {
    let mut dec = png::Decoder::new(std::io::BufReader::new(File::open(path)?));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("png too large")?];
    let info = reader.next_frame(&mut buf)?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => buf[..w * h].iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Indexed => return Err("indexed png".into()),
    };
    Ok(Img { w, h, rgba })
}

fn luma(i: &Img) -> Vec<f64> {
    i.rgba.chunks(4).map(|p| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).collect()
}

/// Mean SSIM over 8x8 windows at stride 4 on luma, with the standard constants.
fn ssim(a: &[f64], b: &[f64], w: usize, h: usize) -> f64 {
    let (c1, c2) = ((0.01f64 * 255.0).powi(2), (0.03f64 * 255.0).powi(2));
    let (mut sum, mut n) = (0.0, 0u64);
    let mut y = 0;
    while y + 8 <= h {
        let mut x = 0;
        while x + 8 <= w {
            let (mut ma, mut mb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for j in 0..8 {
                for i in 0..8 {
                    let (p, q) = (a[(y + j) * w + x + i], b[(y + j) * w + x + i]);
                    ma += p;
                    mb += q;
                    saa += p * p;
                    sbb += q * q;
                    sab += p * q;
                }
            }
            let (ma, mb) = (ma / 64.0, mb / 64.0);
            let (va, vb, cov) = (saa / 64.0 - ma * ma, sbb / 64.0 - mb * mb, sab / 64.0 - ma * mb);
            sum += (2.0 * ma * mb + c1) * (2.0 * cov + c2) / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            n += 1;
            x += 4;
        }
        y += 4;
    }
    sum / n.max(1) as f64
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: compare <ours.png> <reference.png> <side.png>");
        std::process::exit(2);
    }
    let (a, b) = (read(&args[1])?, read(&args[2])?);
    if a.w < 8 || a.h < 8 {
        return Err(format!("images are {}x{}, SSIM needs at least 8x8", a.w, a.h).into());
    }
    if (a.w, a.h) != (b.w, b.h) {
        return Err(format!("sizes differ: {}x{} vs {}x{}", a.w, a.h, b.w, b.h).into());
    }
    let mse = a.rgba.chunks(4).zip(b.rgba.chunks(4)).flat_map(|(p, q)| (0..3).map(move |k| (p[k] as f64 - q[k] as f64).powi(2))).sum::<f64>()
        / (a.w * a.h * 3) as f64;
    let psnr = if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0f64 * 255.0 / mse).log10() };
    println!("{:.4} {:.2}", ssim(&luma(&a), &luma(&b), a.w, a.h), psnr);

    let (w, h) = (a.w, a.h);
    let mut out = vec![255u8; w * 3 * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let d: Vec<u8> = (0..3).map(|k| 255 - (a.rgba[i + k].abs_diff(b.rgba[i + k]).saturating_mul(4))).collect();
            for (panel, px) in [[a.rgba[i], a.rgba[i + 1], a.rgba[i + 2]], [b.rgba[i], b.rgba[i + 1], b.rgba[i + 2]], [d[0], d[1], d[2]]].iter().enumerate() {
                let o = (y * w * 3 + panel * w + x) * 4;
                out[o..o + 3].copy_from_slice(px);
            }
        }
    }
    let mut enc = png::Encoder::new(BufWriter::new(File::create(&args[3])?), (w * 3) as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&out)?;
    Ok(())
}
