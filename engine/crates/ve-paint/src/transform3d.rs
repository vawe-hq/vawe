//! 4x4 transforms of CSS Transforms 2 and their flattening to the parent plane. `Mat4` is column-major like `matrix3d()`:
//! `m[col * 4 + row]`, points are columns, `a.mul(b)` applies `b` first.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f64; 16]);

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);

    fn at(&self, row: usize, col: usize) -> f64 {
        self.0[col * 4 + row]
    }

    pub fn mul(&self, b: &Mat4) -> Mat4 {
        let mut out = [0.0; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = (0..4).map(|k| self.at(row, k) * b.at(k, col)).sum();
            }
        }
        Mat4(out)
    }

    /// The point `(x, y, 0)` mapped and divided by w; a w at or below `W_MIN` is held at `W_MIN`.
    pub fn project(&self, x: f64, y: f64) -> [f64; 3] {
        let v = |r: usize| self.at(r, 0) * x + self.at(r, 1) * y + self.at(r, 3);
        let w = self.w(x, y).max(W_MIN);
        [v(0) / w, v(1) / w, v(2) / w]
    }

    /// The w of the point `(x, y, 0)`: at 0 it is beside the viewer, below it behind them.
    pub fn w(&self, x: f64, y: f64) -> f64 {
        self.at(3, 0) * x + self.at(3, 1) * y + self.at(3, 3)
    }

    pub fn translate(x: f64, y: f64, z: f64) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[12] = x;
        m.0[13] = y;
        m.0[14] = z;
        m
    }

    pub fn scale(x: f64, y: f64, z: f64) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[0] = x;
        m.0[5] = y;
        m.0[10] = z;
        m
    }

    /// `matrix(a, b, c, d, e, f)`.
    pub fn affine(a: [f64; 6]) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[0] = a[0];
        m.0[1] = a[1];
        m.0[4] = a[2];
        m.0[5] = a[3];
        m.0[12] = a[4];
        m.0[13] = a[5];
        m
    }

    /// `rotate3d(x, y, z, angle)`, angle in radians (CSS Transforms 2, "Mathematical Description of Transform Functions").
    pub fn rotate3d(x: f64, y: f64, z: f64, angle: f64) -> Mat4 {
        let len = (x * x + y * y + z * z).sqrt();
        if len == 0.0 {
            return Mat4::IDENTITY;
        }
        let (x, y, z) = (x / len, y / len, z / len);
        let (s, c) = (angle / 2.0).sin_cos();
        let sc = s * c;
        let sq = s * s;
        Mat4([
            1.0 - 2.0 * (y * y + z * z) * sq,
            2.0 * (x * y * sq + z * sc),
            2.0 * (x * z * sq - y * sc),
            0.0,
            2.0 * (x * y * sq - z * sc),
            1.0 - 2.0 * (x * x + z * z) * sq,
            2.0 * (y * z * sq + x * sc),
            0.0,
            2.0 * (x * z * sq + y * sc),
            2.0 * (y * z * sq - x * sc),
            1.0 - 2.0 * (x * x + y * y) * sq,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ])
    }

    /// `perspective(d)`; a depth below 1px is 1px, as in Chrome.
    pub fn perspective(d: f64) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.0[11] = -1.0 / d.max(1.0);
        m
    }

    /// The map of the z = 0 plane to the parent plane, row-major 3x3 over `(x, y, 1)`.
    pub fn flatten(&self) -> Homography {
        let idx = [0, 1, 3];
        let mut h = [0.0; 9];
        for (r, row) in idx.iter().enumerate() {
            for (c, col) in idx.iter().enumerate() {
                h[r * 3 + c] = self.at(*row, *col);
            }
        }
        Homography(h)
    }

    pub fn determinant(&self) -> f64 {
        let m = |r: usize, c: usize| self.at(r, c);
        let minor = |r: usize, c: usize| {
            let rows: Vec<usize> = (0..4).filter(|i| *i != r).collect();
            let cols: Vec<usize> = (0..4).filter(|i| *i != c).collect();
            det3([0, 1, 2].map(|i| [0, 1, 2].map(|j| m(rows[i], cols[j]))))
        };
        (0..4).map(|c| if c % 2 == 0 { 1.0 } else { -1.0 } * m(0, c) * minor(0, c)).sum()
    }

    /// Chrome's `Transform::IsBackFaceVisible`: the z of the plane normal `(0, 0, 1, 0)` after the inverse transpose is negative.
    pub fn is_back_facing(&self) -> bool {
        let det = self.determinant();
        det != 0.0 && self.flatten().determinant() * det < -1e-9
    }
}

fn det3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// A plane-to-plane map, row-major 3x3 over homogeneous `(x, y, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography(pub [f64; 9]);

impl Homography {
    /// The 2D affine `[a, b, c, d, e, f]` when the bottom row is `(0, 0, w)`, `w > 0`.
    pub fn as_affine(&self) -> Option<[f64; 6]> {
        let h = &self.0;
        if h[6].abs() > 1e-12 || h[7].abs() > 1e-12 || h[8] <= 1e-12 {
            return None;
        }
        let w = h[8];
        Some([h[0] / w, h[3] / w, h[1] / w, h[4] / w, h[2] / w, h[5] / w])
    }

    pub fn determinant(&self) -> f64 {
        let h = &self.0;
        det3([[h[0], h[1], h[2]], [h[3], h[4], h[5]], [h[6], h[7], h[8]]])
    }

    /// The affine `[a, b, c, d, e, f]` of `matrix()`.
    pub fn from_affine(a: [f64; 6]) -> Homography {
        Homography([a[0], a[2], a[4], a[1], a[3], a[5], 0.0, 0.0, 1.0])
    }

    /// `self` after `b`.
    pub fn mul(&self, b: &Homography) -> Homography {
        let (a, b) = (&self.0, &b.0);
        let mut out = [0.0; 9];
        for r in 0..3 {
            for c in 0..3 {
                out[r * 3 + c] = (0..3).map(|k| a[r * 3 + k] * b[k * 3 + c]).sum();
            }
        }
        Homography(out)
    }

    pub fn invert(&self) -> Option<Homography> {
        let det = self.determinant();
        if det.abs() < 1e-300 {
            return None;
        }
        let h = &self.0;
        let cof = |r0: usize, r1: usize, c0: usize, c1: usize| h[r0 * 3 + c0] * h[r1 * 3 + c1] - h[r0 * 3 + c1] * h[r1 * 3 + c0];
        let adj = [
            cof(1, 2, 1, 2),
            -cof(0, 2, 1, 2),
            cof(0, 1, 1, 2),
            -cof(1, 2, 0, 2),
            cof(0, 2, 0, 2),
            -cof(0, 1, 0, 2),
            cof(1, 2, 0, 1),
            -cof(0, 2, 0, 1),
            cof(0, 1, 0, 1),
        ];
        Some(Homography(adj.map(|v| v / det)))
    }

    /// `(X, Y, W)` of the point `(x, y, 1)`.
    pub fn apply(&self, x: f64, y: f64) -> [f64; 3] {
        let h = &self.0;
        [h[0] * x + h[1] * y + h[2], h[3] * x + h[4] * y + h[5], h[6] * x + h[7] * y + h[8]]
    }

    /// How much the map magnifies around `(x, y)`: the square root of its Jacobian determinant, `None` behind the viewer.
    fn magnification(&self, x: f64, y: f64) -> Option<f64> {
        let w = self.apply(x, y)[2];
        (w > W_MIN).then(|| (self.determinant().abs() / (w * w * w)).sqrt())
    }
}

/// Points nearer the eye than this `w` are clipped, as Chrome clips quads at `w <= 0`.
const W_MIN: f64 = 1e-5;

/// A source image mapped onto a target: `inv` takes the centre of a target pixel to source pixels; `region` (x, y, w, h)
/// is the box of target pixels the source can reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warp {
    pub inv: [f32; 9],
    pub region: [u32; 4],
}

/// The warp of the source rectangle `src` (x0, y0, x1, y1) through `map` (source to target pixels), limited to `within`.
pub fn warp(map: &Homography, src: [f64; 4], within: [f64; 4]) -> Option<Warp> {
    let inv = map.invert()?;
    let corners = [[src[0], src[1]], [src[2], src[1]], [src[2], src[3]], [src[0], src[3]]].map(|[x, y]| map.apply(x, y));
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        if a[2] > W_MIN {
            pts.push(a);
        }
        if (a[2] > W_MIN) != (b[2] > W_MIN) {
            let t = (W_MIN - a[2]) / (b[2] - a[2]);
            pts.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    if pts.is_empty() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &pts {
        let (x, y) = (p[0] / p[2], p[1] / p[2]);
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let (x0, y0) = ((x0.floor() - 1.0).max(within[0].floor()).max(0.0), (y0.floor() - 1.0).max(within[1].floor()).max(0.0));
    let (x1, y1) = ((x1.ceil() + 1.0).min(within[2].ceil()), (y1.ceil() + 1.0).min(within[3].ceil()));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(Warp { inv: inv.0.map(|v| v as f32), region: [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32] })
}

/// Largest edge of the texture a projected layer draws into.
pub const MAX_LAYER_EDGE: f64 = 4096.0;

/// Where a projected layer draws its content and how the result lands on the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerRaster {
    /// Texture pixels per page pixel.
    pub scale: f64,
    pub size: (u32, u32),
    /// Page pixels to texture pixels, `[a, b, c, d, e, f]`.
    pub raster: [f64; 6],
    pub warp: Warp,
}

/// The texture of a projected layer under the parent transform `parent` (page to target pixels), on a target of `target` size.
/// The scale is the largest magnification of the map over the layer, so the nearest part stays sharp.
pub fn plan_layer(parent: [f64; 6], p: &crate::Projection, target: (u32, u32)) -> Option<LayerRaster> {
    let b = p.bounds;
    if b.w <= 0.0 || b.h <= 0.0 {
        return None;
    }
    let full = Homography::from_affine(parent).mul(&Homography(p.matrix));
    let (bx, by, bw, bh) = (b.x as f64, b.y as f64, b.w as f64, b.h as f64);
    let samples = [(bx, by), (bx + bw, by), (bx, by + bh), (bx + bw, by + bh), (bx + bw / 2.0, by + bh / 2.0)];
    let wanted = samples.iter().filter_map(|(x, y)| full.magnification(*x, *y)).fold(0.0f64, f64::max);
    if wanted <= 0.0 {
        return None;
    }
    let scale = wanted.clamp(0.05, 8.0).min((MAX_LAYER_EDGE - 2.0) / bw.max(bh));
    let size = ((bw * scale).ceil() as u32 + 2, (bh * scale).ceil() as u32 + 2);
    let raster = [scale, 0.0, 0.0, scale, 1.0 - bx * scale, 1.0 - by * scale];
    let to_target = full.mul(&Homography::from_affine(raster).invert()?);
    let warp = warp(&to_target, [0.0, 0.0, size.0 as f64, size.1 as f64], [0.0, 0.0, target.0 as f64, target.1 as f64])?;
    Some(LayerRaster { scale, size, raster, warp })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotate_y_under_perspective_is_projective_and_faces_back_past_90_degrees() {
        let p = Mat4::perspective(500.0);
        let front = p.mul(&Mat4::rotate3d(0.0, 1.0, 0.0, 30f64.to_radians()));
        assert!(front.flatten().as_affine().is_none());
        assert!(!front.is_back_facing());
        let back = p.mul(&Mat4::rotate3d(0.0, 1.0, 0.0, 150f64.to_radians()));
        assert!(back.is_back_facing());
        assert!(Mat4::rotate3d(1.0, 0.0, 0.0, 180f64.to_radians()).is_back_facing());
    }

    #[test]
    fn a_2d_transform_and_translate_z_without_perspective_flatten_to_an_affine() {
        let m = Mat4::translate(5.0, 6.0, 70.0).mul(&Mat4::affine([2.0, 0.0, 0.0, 3.0, 1.0, 2.0]));
        assert_eq!(m.flatten().as_affine(), Some([2.0, 0.0, 0.0, 3.0, 6.0, 8.0]));
        let tilted = Mat4::rotate3d(1.0, 0.0, 0.0, 60f64.to_radians()).flatten().as_affine().unwrap();
        assert!((tilted[3] - 0.5).abs() < 1e-12, "{tilted:?}");
    }

    #[test]
    fn a_layer_behind_the_viewer_is_clipped_and_one_in_front_covers_its_quad() {
        let bounds = crate::Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let tilt = |deg: f64| {
            let o = Mat4::translate(50.0, 50.0, 0.0);
            let m = o.mul(&Mat4::perspective(100.0)).mul(&Mat4::rotate3d(0.0, 1.0, 0.0, deg.to_radians())).mul(&Mat4::translate(-50.0, -50.0, 0.0));
            crate::Projection { matrix: m.flatten().0, bounds }
        };
        let flat = plan_layer([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &tilt(0.0), (200, 200)).unwrap();
        assert_eq!(flat.size, (102, 102));
        assert_eq!(flat.warp.region, [0, 0, 102, 102]);
        let steep = plan_layer([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], &tilt(80.0), (200, 200)).unwrap();
        assert!(steep.warp.region[2] <= 200 && steep.scale > 1.0, "{steep:?}");
        let x = |w: &Warp, px: f32| {
            let i = w.inv;
            (i[0] * px + i[1] * 50.5 + i[2]) / (i[6] * px + i[7] * 50.5 + i[8])
        };
        assert!((x(&flat.warp, 10.5) - 11.5).abs() < 1e-4);
    }

    #[test]
    fn translate_z_toward_the_viewer_magnifies() {
        let m = Mat4::perspective(400.0).mul(&Mat4::translate(0.0, 0.0, 200.0)).flatten();
        let a = m.as_affine().unwrap();
        assert!((a[0] - 2.0).abs() < 1e-12 && (a[3] - 2.0).abs() < 1e-12, "{a:?}");
    }
}
