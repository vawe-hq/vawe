//! feDiffuseLighting and feSpecularLighting as Skia runs them for Blink: the surface normal from the input alpha with the
//! Sobel kernels of the Filter Effects spec (the edge kernels at the image border), the light in device pixels, the pixel at
//! its integer coordinates.

/// A light source in the pixels of the image being lit.
#[derive(Clone, Copy, Debug)]
pub enum Light {
    /// Unit vector from the surface to the light.
    Distant([f32; 3]),
    Point([f32; 3]),
    Spot {
        at: [f32; 3],
        dir: [f32; 3],
        exponent: f32,
        cos_outer: f32,
    },
}

/// The spot cone edge is smoothed over this much of its cosine, as Skia does.
const CONE_SMOOTHING: f32 = 0.016;

fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 { v.map(|c| c / l) } else { v }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Light {
    /// The unit vector from the surface point `p` to the light and the light colour there.
    fn at(&self, p: [f32; 3], color: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        match *self {
            Light::Distant(d) => (d, color),
            Light::Point(at) => (norm([at[0] - p[0], at[1] - p[1], at[2] - p[2]]), color),
            Light::Spot { at, dir, exponent, cos_outer } => {
                let l = norm([at[0] - p[0], at[1] - p[1], at[2] - p[2]]);
                let cos = -dot(l, dir);
                let mut k = 0.0;
                if cos >= cos_outer {
                    k = cos.powf(exponent);
                    if cos < cos_outer + CONE_SMOOTHING {
                        k *= (cos - cos_outer) / CONE_SMOOTHING;
                    }
                }
                (l, color.map(|c| c * k))
            }
        }
    }
}

/// The surface normal at `(x, y)` of the height map `a` (alpha in 0..1, `w` x `h`).
fn normal(a: &[f32], w: usize, h: usize, x: usize, y: usize, surface_scale: f32) -> [f32; 3] {
    let at = |dx: isize, dy: isize| a[(y as isize + dy) as usize * w + (x as isize + dx) as usize];
    let (left, right, up, down) = (x > 0, x + 1 < w, y > 0, y + 1 < h);
    let rows: Vec<(isize, f32)> = [(-1, 1.0), (0, 2.0), (1, 1.0)].into_iter().filter(|(d, _)| (*d != -1 || up) && (*d != 1 || down)).collect();
    let cols: Vec<(isize, f32)> = [(-1, 1.0), (0, 2.0), (1, 1.0)].into_iter().filter(|(d, _)| (*d != -1 || left) && (*d != 1 || right)).collect();
    let (x0, x1) = (if left { -1 } else { 0 }, if right { 1 } else { 0 });
    let (y0, y1) = (if up { -1 } else { 0 }, if down { 1 } else { 0 });
    let mut nx = 0.0;
    if x1 != x0 {
        let weight: f32 = rows.iter().map(|r| r.1).sum();
        let span = (x1 - x0) as f32;
        nx = rows.iter().map(|(dy, k)| k * (at(x1, *dy) - at(x0, *dy))).sum::<f32>() * 2.0 / (weight * span);
    }
    let mut ny = 0.0;
    if y1 != y0 {
        let weight: f32 = cols.iter().map(|c| c.1).sum();
        let span = (y1 - y0) as f32;
        ny = cols.iter().map(|(dx, k)| k * (at(*dx, y1) - at(*dx, y0))).sum::<f32>() * 2.0 / (weight * span);
    }
    norm([-surface_scale * nx, -surface_scale * ny, 1.0])
}

/// How a lit surface reflects.
#[derive(Clone, Copy, Debug)]
pub struct Shading {
    pub surface_scale: f32,
    /// `diffuseConstant` of feDiffuseLighting.
    pub kd: f32,
    /// `(specularConstant, specularExponent)` of feSpecularLighting; `None` for feDiffuseLighting.
    pub specular: Option<(f32, f32)>,
    pub color: [f32; 3],
}

/// Lights the alpha of `src` (premultiplied RGBA8, `w` x `h`) and writes premultiplied RGBA8.
pub fn light(src: &[u8], w: usize, h: usize, shading: &Shading, light: Light) -> Vec<u8> {
    let Shading { surface_scale, kd, specular, color } = *shading;
    let a: Vec<f32> = src.chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let n = normal(&a, w, h, x, y, surface_scale);
            let (l, c) = light.at([x as f32, y as f32, surface_scale * a[y * w + x]], color);
            let px = &mut out[(y * w + x) * 4..(y * w + x) * 4 + 4];
            let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            match specular {
                None => {
                    let k = kd * dot(n, l);
                    let rgb = c.map(|v| to8(v * k));
                    px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
                Some((ks, exponent)) => {
                    let half = norm([l[0], l[1], l[2] + 1.0]);
                    let k = ks * dot(n, half).max(0.0).powf(exponent);
                    let rgb = c.map(|v| to8(v * k));
                    let alpha = rgb[0].max(rgb[1]).max(rgb[2]);
                    px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_normals_use_the_spec_factors() {
        let (w, h) = (3, 3);
        let ramp: Vec<f32> = (0..9).map(|i| (i % 3) as f32 / 2.0).collect();
        let centre = normal(&ramp, w, h, 1, 1, 1.0);
        let corner = normal(&ramp, w, h, 0, 0, 1.0);
        let edge = normal(&ramp, w, h, 0, 1, 1.0);
        assert!((centre[0] - corner[0]).abs() < 1e-6 && (centre[0] - edge[0]).abs() < 1e-6, "{centre:?} {corner:?} {edge:?}");
        assert!((centre[0] + 0.5f32.sqrt()).abs() < 1e-6, "{centre:?}");
    }

    #[test]
    fn a_flat_surface_under_an_overhead_light_is_lit_fully() {
        let src = vec![255u8; 4 * 4 * 4];
        let shading = Shading { surface_scale: 3.0, kd: 1.0, specular: None, color: [1.0, 0.5, 0.0] };
        let out = light(&src, 4, 4, &shading, Light::Distant([0.0, 0.0, 1.0]));
        assert!(out.chunks_exact(4).all(|p| p == [255, 128, 0, 255]), "{out:?}");
        let shine = Shading { specular: Some((1.0, 20.0)), color: [1.0; 3], ..shading };
        let spec = light(&src, 4, 4, &shine, Light::Distant([0.0, 0.0, 1.0]));
        assert!(spec.chunks_exact(4).all(|p| p == [255, 255, 255, 255]), "{spec:?}");
    }
}
