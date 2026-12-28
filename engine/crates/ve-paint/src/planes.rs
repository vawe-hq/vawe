//! The drawing order of the planes of a 3D rendering context: a BSP tree, as in Chrome. The first plane in DOM order divides the
//! rest into those behind it and those in front, the viewer looking down -z. A plane that crosses it is cut in two where they meet.

use crate::transform3d::Mat4;
use ve_layout::Rect;

/// Distances in page pixels under this count as on the plane.
const ON_PLANE: f64 = 0.01;
/// The back piece runs this far under the front one, in page pixels: two antialiased edges on one line let the ground through.
const SEAM: f64 = 0.5;
/// The part of a plane nearer to the viewer than this share of the perspective is off every frame.
const MIN_W: f64 = 0.01;

/// Corners in the space the planes share: page pixels after the projection, z towards the viewer.
type Polygon = Vec<[f64; 3]>;

pub struct Plane {
    /// The border box, which decides the order.
    hull: Polygon,
    /// Everything the plane draws.
    ink: Polygon,
}

impl Plane {
    pub fn new(map: &Mat4, border_box: Rect, ink: Rect) -> Plane {
        Plane { hull: mapped(map, border_box), ink: mapped(map, ink) }
    }
}

#[derive(Clone)]
pub struct Piece {
    pub plane: usize,
    /// The plane was cut: draw only what `ink` covers.
    pub cut: bool,
    pub ink: Polygon,
    hull: Polygon,
}

fn mapped(map: &Mat4, r: Rect) -> Polygon {
    let (x0, y0, x1, y1) = (r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64);
    let seen = keep(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], |[x, y]| map.w(x, y) - MIN_W);
    seen.into_iter().map(|[x, y]| map.project(x, y)).collect()
}

/// The part of a convex polygon where the linear function `d` is 0 or more.
fn keep<const N: usize>(polygon: &[[f64; N]], d: impl Fn([f64; N]) -> f64) -> Vec<[f64; N]> {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (d(a), d(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da < 0.0) != (db < 0.0) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + t * (b[k] - a[k])));
        }
    }
    out
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A plane through `point` with a unit normal towards the viewer.
struct Facing {
    point: [f64; 3],
    normal: [f64; 3],
}

impl Facing {
    /// `None` for a polygon with no area.
    fn of(polygon: &[[f64; 3]]) -> Option<Facing> {
        let point = *polygon.first()?;
        let mut n = [0.0; 3];
        for pair in polygon.windows(2) {
            let [u, v] = [pair[0], pair[1]].map(|p| [p[0] - point[0], p[1] - point[1], p[2] - point[2]]);
            n[0] += u[1] * v[2] - u[2] * v[1];
            n[1] += u[2] * v[0] - u[0] * v[2];
            n[2] += u[0] * v[1] - u[1] * v[0];
        }
        let len = dot(n, n).sqrt();
        let turn = if n[2] < 0.0 { -len } else { len };
        (len > 0.0).then(|| Facing { point, normal: n.map(|c| c / turn) })
    }

    fn distance(&self, p: [f64; 3]) -> f64 {
        dot(self.normal, [p[0] - self.point[0], p[1] - self.point[1], p[2] - self.point[2]])
    }

    /// How much the distance to this plane changes per page pixel on the screen, for points of `other`.
    fn slope_over(&self, other: &Facing) -> f64 {
        let (n, m) = (self.normal, other.normal);
        if m[2] < 1e-6 {
            return 0.0;
        }
        (n[0] - n[2] * m[0] / m[2]).hypot(n[1] - n[2] * m[1] / m[2])
    }
}

pub fn back_to_front(planes: Vec<Plane>) -> Vec<Piece> {
    let whole = planes.into_iter().enumerate().map(|(plane, p)| Piece { plane, cut: false, ink: p.ink, hull: p.hull }).collect();
    let mut out = Vec::new();
    sort(whole, &mut out);
    out
}

fn sort(pieces: Vec<Piece>, out: &mut Vec<Piece>) {
    let mut pieces = pieces.into_iter();
    let Some(root) = pieces.next() else { return };
    let facing = Facing::of(&root.hull);
    let (mut back, mut front) = (Vec::new(), Vec::new());
    for piece in pieces {
        let Some(f) = &facing else {
            front.push(piece);
            continue;
        };
        let (near, far) = piece.hull.iter().map(|p| f.distance(*p)).fold((0.0_f64, 0.0_f64), |(n, r), d| (n.max(d), r.min(d)));
        if far >= -ON_PLANE {
            front.push(piece);
        } else if near <= ON_PLANE {
            back.push(piece);
        } else {
            let under = SEAM * Facing::of(&piece.hull).map_or(0.0, |own| f.slope_over(&own));
            back.push(part(&piece, |p| under - f.distance(p), |p| -f.distance(p)));
            front.push(part(&piece, |p| f.distance(p), |p| f.distance(p)));
        }
    }
    sort(back, out);
    out.push(root);
    sort(front, out);
}

fn part(piece: &Piece, ink: impl Fn([f64; 3]) -> f64, hull: impl Fn([f64; 3]) -> f64) -> Piece {
    Piece { plane: piece.plane, cut: true, ink: keep(&piece.ink, ink), hull: keep(&piece.hull, hull) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned(deg: f64, z: f64) -> Plane {
        let map = Mat4::translate(0.0, 0.0, z).mul(&Mat4::rotate3d(0.0, 1.0, 0.0, deg.to_radians()));
        Plane::new(&map, Rect { x: -50.0, y: -50.0, w: 100.0, h: 100.0 }, Rect { x: -60.0, y: -60.0, w: 120.0, h: 120.0 })
    }

    fn order(planes: Vec<Plane>) -> Vec<(usize, bool)> {
        back_to_front(planes).iter().map(|p| (p.plane, p.cut)).collect()
    }

    #[test]
    fn planes_that_do_not_cross_stay_whole() {
        assert_eq!(order(vec![turned(0.0, 5.0), turned(0.0, -5.0), turned(0.0, 20.0)]), [(1, false), (0, false), (2, false)]);
        assert_eq!(order(vec![turned(0.0, 0.0), turned(0.0, 0.0)]), [(0, false), (1, false)], "coplanar planes keep the DOM order");
    }

    #[test]
    fn a_crossing_plane_is_cut_where_the_two_meet() {
        let pieces = back_to_front(vec![turned(40.0, 0.0), turned(-40.0, 0.0)]);
        assert_eq!(pieces.iter().map(|p| (p.plane, p.cut)).collect::<Vec<_>>(), [(1, true), (0, false), (1, true)]);
        let xs = |p: &Piece| p.ink.iter().map(|c| c[0]).fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
        let edge = 60.0 * 40f64.to_radians().cos();
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
        assert!(near(xs(&pieces[0]), (-edge, SEAM)), "{:?}", xs(&pieces[0]));
        assert!(near(xs(&pieces[2]), (0.0, edge)), "{:?}", xs(&pieces[2]));
    }

    #[test]
    fn three_planes_through_one_axis_give_five_pieces() {
        assert_eq!(order(vec![turned(0.0, 0.0), turned(60.0, 0.0), turned(-60.0, 0.0)]).len(), 5);
    }

    #[test]
    fn a_plane_that_passes_the_viewer_keeps_only_the_part_in_front_of_them() {
        let map = Mat4::perspective(100.0).mul(&Mat4::rotate3d(0.0, 1.0, 0.0, 80f64.to_radians()));
        let r = Rect { x: -300.0, y: -10.0, w: 600.0, h: 20.0 };
        let plane = Plane::new(&map, r, r);
        assert!(plane.hull.iter().all(|p| p.iter().all(|c| c.is_finite())));
        assert!(plane.hull.len() == 4 && Facing::of(&plane.hull).is_some());
    }
}
