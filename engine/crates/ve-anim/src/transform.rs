//! `transform` lists, `translate`, `rotate` and `scale`. Lists of the same shape blend function by function; any other 2D pair
//! blends as one decomposed matrix (CSS Transforms 1, "Interpolation of matrices").

use lightningcss::properties::transform::{Matrix, Rotate, Scale, Transform, Translate};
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
        }
    }

    fn is_2d(&self) -> bool {
        match self {
            Prim::Translate(_, _, z) => px_of_len(z) == Some(0.0),
            Prim::Scale(_, _, z) => *z == 1.0,
            Prim::Rotate(_) | Prim::Skew(..) | Prim::Matrix(_) => true,
            Prim::RotateX(_) | Prim::RotateY(_) | Prim::Perspective(_) => false,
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
        Transform::Rotate3d(..) | Transform::Matrix3d(_) => return None,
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
        Prim::RotateX(_) | Prim::RotateY(_) | Prim::Perspective(_) => return None,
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
            return None;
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
