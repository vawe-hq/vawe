//! Path building with the canvas rules: points arrive in user space and are stored through the matrix of the moment.

use kurbo::{Affine, Arc, BezPath, PathEl, Point, RoundedRect, RoundedRectRadii, Shape, Vec2};

pub struct Pen<'a> {
    pub path: &'a mut BezPath,
    pub ctm: Affine,
}

impl Pen<'_> {
    fn map(&self, x: f64, y: f64) -> Point {
        self.ctm * Point::new(x, y)
    }

    fn subpath_start(&self) -> Option<Point> {
        self.path.elements().iter().rev().find_map(|e| if let PathEl::MoveTo(p) = e { Some(*p) } else { None })
    }

    fn closed(&self) -> bool {
        matches!(self.path.elements().last(), Some(PathEl::ClosePath))
    }

    /// A segment needs a subpath: open one at the start of the last subpath after a close.
    fn ensure(&mut self, x: f64, y: f64) {
        if self.path.elements().is_empty() {
            let p = self.map(x, y);
            self.path.move_to(p);
        } else if self.closed()
            && let Some(s) = self.subpath_start()
        {
            self.path.move_to(s);
        }
    }

    fn user_current(&self) -> Option<Point> {
        let inv = self.ctm.inverse();
        if !inv.is_finite() {
            return None;
        }
        self.path.current_position().map(|p| inv * p)
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        if ![x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        let p = self.map(x, y);
        self.path.move_to(p);
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        if ![x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        if self.path.elements().is_empty() {
            self.move_to(x, y);
            return;
        }
        self.ensure(x, y);
        let p = self.map(x, y);
        self.path.line_to(p);
    }

    pub fn close(&mut self) {
        if !self.path.elements().is_empty() && !self.closed() {
            self.path.close_path();
        }
    }

    pub fn quad_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        if ![cx, cy, x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        self.ensure(cx, cy);
        let (c, p) = (self.map(cx, cy), self.map(x, y));
        self.path.quad_to(c, p);
    }

    pub fn bezier_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
        if ![c1x, c1y, c2x, c2y, x, y].iter().all(|v| v.is_finite()) {
            return;
        }
        self.ensure(c1x, c1y);
        let (a, b, p) = (self.map(c1x, c1y), self.map(c2x, c2y), self.map(x, y));
        self.path.curve_to(a, b, p);
    }

    #[allow(clippy::too_many_arguments, reason = "the parameters of CanvasPath.ellipse()")]
    pub fn ellipse(&mut self, x: f64, y: f64, rx: f64, ry: f64, rot: f64, a0: f64, a1: f64, ccw: bool) {
        if ![x, y, rx, ry, rot, a0, a1].iter().all(|v| v.is_finite()) || rx < 0.0 || ry < 0.0 {
            return;
        }
        let tau = std::f64::consts::TAU;
        let sweep = if !ccw {
            if a1 - a0 >= tau { tau } else { (a1 - a0).rem_euclid(tau) }
        } else if a0 - a1 >= tau {
            -tau
        } else {
            -((a0 - a1).rem_euclid(tau))
        };
        let arc = Arc::new(Point::new(x, y), Vec2::new(rx, ry), a0, sweep, rot);
        let start = Point::new(x, y) + Vec2::new(rx * a0.cos(), ry * a0.sin());
        let start = if rot != 0.0 { Affine::rotate_about(rot, Point::new(x, y)) * start } else { start };
        self.line_to(start.x, start.y);
        let ctm = self.ctm;
        for el in arc.append_iter(0.05) {
            match el {
                PathEl::CurveTo(a, b, p) => self.path.curve_to(ctm * a, ctm * b, ctm * p),
                PathEl::QuadTo(a, p) => self.path.quad_to(ctm * a, ctm * p),
                PathEl::LineTo(p) => self.path.line_to(ctm * p),
                _ => {}
            }
        }
    }

    pub fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64, ccw: bool) {
        self.ellipse(x, y, r, r, 0.0, a0, a1, ccw);
    }

    pub fn arc_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, r: f64) {
        if ![x1, y1, x2, y2, r].iter().all(|v| v.is_finite()) || r < 0.0 {
            return;
        }
        if self.path.elements().is_empty() {
            self.move_to(x1, y1);
        }
        let Some(p0) = self.user_current() else { return };
        let (p1, p2) = (Point::new(x1, y1), Point::new(x2, y2));
        let (v0, v2) = (p0 - p1, p2 - p1);
        let cross = v0.cross(v2);
        if p0 == p1 || p1 == p2 || r == 0.0 || cross.abs() < 1e-12 {
            self.line_to(x1, y1);
            return;
        }
        let (l0, l2) = (v0.hypot(), v2.hypot());
        let (u0, u2) = (v0 / l0, v2 / l2);
        let cos = u0.dot(u2).clamp(-1.0, 1.0);
        let half = (cos.acos()) / 2.0;
        let dist = r / half.tan();
        let t0 = p1 + u0 * dist;
        let t1 = p1 + u2 * dist;
        let bis = (u0 + u2).normalize();
        let center = p1 + bis * (r / half.sin());
        let a_start = (t0 - center).atan2();
        let a_end = (t1 - center).atan2();
        let ccw = cross > 0.0;
        self.line_to(t0.x, t0.y);
        self.arc(center.x, center.y, r, a_start, a_end, ccw);
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        if ![x, y, w, h].iter().all(|v| v.is_finite()) {
            return;
        }
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close();
        self.move_to(x, y);
    }

    /// `radii` is the canvas list: 1 to 4 values, in the order top-left, top-right, bottom-right, bottom-left.
    pub fn round_rect(&mut self, x: f64, y: f64, w: f64, h: f64, radii: &[f64]) {
        if ![x, y, w, h].iter().all(|v| v.is_finite()) || radii.iter().any(|r| !r.is_finite() || *r < 0.0) {
            return;
        }
        let r = match radii {
            [a] => [*a; 4],
            [a, b] => [*a, *b, *a, *b],
            [a, b, c] => [*a, *b, *c, *b],
            [a, b, c, d] => [*a, *b, *c, *d],
            _ => [0.0; 4],
        };
        let (x0, x1) = if w < 0.0 { (x + w, x) } else { (x, x + w) };
        let (y0, y1) = if h < 0.0 { (y + h, y) } else { (y, y + h) };
        let (w, h) = (x1 - x0, y1 - y0);
        let scale = [(w / (r[0] + r[1]).max(1e-9)), (w / (r[3] + r[2]).max(1e-9)), (h / (r[0] + r[3]).max(1e-9)), (h / (r[1] + r[2]).max(1e-9))]
            .into_iter()
            .fold(1.0f64, f64::min);
        let r: Vec<f64> = r.iter().map(|v| v * scale).collect();
        let rr = RoundedRect::new(x0, y0, x1, y1, RoundedRectRadii::new(r[0], r[1], r[2], r[3]));
        let ctm = self.ctm;
        for el in rr.path_elements(0.05) {
            match el {
                PathEl::MoveTo(p) => self.path.move_to(ctm * p),
                PathEl::LineTo(p) => self.path.line_to(ctm * p),
                PathEl::QuadTo(a, p) => self.path.quad_to(ctm * a, ctm * p),
                PathEl::CurveTo(a, b, p) => self.path.curve_to(ctm * a, ctm * b, ctm * p),
                PathEl::ClosePath => self.path.close_path(),
            }
        }
        self.move_to(x0, y0);
    }
}
