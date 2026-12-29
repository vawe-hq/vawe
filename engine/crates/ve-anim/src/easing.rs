//! CSS easing functions (css-easing-1 and the `linear()` function of css-easing-2).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    Start,
    End,
    None,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Easing {
    Linear,
    CubicBezier(f64, f64, f64, f64),
    Steps(u32, Jump),
    /// `linear(...)` with every input resolved and non-decreasing.
    LinearPoints(Vec<(f64, f64)>),
}

impl Easing {
    pub const EASE: Easing = Easing::CubicBezier(0.25, 0.1, 0.25, 1.0);
    pub const EASE_IN: Easing = Easing::CubicBezier(0.42, 0.0, 1.0, 1.0);
    pub const EASE_OUT: Easing = Easing::CubicBezier(0.0, 0.0, 0.58, 1.0);
    pub const EASE_IN_OUT: Easing = Easing::CubicBezier(0.42, 0.0, 0.58, 1.0);

    pub fn apply(&self, x: f64) -> f64 {
        self.apply_with_flag(x, false)
    }

    /// `before_flag` decides the side of a step jump when `x` sits exactly on one.
    pub fn apply_with_flag(&self, x: f64, before_flag: bool) -> f64 {
        match self {
            Easing::Linear => x,
            Easing::Steps(n, jump) => steps(*n, *jump, x, before_flag),
            Easing::CubicBezier(x1, y1, x2, y2) => cubic_bezier(*x1, *y1, *x2, *y2, x),
            Easing::LinearPoints(points) => linear_points(points, x),
        }
    }

    /// The easing as `getComputedStyle` and `getKeyframes()` print it.
    pub fn text(&self) -> String {
        match self {
            Easing::Linear => "linear".into(),
            e if *e == Easing::EASE => "ease".into(),
            e if *e == Easing::EASE_IN => "ease-in".into(),
            e if *e == Easing::EASE_OUT => "ease-out".into(),
            e if *e == Easing::EASE_IN_OUT => "ease-in-out".into(),
            Easing::CubicBezier(x1, y1, x2, y2) => format!("cubic-bezier({x1}, {y1}, {x2}, {y2})"),
            Easing::Steps(n, Jump::End) => format!("steps({n})"),
            Easing::Steps(n, Jump::Start) => format!("steps({n}, start)"),
            Easing::Steps(n, Jump::None) => format!("steps({n}, jump-none)"),
            Easing::Steps(n, Jump::Both) => format!("steps({n}, jump-both)"),
            Easing::LinearPoints(points) => {
                let stops: Vec<String> = points.iter().map(|(at, out)| format!("{} {}%", short(*out), short(at * 100.0))).collect();
                format!("linear({})", stops.join(", "))
            }
        }
    }

    /// Parses a CSS `<easing-function>`; `None` when the text is not one.
    pub fn parse(text: &str) -> Option<Easing> {
        let text = text.trim().to_ascii_lowercase();
        match text.as_str() {
            "linear" => return Some(Easing::Linear),
            "ease" => return Some(Easing::EASE),
            "ease-in" => return Some(Easing::EASE_IN),
            "ease-out" => return Some(Easing::EASE_OUT),
            "ease-in-out" => return Some(Easing::EASE_IN_OUT),
            "step-start" => return Some(Easing::Steps(1, Jump::Start)),
            "step-end" => return Some(Easing::Steps(1, Jump::End)),
            _ => {}
        }
        let (name, args) = text.strip_suffix(')')?.split_once('(')?;
        let args: Vec<&str> = args.split(',').map(str::trim).collect();
        match name.trim() {
            "cubic-bezier" => {
                let v: Vec<f64> = args.iter().map(|a| a.parse::<f64>().ok()).collect::<Option<_>>()?;
                if v.len() != 4 || !(0.0..=1.0).contains(&v[0]) || !(0.0..=1.0).contains(&v[2]) || v.iter().any(|n| !n.is_finite()) {
                    return None;
                }
                Some(Easing::CubicBezier(v[0], v[1], v[2], v[3]))
            }
            "steps" => {
                if args.is_empty() || args.len() > 2 {
                    return None;
                }
                let n: f64 = args[0].parse().ok()?;
                if n.fract() != 0.0 || !(1.0..=u32::MAX as f64).contains(&n) {
                    return None;
                }
                let jump = match args.get(1).copied().unwrap_or("jump-end") {
                    "jump-start" | "start" => Jump::Start,
                    "jump-end" | "end" => Jump::End,
                    "jump-none" => Jump::None,
                    "jump-both" => Jump::Both,
                    _ => return None,
                };
                if jump == Jump::None && n < 2.0 {
                    return None;
                }
                Some(Easing::Steps(n as u32, jump))
            }
            "linear" => parse_linear(&args),
            _ => None,
        }
    }
}

/// Six decimals at most, without trailing zeros.
fn short(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

fn parse_linear(args: &[&str]) -> Option<Easing> {
    let mut points: Vec<(f64, Option<f64>)> = Vec::new();
    for arg in args {
        let mut parts = arg.split_whitespace();
        let out: f64 = parts.next()?.parse().ok()?;
        let mut inputs = Vec::new();
        for p in parts {
            inputs.push(p.strip_suffix('%')?.parse::<f64>().ok()? / 100.0);
        }
        match inputs.len() {
            0 => points.push((out, None)),
            1 => points.push((out, Some(inputs[0]))),
            2 => {
                points.push((out, Some(inputs[0])));
                points.push((out, Some(inputs[1])));
            }
            _ => return None,
        }
    }
    if points.len() < 2 {
        return None;
    }
    let last = points.len() - 1;
    if points[0].1.is_none() {
        points[0].1 = Some(0.0);
    }
    if points[last].1.is_none() {
        let prev_max = points.iter().filter_map(|p| p.1).fold(f64::MIN, f64::max);
        points[last].1 = Some(prev_max.max(1.0));
    }
    let mut max_so_far = f64::MIN;
    for p in points.iter_mut() {
        if let Some(i) = p.1 {
            max_so_far = max_so_far.max(i);
            p.1 = Some(max_so_far);
        }
    }
    let mut i = 0;
    while i < points.len() {
        if points[i].1.is_some() {
            i += 1;
            continue;
        }
        let start = i - 1;
        let mut end = i;
        while points[end].1.is_none() {
            end += 1;
        }
        let (a, b) = (points[start].1.unwrap(), points[end].1.unwrap());
        let gap = (end - start) as f64;
        for (k, p) in points.iter_mut().enumerate().take(end).skip(start + 1) {
            p.1 = Some(a + (b - a) * (k - start) as f64 / gap);
        }
        i = end;
    }
    Some(Easing::LinearPoints(points.into_iter().map(|(o, i)| (i.unwrap(), o)).collect()))
}

fn linear_points(points: &[(f64, f64)], x: f64) -> f64 {
    if points.len() == 1 {
        return points[0].1;
    }
    let mut a = points.iter().rposition(|p| p.0 <= x).unwrap_or(0);
    if a >= points.len() - 1 {
        a = points.len() - 2;
    }
    let (pa, pb) = (points[a], points[a + 1]);
    if pa.0 == pb.0 {
        return pb.1;
    }
    pa.1 + (pb.1 - pa.1) * (x - pa.0) / (pb.0 - pa.0)
}

fn steps(n: u32, jump: Jump, x: f64, before_flag: bool) -> f64 {
    let nf = n as f64;
    let mut step = (x * nf).floor();
    if matches!(jump, Jump::Start | Jump::Both) {
        step += 1.0;
    }
    if before_flag && (x * nf).fract() == 0.0 {
        step -= 1.0;
    }
    if x >= 0.0 && step < 0.0 {
        step = 0.0;
    }
    let jumps = match jump {
        Jump::Start | Jump::End => nf,
        Jump::None => nf - 1.0,
        Jump::Both => nf + 1.0,
    };
    if x <= 1.0 && step > jumps {
        step = jumps;
    }
    step / jumps
}

fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x < 0.0 {
        return if x1 > 0.0 {
            y1 / x1 * x
        } else if y1 == 0.0 && x2 > 0.0 {
            y2 / x2 * x
        } else {
            0.0
        };
    }
    if x > 1.0 {
        return if x2 < 1.0 {
            (y2 - 1.0) / (x2 - 1.0) * (x - 1.0) + 1.0
        } else if y2 == 1.0 && x1 < 1.0 {
            (y1 - 1.0) / (x1 - 1.0) * (x - 1.0) + 1.0
        } else {
            1.0
        };
    }
    if x == 0.0 || x == 1.0 {
        return x;
    }
    let (cx, bx) = (3.0 * x1, 3.0 * (x2 - x1) - 3.0 * x1);
    let ax = 1.0 - cx - bx;
    let (cy, by) = (3.0 * y1, 3.0 * (y2 - y1) - 3.0 * y1);
    let ay = 1.0 - cy - by;
    let sample_x = |t: f64| ((ax * t + bx) * t + cx) * t;
    let slope_x = |t: f64| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let mut t = x;
    for _ in 0..8 {
        let err = sample_x(t) - x;
        if err.abs() < 1e-9 {
            return ((ay * t + by) * t + cy) * t;
        }
        let d = slope_x(t);
        if d.abs() < 1e-9 {
            break;
        }
        t -= err / d;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    t = x;
    for _ in 0..64 {
        let v = sample_x(t);
        if (v - x).abs() < 1e-10 {
            break;
        }
        if v < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.0;
    }
    ((ay * t + by) * t + cy) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_keywords_and_functions() {
        assert_eq!(Easing::parse("ease-in-out"), Some(Easing::EASE_IN_OUT));
        assert_eq!(Easing::parse("steps(4, jump-both)"), Some(Easing::Steps(4, Jump::Both)));
        assert_eq!(Easing::parse("steps(1, jump-none)"), None);
        assert_eq!(Easing::parse("cubic-bezier(2, 0, 0.5, 1)"), None);
        assert_eq!(Easing::parse("nope"), None);
    }

    #[test]
    fn text_reads_back_as_the_same_easing() {
        for s in [
            "linear",
            "ease",
            "ease-in-out",
            "cubic-bezier(0.2, 0, 0, 1)",
            "steps(4)",
            "steps(4, start)",
            "steps(3, jump-none)",
            "steps(3, jump-both)",
            "linear(0 0%, 0.3 20%, 1 100%)",
        ] {
            assert_eq!(Easing::parse(s).unwrap().text(), s);
        }
    }

    #[test]
    fn step_jump_terms() {
        let e = Easing::Steps(4, Jump::End);
        assert_eq!(e.apply(0.0), 0.0);
        assert_eq!(e.apply(0.25), 0.25);
        assert_eq!(e.apply(0.99), 0.75);
        assert_eq!(e.apply(1.0), 1.0);
        assert_eq!(Easing::Steps(2, Jump::Start).apply(0.0), 0.5);
        assert_eq!(Easing::Steps(2, Jump::Both).apply(0.0), 1.0 / 3.0);
        assert_eq!(Easing::Steps(3, Jump::None).apply(1.0), 1.0);
        assert_eq!(Easing::Steps(2, Jump::End).apply_with_flag(0.5, true), 0.0);
    }

    #[test]
    fn linear_function_fills_missing_inputs() {
        let e = Easing::parse("linear(0, 0.25, 1)").unwrap();
        assert!((e.apply(0.5) - 0.25).abs() < 1e-12);
        let e = Easing::parse("linear(0, 1 25% 75%, 0)").unwrap();
        assert_eq!(e.apply(0.5), 1.0);
        assert_eq!(e.apply(1.0), 0.0);
    }

    #[test]
    fn bezier_matches_known_points() {
        let e = Easing::EASE_IN_OUT;
        assert!((e.apply(0.5) - 0.5).abs() < 1e-6);
        assert!((Easing::EASE.apply(0.5) - 0.8024).abs() < 1e-3);
        assert!((Easing::CubicBezier(0.0, 0.0, 1.0, 1.0).apply(0.3) - 0.3).abs() < 1e-6);
    }
}
