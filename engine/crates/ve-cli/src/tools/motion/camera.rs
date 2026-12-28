//! A similarity camera fitted to block vectors by iteratively reweighted least squares with Tukey weights.

/// Per-frame similarity about the plane centre: a point p of the previous frame lands at `p + t + [[a, -b], [b, a]] p`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Similarity {
    pub tx: f64,
    pub ty: f64,
    pub a: f64,
    pub b: f64,
}

impl Similarity {
    pub fn motion_at(&self, x: f64, y: f64) -> (f64, f64) {
        (self.tx + self.a * x - self.b * y, self.ty + self.b * x + self.a * y)
    }
}

/// One measured vector: (x, y) is where the block was in the previous frame, relative to the plane centre.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
    pub u: f64,
    pub v: f64,
}

const ROUNDS: usize = 10;
/// Floor of the robust residual scale in plane pixels: below it a clean fit would reject blocks for rounding error.
const MIN_SCALE: f64 = 0.05;
const MIN_SAMPLES: usize = 3;

pub fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 }
}

/// Weighted least squares of the four parameters; `None` when the points cannot pin a zoom or turn.
fn solve(samples: &[Sample], weights: &[f64]) -> Option<Similarity> {
    let mut m = [[0.0f64; 5]; 4];
    for (s, &w) in samples.iter().zip(weights) {
        for (row, rhs) in [([1.0, 0.0, s.x, -s.y], s.u), ([0.0, 1.0, s.y, s.x], s.v)] {
            for i in 0..4 {
                for j in 0..4 {
                    m[i][j] += w * row[i] * row[j];
                }
                m[i][4] += w * row[i] * rhs;
            }
        }
    }
    for col in 0..4 {
        let pivot = (col..4).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() < 1e-9 {
            return None;
        }
        m.swap(col, pivot);
        let top = m[col];
        for (row, r) in m.iter_mut().enumerate() {
            if row != col {
                let k = r[col] / top[col];
                for (x, t) in r.iter_mut().zip(top).skip(col) {
                    *x -= k * t;
                }
            }
        }
    }
    Some(Similarity { tx: m[0][4] / m[0][0], ty: m[1][4] / m[1][1], a: m[2][4] / m[2][2], b: m[3][4] / m[3][3] })
}

fn translation_only(samples: &[Sample], weights: &[f64]) -> Similarity {
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Similarity::default();
    }
    let tx = samples.iter().zip(weights).map(|(s, w)| s.u * w).sum::<f64>() / total;
    let ty = samples.iter().zip(weights).map(|(s, w)| s.v * w).sum::<f64>() / total;
    Similarity { tx, ty, ..Similarity::default() }
}

/// Starts from the median vector, so a mover that covers less than half the frame does not pull the start.
/// Tukey from the first round: Huber rounds let a large mover tilt the fit into a false zoom before Tukey can reject it.
pub fn fit(samples: &[Sample]) -> Similarity {
    if samples.len() < MIN_SAMPLES {
        return Similarity::default();
    }
    let mut model =
        Similarity { tx: median(samples.iter().map(|s| s.u).collect()), ty: median(samples.iter().map(|s| s.v).collect()), ..Similarity::default() };
    let mut weights = vec![1.0; samples.len()];
    for _ in 0..ROUNDS {
        let residuals: Vec<f64> = samples
            .iter()
            .map(|s| {
                let (mu, mv) = model.motion_at(s.x, s.y);
                (s.u - mu).hypot(s.v - mv)
            })
            .collect();
        let scale = (1.4826 * median(residuals.clone())).max(MIN_SCALE);
        for (w, r) in weights.iter_mut().zip(&residuals) {
            let c = 4.685 * scale;
            *w = if *r < c { (1.0 - (r / c).powi(2)).powi(2) } else { 0.0 };
        }
        if weights.iter().filter(|w| **w > 0.0).count() < MIN_SAMPLES {
            break;
        }
        model = solve(samples, &weights).unwrap_or_else(|| translation_only(samples, &weights));
    }
    model
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_samples(truth: Similarity) -> Vec<Sample> {
        let mut out = Vec::new();
        for j in -5..=5 {
            for i in -8..=8 {
                let (x, y) = (i as f64 * 8.0, j as f64 * 8.0);
                let (u, v) = truth.motion_at(x, y);
                out.push(Sample { x, y, u, v });
            }
        }
        out
    }

    #[test]
    fn recovers_a_similarity_with_a_third_of_the_blocks_on_a_mover() {
        let truth = Similarity { tx: 1.5, ty: -0.75, a: 0.01, b: -0.004 };
        let mut samples = grid_samples(truth);
        for s in samples.iter_mut().filter(|s| s.x > 20.0) {
            s.u += 4.0;
            s.v -= 3.0;
        }
        let got = fit(&samples);
        assert!((got.tx - truth.tx).abs() < 1e-6 && (got.ty - truth.ty).abs() < 1e-6, "{got:?}");
        assert!((got.a - truth.a).abs() < 1e-8 && (got.b - truth.b).abs() < 1e-8, "{got:?}");
    }

    #[test]
    fn too_few_or_collinear_samples_do_not_invent_a_zoom() {
        assert_eq!(fit(&[]), Similarity::default());
        let line: Vec<Sample> = (0..6).map(|i| Sample { x: 0.0, y: 0.0, u: 2.0, v: i as f64 * 0.0 }).collect();
        let got = fit(&line);
        assert_eq!((got.tx, got.ty, got.a, got.b), (2.0, 0.0, 0.0, 0.0));
    }
}
