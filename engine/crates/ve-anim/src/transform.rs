//! `transform` lists, `translate`, `rotate` and `scale`. Lists of the same shape blend function by function; any other 2D pair
//! blends as one decomposed matrix, in 2D or in 3D when a function is 3D (CSS Transforms 2, "Interpolation of matrices").

use lightningcss::properties::transform::{Matrix, Matrix3d, Rotate, Scale, Transform, Translate};
use lightningcss::values::angle::Angle;
use lightningcss::values::length::{Length, LengthPercentage};
use lightningcss::values::percentage::NumberOrPercentage;

use crate::length::{lerp, lerp_len, lerp_lp, px_of, zero_len, zero_lp};

fn num(n: &NumberOrPercentage) -> f32 {
    match n {
        NumberOrPercentage::Number(v) => *v,
        NumberOrPercentage::Percentage(p) => p.0,
    }
}

fn deg(a: &Angle) -> f32 {
    a.to_degrees()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Translate,
    Scale,
    Rotate,
    RotateX,
    RotateY,
    Skew,
    Perspective,
    Matrix,
    Matrix4,
}

/// A transform function in its canonical form.
#[derive(Clone)]
enum Prim {
    Translate(LengthPercentage, LengthPercentage, Length),
    Scale(f32, f32, f32),
    Rotate(f32),
    RotateX(f32),
    RotateY(f32),
    Skew(f32, f32),
    Perspective(Length),
    Matrix([f32; 6]),
    Matrix4([f64; 16]),
}

impl Prim {
    fn kind(&self) -> Kind {
        match self {
            Prim::Translate(..) => Kind::Translate,
            Prim::Scale(..) => Kind::Scale,
            Prim::Rotate(_) => Kind::Rotate,
            Prim::RotateX(_) => Kind::RotateX,
            Prim::RotateY(_) => Kind::RotateY,
            Prim::Skew(..) => Kind::Skew,
            Prim::Perspective(_) => Kind::Perspective,
            Prim::Matrix(_) => Kind::Matrix,
            Prim::Matrix4(_) => Kind::Matrix4,
        }
    }

    fn identity(kind: Kind) -> Prim {
        match kind {
            Kind::Translate => Prim::Translate(zero_lp(), zero_lp(), zero_len()),
            Kind::Scale => Prim::Scale(1.0, 1.0, 1.0),
            Kind::Rotate => Prim::Rotate(0.0),
            Kind::RotateX => Prim::RotateX(0.0),
            Kind::RotateY => Prim::RotateY(0.0),
            Kind::Skew => Prim::Skew(0.0, 0.0),
            Kind::Perspective => Prim::Perspective(Length::Value(lightningcss::values::length::LengthValue::Px(f32::INFINITY))),
            Kind::Matrix => Prim::Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            Kind::Matrix4 => Prim::Matrix4(IDENT4),
        }
    }

    fn is_2d(&self) -> bool {
        match self {
            Prim::Translate(_, _, z) => px_of_len(z) == Some(0.0),
            Prim::Scale(_, _, z) => *z == 1.0,
            Prim::Rotate(_) | Prim::Skew(..) | Prim::Matrix(_) => true,
            Prim::RotateX(_) | Prim::RotateY(_) | Prim::Perspective(_) | Prim::Matrix4(_) => false,
        }
    }

    fn to_transform(&self) -> Transform {
        match self {
            Prim::Translate(x, y, z) => {
                if px_of_len(z) == Some(0.0) {
                    Transform::Translate(x.clone(), y.clone())
                } else {
                    Transform::Translate3d(x.clone(), y.clone(), z.clone())
                }
            }
            Prim::Scale(x, y, z) => {
                if *z == 1.0 {
                    Transform::Scale(NumberOrPercentage::Number(*x), NumberOrPercentage::Number(*y))
                } else {
                    Transform::Scale3d(NumberOrPercentage::Number(*x), NumberOrPercentage::Number(*y), NumberOrPercentage::Number(*z))
                }
            }
            Prim::Rotate(a) => Transform::Rotate(Angle::Deg(*a)),
            Prim::RotateX(a) => Transform::RotateX(Angle::Deg(*a)),
            Prim::RotateY(a) => Transform::RotateY(Angle::Deg(*a)),
            Prim::Skew(x, y) => Transform::Skew(Angle::Deg(*x), Angle::Deg(*y)),
            Prim::Perspective(l) => Transform::Perspective(l.clone()),
            Prim::Matrix([a, b, c, d, e, f]) => Transform::Matrix(Matrix { a: *a, b: *b, c: *c, d: *d, e: *e, f: *f }),
            Prim::Matrix4(m) => matrix3d(m),
        }
    }
}

fn px_of_len(l: &Length) -> Option<f32> {
    match l {
        Length::Value(v) => v.to_px(),
        Length::Calc(_) => None,
    }
}

/// `None` for a function the blend does not know (`rotate3d()`, `matrix3d()`).
fn prim(t: &Transform) -> Option<Prim> {
    Some(match t {
        Transform::Translate(x, y) => Prim::Translate(x.clone(), y.clone(), zero_len()),
        Transform::TranslateX(x) => Prim::Translate(x.clone(), zero_lp(), zero_len()),
        Transform::TranslateY(y) => Prim::Translate(zero_lp(), y.clone(), zero_len()),
        Transform::TranslateZ(z) => Prim::Translate(zero_lp(), zero_lp(), z.clone()),
        Transform::Translate3d(x, y, z) => Prim::Translate(x.clone(), y.clone(), z.clone()),
        Transform::Scale(x, y) => Prim::Scale(num(x), num(y), 1.0),
        Transform::ScaleX(x) => Prim::Scale(num(x), 1.0, 1.0),
        Transform::ScaleY(y) => Prim::Scale(1.0, num(y), 1.0),
        Transform::ScaleZ(z) => Prim::Scale(1.0, 1.0, num(z)),
        Transform::Scale3d(x, y, z) => Prim::Scale(num(x), num(y), num(z)),
        Transform::Rotate(a) | Transform::RotateZ(a) => Prim::Rotate(deg(a)),
        Transform::RotateX(a) => Prim::RotateX(deg(a)),
        Transform::RotateY(a) => Prim::RotateY(deg(a)),
        Transform::Skew(x, y) => Prim::Skew(deg(x), deg(y)),
        Transform::SkewX(x) => Prim::Skew(deg(x), 0.0),
        Transform::SkewY(y) => Prim::Skew(0.0, deg(y)),
        Transform::Perspective(l) => Prim::Perspective(l.clone()),
        Transform::Matrix(m) => Prim::Matrix([m.a, m.b, m.c, m.d, m.e, m.f]),
        Transform::Rotate3d(x, y, z, a) => Prim::Matrix4(axis_angle(*x as f64, *y as f64, *z as f64, deg(a) as f64)),
        Transform::Matrix3d(m) => {
            Prim::Matrix4([m.m11, m.m12, m.m13, m.m14, m.m21, m.m22, m.m23, m.m24, m.m31, m.m32, m.m33, m.m34, m.m41, m.m42, m.m43, m.m44].map(f64::from))
        }
    })
}

fn prims(list: &[Transform]) -> Option<Vec<Prim>> {
    list.iter().map(prim).collect()
}

fn lerp_prim(a: &Prim, b: &Prim, t: f64) -> Option<Prim> {
    Some(match (a, b) {
        (Prim::Translate(ax, ay, az), Prim::Translate(bx, by, bz)) => Prim::Translate(lerp_lp(ax, bx, t)?, lerp_lp(ay, by, t)?, lerp_len(az, bz, t)?),
        (Prim::Scale(ax, ay, az), Prim::Scale(bx, by, bz)) => Prim::Scale(lerp(*ax, *bx, t), lerp(*ay, *by, t), lerp(*az, *bz, t)),
        (Prim::Rotate(x), Prim::Rotate(y)) => Prim::Rotate(lerp(*x, *y, t)),
        (Prim::RotateX(x), Prim::RotateX(y)) => Prim::RotateX(lerp(*x, *y, t)),
        (Prim::RotateY(x), Prim::RotateY(y)) => Prim::RotateY(lerp(*x, *y, t)),
        (Prim::Skew(ax, ay), Prim::Skew(bx, by)) => Prim::Skew(lerp(*ax, *bx, t), lerp(*ay, *by, t)),
        (Prim::Perspective(x), Prim::Perspective(y)) => Prim::Perspective(lerp_len(x, y, t)?),
        (Prim::Matrix(x), Prim::Matrix(y)) => Prim::Matrix(lerp_matrix(*x, *y, t)),
        (Prim::Matrix4(x), Prim::Matrix4(y)) => Prim::Matrix4(lerp_matrix4(*x, *y, t)?),
        _ => return None,
    })
}

// ---- 2D matrices ---------------------------------------------------------------------------------------------------

/// `matrix(a, b, c, d, e, f)` as the column-vector matrix [[a c e] [b d f] [0 0 1]].
type M = [f32; 6];

fn mul(x: M, y: M) -> M {
    [
        x[0] * y[0] + x[2] * y[1],
        x[1] * y[0] + x[3] * y[1],
        x[0] * y[2] + x[2] * y[3],
        x[1] * y[2] + x[3] * y[3],
        x[0] * y[4] + x[2] * y[5] + x[4],
        x[1] * y[4] + x[3] * y[5] + x[5],
    ]
}

/// The matrix of a 2D function. `None` when a length needs a box or a font.
fn matrix_of(p: &Prim) -> Option<M> {
    Some(match p {
        Prim::Translate(x, y, _) => [1.0, 0.0, 0.0, 1.0, px_of(x)?, px_of(y)?],
        Prim::Scale(x, y, _) => [*x, 0.0, 0.0, *y, 0.0, 0.0],
        Prim::Rotate(a) => {
            let (s, c) = a.to_radians().sin_cos();
            [c, s, -s, c, 0.0, 0.0]
        }
        Prim::Skew(x, y) => [1.0, y.to_radians().tan(), x.to_radians().tan(), 1.0, 0.0, 0.0],
        Prim::Matrix(m) => *m,
        Prim::RotateX(_) | Prim::RotateY(_) | Prim::Perspective(_) | Prim::Matrix4(_) => return None,
    })
}

struct Decomposed {
    translate: [f32; 2],
    scale: [f32; 2],
    angle: f32,
    shear: f32,
}

/// `m = translate * rotate(angle) * [[1 shear] [0 1]] * scale`.
fn decompose(m: M) -> Option<Decomposed> {
    let [a, b, c, d, e, f] = m;
    let sx = a.hypot(b);
    if sx == 0.0 {
        return None;
    }
    let (ux, uy) = (a / sx, b / sx);
    let k = ux * c + uy * d;
    let sy = -uy * c + ux * d;
    if sy == 0.0 {
        return None;
    }
    Some(Decomposed { translate: [e, f], scale: [sx, sy], angle: uy.atan2(ux).to_degrees(), shear: k / sy })
}

fn recompose(d: &Decomposed) -> M {
    let (s, c) = d.angle.to_radians().sin_cos();
    let [sx, sy] = d.scale;
    [c * sx, s * sx, sy * (c * d.shear - s), sy * (s * d.shear + c), d.translate[0], d.translate[1]]
}

fn lerp_matrix(x: M, y: M, t: f64) -> M {
    match (decompose(x), decompose(y)) {
        (Some(a), Some(mut b)) => {
            let mut angle_a = a.angle;
            let mut angle_b = b.angle;
            if angle_b - angle_a > 180.0 {
                angle_a += 360.0;
            } else if angle_a - angle_b > 180.0 {
                angle_b += 360.0;
            }
            b.angle = angle_b;
            recompose(&Decomposed {
                translate: [lerp(a.translate[0], b.translate[0], t), lerp(a.translate[1], b.translate[1], t)],
                scale: [lerp(a.scale[0], b.scale[0], t), lerp(a.scale[1], b.scale[1], t)],
                angle: lerp(angle_a, angle_b, t),
                shear: lerp(a.shear, b.shear, t),
            })
        }
        _ => {
            let mut out = [0.0; 6];
            for (i, o) in out.iter_mut().enumerate() {
                *o = lerp(x[i], y[i], t);
            }
            out
        }
    }
}

fn list_matrix(list: &[Prim]) -> Option<M> {
    let mut acc: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for p in list {
        acc = mul(acc, matrix_of(p)?);
    }
    Some(acc)
}

pub(crate) fn lerp_transform(a: &[Transform], b: &[Transform], t: f64) -> Option<Vec<Transform>> {
    let (pa, pb) = (prims(a)?, prims(b)?);
    let common = pa.len().min(pb.len());
    let same_shape = pa.iter().zip(&pb).all(|(x, y)| x.kind() == y.kind());
    if !same_shape {
        if pa.iter().chain(&pb).any(|p| !p.is_2d()) {
            return Some(vec![matrix3d(&lerp_matrix4(list_matrix4(&pa)?, list_matrix4(&pb)?, t)?)]);
        }
        return Some(vec![Prim::Matrix(lerp_matrix(list_matrix(&pa)?, list_matrix(&pb)?, t)).to_transform()]);
    }
    let mut out = Vec::with_capacity(pa.len().max(pb.len()));
    for i in 0..common {
        out.push(lerp_prim(&pa[i], &pb[i], t)?.to_transform());
    }
    for p in &pa[common..] {
        out.push(lerp_prim(p, &Prim::identity(p.kind()), t)?.to_transform());
    }
    for p in &pb[common..] {
        out.push(lerp_prim(&Prim::identity(p.kind()), p, t)?.to_transform());
    }
    Some(out)
}

// ---- 3D matrices ---------------------------------------------------------------------------------------------------

const IDENT4: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// `matrix3d()` order: `m[col * 4 + row]`, so the translation is `m[12..15]` and the perspective row is `m[3], m[7], m[11], m[15]`.
type M4 = [f64; 16];

fn matrix3d(m: &M4) -> Transform {
    let f = |i: usize| m[i] as f32;
    Transform::Matrix3d(Matrix3d {
        m11: f(0),
        m12: f(1),
        m13: f(2),
        m14: f(3),
        m21: f(4),
        m22: f(5),
        m23: f(6),
        m24: f(7),
        m31: f(8),
        m32: f(9),
        m33: f(10),
        m34: f(11),
        m41: f(12),
        m42: f(13),
        m43: f(14),
        m44: f(15),
    })
}

fn mul4(x: &M4, y: &M4) -> M4 {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| x[k * 4 + r] * y[c * 4 + k]).sum();
        }
    }
    out
}

fn axis_angle(x: f64, y: f64, z: f64, deg: f64) -> M4 {
    let len = (x * x + y * y + z * z).sqrt();
    if len == 0.0 {
        return IDENT4;
    }
    let (x, y, z) = (x / len, y / len, z / len);
    let (s, c) = deg.to_radians().sin_cos();
    let k = 1.0 - c;
    [
        1.0 - k * (y * y + z * z),
        k * x * y + s * z,
        k * x * z - s * y,
        0.0,
        k * x * y - s * z,
        1.0 - k * (x * x + z * z),
        k * y * z + s * x,
        0.0,
        k * x * z + s * y,
        k * y * z - s * x,
        1.0 - k * (x * x + y * y),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

fn matrix4_of(p: &Prim) -> Option<M4> {
    let mut m = IDENT4;
    match p {
        Prim::Translate(x, y, z) => {
            m[12] = px_of(x)? as f64;
            m[13] = px_of(y)? as f64;
            m[14] = px_of_len(z)? as f64;
        }
        Prim::Scale(x, y, z) => {
            m[0] = *x as f64;
            m[5] = *y as f64;
            m[10] = *z as f64;
        }
        Prim::Rotate(a) => return Some(axis_angle(0.0, 0.0, 1.0, *a as f64)),
        Prim::RotateX(a) => return Some(axis_angle(1.0, 0.0, 0.0, *a as f64)),
        Prim::RotateY(a) => return Some(axis_angle(0.0, 1.0, 0.0, *a as f64)),
        Prim::Skew(x, y) => {
            m[4] = (*x as f64).to_radians().tan();
            m[1] = (*y as f64).to_radians().tan();
        }
        Prim::Perspective(l) => {
            let d = px_of_len(l)? as f64;
            if d.is_finite() && d != 0.0 {
                m[11] = -1.0 / d;
            }
        }
        Prim::Matrix([a, b, c, d, e, f]) => {
            m[0] = *a as f64;
            m[1] = *b as f64;
            m[4] = *c as f64;
            m[5] = *d as f64;
            m[12] = *e as f64;
            m[13] = *f as f64;
        }
        Prim::Matrix4(m4) => return Some(*m4),
    }
    Some(m)
}

fn list_matrix4(list: &[Prim]) -> Option<M4> {
    let mut acc = IDENT4;
    for p in list {
        acc = mul4(&acc, &matrix4_of(p)?);
    }
    Some(acc)
}

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn comb(a: V3, b: V3, k: f64) -> V3 {
    [a[0] - k * b[0], a[1] - k * b[1], a[2] - k * b[2]]
}

fn unit(a: V3) -> (V3, f64) {
    let n = dot(a, a).sqrt();
    ([a[0] / n, a[1] / n, a[2] / n], n)
}

fn det4(m: &M4) -> f64 {
    let a = |r: usize, c: usize| m[c * 4 + r];
    let minor = |skip_r: usize, skip_c: usize| {
        let rows: Vec<usize> = (0..4).filter(|r| *r != skip_r).collect();
        let cols: Vec<usize> = (0..4).filter(|c| *c != skip_c).collect();
        let e = |i: usize, j: usize| a(rows[i], cols[j]);
        e(0, 0) * (e(1, 1) * e(2, 2) - e(1, 2) * e(2, 1)) - e(0, 1) * (e(1, 0) * e(2, 2) - e(1, 2) * e(2, 0))
            + e(0, 2) * (e(1, 0) * e(2, 1) - e(1, 1) * e(2, 0))
    };
    (0..4).map(|c| if c % 2 == 0 { 1.0 } else { -1.0 } * a(0, c) * minor(0, c)).sum()
}

/// Solves `m * x = rhs` by Cramer's rule; `None` when `m` is singular.
fn solve4(m: &M4, rhs: [f64; 4]) -> Option<[f64; 4]> {
    let d = det4(m);
    if d == 0.0 || !d.is_finite() {
        return None;
    }
    let mut out = [0.0; 4];
    for (c, o) in out.iter_mut().enumerate() {
        let mut k = *m;
        k[c * 4..c * 4 + 4].copy_from_slice(&rhs);
        *o = det4(&k) / d;
    }
    Some(out)
}

struct Decomposed4 {
    perspective: [f64; 4],
    translate: V3,
    scale: V3,
    skew: V3,
    quat: [f64; 4],
}

/// CSS Transforms 2, "Decomposing a 3D matrix".
fn decompose4(m: &M4) -> Option<Decomposed4> {
    if m[15] == 0.0 || m.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut a: M4 = m.map(|v| v / m[15]);
    let mut p = a;
    for c in 0..3 {
        p[c * 4 + 3] = 0.0;
    }
    p[15] = 1.0;
    if det4(&p) == 0.0 {
        return None;
    }
    let mut perspective = [0.0, 0.0, 0.0, 1.0];
    if a[3] != 0.0 || a[7] != 0.0 || a[11] != 0.0 {
        let mut pt = p;
        for r in 0..4 {
            for c in 0..4 {
                pt[c * 4 + r] = p[r * 4 + c];
            }
        }
        perspective = solve4(&pt, [a[3], a[7], a[11], a[15]])?;
    }
    let translate = [a[12], a[13], a[14]];
    a[3] = 0.0;
    a[7] = 0.0;
    a[11] = 0.0;
    a[15] = 1.0;
    let mut r0 = [a[0], a[1], a[2]];
    let mut r1 = [a[4], a[5], a[6]];
    let mut r2 = [a[8], a[9], a[10]];
    let (u0, mut sx) = unit(r0);
    r0 = u0;
    let mut xy = dot(r0, r1);
    r1 = comb(r1, r0, xy);
    let (u1, mut sy) = unit(r1);
    r1 = u1;
    xy /= sy;
    let mut xz = dot(r0, r2);
    r2 = comb(r2, r0, xz);
    let mut yz = dot(r1, r2);
    r2 = comb(r2, r1, yz);
    let (u2, mut sz) = unit(r2);
    r2 = u2;
    xz /= sz;
    yz /= sz;
    if [sx, sy, sz].iter().any(|s| *s == 0.0 || !s.is_finite()) {
        return None;
    }
    if dot(r0, cross(r1, r2)) < 0.0 {
        sx = -sx;
        sy = -sy;
        sz = -sz;
        for r in [&mut r0, &mut r1, &mut r2] {
            *r = [-r[0], -r[1], -r[2]];
        }
    }
    let root = |v: f64| 0.5 * v.max(0.0).sqrt();
    let mut qx = root(1.0 + r0[0] - r1[1] - r2[2]);
    let mut qy = root(1.0 - r0[0] + r1[1] - r2[2]);
    let mut qz = root(1.0 - r0[0] - r1[1] + r2[2]);
    let qw = root(1.0 + r0[0] + r1[1] + r2[2]);
    if r2[1] > r1[2] {
        qx = -qx;
    }
    if r0[2] > r2[0] {
        qy = -qy;
    }
    if r1[0] > r0[1] {
        qz = -qz;
    }
    Some(Decomposed4 { perspective, translate, scale: [sx, sy, sz], skew: [xy, xz, yz], quat: [qx, qy, qz, qw] })
}

/// `M = P * T * R * K * S`.
fn recompose4(d: &Decomposed4) -> M4 {
    let mut pm = IDENT4;
    pm[3] = d.perspective[0];
    pm[7] = d.perspective[1];
    pm[11] = d.perspective[2];
    pm[15] = d.perspective[3];
    let mut tm = IDENT4;
    tm[12..15].copy_from_slice(&d.translate);
    let [x, y, z, w] = d.quat;
    let rm: M4 = [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
        0.0,
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
        0.0,
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let mut km = IDENT4;
    km[4] = d.skew[0];
    km[8] = d.skew[1];
    km[9] = d.skew[2];
    let mut sm = IDENT4;
    sm[0] = d.scale[0];
    sm[5] = d.scale[1];
    sm[10] = d.scale[2];
    mul4(&mul4(&mul4(&mul4(&pm, &tm), &rm), &km), &sm)
}

fn slerp(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
    let dot = (0..4).map(|i| a[i] * b[i]).sum::<f64>().clamp(-1.0, 1.0);
    if dot > 0.9995 {
        let v: Vec<f64> = (0..4).map(|i| a[i] + (b[i] - a[i]) * t).collect();
        let n = v.iter().map(|c| c * c).sum::<f64>().sqrt();
        return [v[0] / n, v[1] / n, v[2] / n, v[3] / n];
    }
    let theta = dot.acos();
    let (ka, kb) = (((1.0 - t) * theta).sin() / theta.sin(), (t * theta).sin() / theta.sin());
    [0, 1, 2, 3].map(|i| a[i] * ka + b[i] * kb)
}

fn lerp_matrix4(x: M4, y: M4, t: f64) -> Option<M4> {
    let (Some(a), Some(b)) = (decompose4(&x), decompose4(&y)) else {
        return Some(if t < 0.5 { x } else { y });
    };
    let mix3 = |p: V3, q: V3| [0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * t);
    Some(recompose4(&Decomposed4 {
        perspective: [0, 1, 2, 3].map(|i| a.perspective[i] + (b.perspective[i] - a.perspective[i]) * t),
        translate: mix3(a.translate, b.translate),
        scale: mix3(a.scale, b.scale),
        skew: mix3(a.skew, b.skew),
        quat: slerp(a.quat, b.quat, t),
    }))
}

// ---- translate, rotate, scale --------------------------------------------------------------------------------------

pub(crate) fn lerp_translate(a: &Translate, b: &Translate, t: f64) -> Option<Translate> {
    let parts = |v: &Translate| match v {
        Translate::None => (zero_lp(), zero_lp(), zero_len()),
        Translate::XYZ { x, y, z } => (x.clone(), y.clone(), z.clone()),
    };
    let ((ax, ay, az), (bx, by, bz)) = (parts(a), parts(b));
    Some(Translate::XYZ { x: lerp_lp(&ax, &bx, t)?, y: lerp_lp(&ay, &by, t)?, z: lerp_len(&az, &bz, t)? })
}

pub(crate) fn lerp_rotate(a: &Rotate, b: &Rotate, t: f64) -> Option<Rotate> {
    let parts = |v: &Rotate, other: &Rotate| match (v, other) {
        (Rotate::XYZ { x, y, z, angle }, _) => (*x, *y, *z, deg(angle)),
        (Rotate::None, Rotate::XYZ { x, y, z, .. }) => (*x, *y, *z, 0.0),
        (Rotate::None, Rotate::None) => (0.0, 0.0, 1.0, 0.0),
    };
    let ((ax, ay, az, aa), (bx, by, bz, ba)) = (parts(a, b), parts(b, a));
    if (ax, ay, az) != (bx, by, bz) {
        return None;
    }
    Some(Rotate::XYZ { x: ax, y: ay, z: az, angle: Angle::Deg(lerp(aa, ba, t)) })
}

pub(crate) fn lerp_scale(a: &Scale, b: &Scale, t: f64) -> Option<Scale> {
    let parts = |v: &Scale| match v {
        Scale::None => (1.0, 1.0, 1.0),
        Scale::XYZ { x, y, z } => (num(x), num(y), num(z)),
    };
    let ((ax, ay, az), (bx, by, bz)) = (parts(a), parts(b));
    Some(Scale::XYZ {
        x: NumberOrPercentage::Number(lerp(ax, bx, t)),
        y: NumberOrPercentage::Number(lerp(ay, by, t)),
        z: NumberOrPercentage::Number(lerp(az, bz, t)),
    })
}
