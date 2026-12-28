//! `feTurbulence`: the reference implementation of the Filter Effects spec (the C code under "Turbulence" in the
//! `feTurbulence` section), in f64 and i64 as the C code is, so the lattice, the gradients and every sum are the spec's.

const RAND_M: i64 = 2147483647;
const RAND_A: i64 = 16807;
const RAND_Q: i64 = 127773;
const RAND_R: i64 = 2836;
const B_SIZE: usize = 0x100;
const BM: i64 = 0xff;
const PERLIN_N: i64 = 0x1000;

fn setup_seed(mut seed: i64) -> i64 {
    if seed <= 0 {
        seed = -(seed % (RAND_M - 1)) + 1;
    }
    if seed > RAND_M - 1 {
        seed = RAND_M - 1;
    }
    seed
}

fn random(seed: i64) -> i64 {
    let mut result = RAND_A * (seed % RAND_Q) - RAND_R * (seed / RAND_Q);
    if result <= 0 {
        result += RAND_M;
    }
    result
}

pub struct Noise {
    lattice: [usize; B_SIZE + B_SIZE + 2],
    gradient: [[[f64; 2]; B_SIZE + B_SIZE + 2]; 4],
}

impl Noise {
    pub fn new(seed: i64) -> Noise {
        let mut lattice = [0usize; B_SIZE + B_SIZE + 2];
        let mut gradient = [[[0.0f64; 2]; B_SIZE + B_SIZE + 2]; 4];
        let mut seed = setup_seed(seed);
        for channel in gradient.iter_mut() {
            for i in 0..B_SIZE {
                lattice[i] = i;
                for g in channel[i].iter_mut() {
                    seed = random(seed);
                    *g = ((seed % (B_SIZE as i64 + B_SIZE as i64)) - B_SIZE as i64) as f64 / B_SIZE as f64;
                }
                let s = (channel[i][0] * channel[i][0] + channel[i][1] * channel[i][1]).sqrt();
                channel[i][0] /= s;
                channel[i][1] /= s;
            }
        }
        for i in (1..B_SIZE).rev() {
            let k = lattice[i];
            seed = random(seed);
            let j = (seed % B_SIZE as i64) as usize;
            lattice[i] = lattice[j];
            lattice[j] = k;
        }
        for i in 0..B_SIZE + 2 {
            lattice[B_SIZE + i] = lattice[i];
            for k in 0..4 {
                gradient[k][B_SIZE + i] = gradient[k][i];
            }
        }
        Noise { lattice, gradient }
    }

    fn noise2(&self, channel: usize, vec: [f64; 2], stitch: Option<&Stitch>) -> f64 {
        let t = vec[0] + PERLIN_N as f64;
        let mut bx0 = t as i64;
        let mut bx1 = bx0 + 1;
        let rx0 = t - (t as i64) as f64;
        let rx1 = rx0 - 1.0;
        let t = vec[1] + PERLIN_N as f64;
        let mut by0 = t as i64;
        let mut by1 = by0 + 1;
        let ry0 = t - (t as i64) as f64;
        let ry1 = ry0 - 1.0;
        if let Some(s) = stitch {
            if bx0 >= s.wrap_x {
                bx0 -= s.width;
            }
            if bx1 >= s.wrap_x {
                bx1 -= s.width;
            }
            if by0 >= s.wrap_y {
                by0 -= s.height;
            }
            if by1 >= s.wrap_y {
                by1 -= s.height;
            }
        }
        let (bx0, bx1, by0, by1) = ((bx0 & BM) as usize, (bx1 & BM) as usize, (by0 & BM) as usize, (by1 & BM) as usize);
        let i = self.lattice[bx0];
        let j = self.lattice[bx1];
        let b00 = self.lattice[i + by0];
        let b10 = self.lattice[j + by0];
        let b01 = self.lattice[i + by1];
        let b11 = self.lattice[j + by1];
        let sx = rx0 * rx0 * (3.0 - 2.0 * rx0);
        let sy = ry0 * ry0 * (3.0 - 2.0 * ry0);
        let g = &self.gradient[channel];
        let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
        let u = rx0 * g[b00][0] + ry0 * g[b00][1];
        let v = rx1 * g[b10][0] + ry0 * g[b10][1];
        let a = lerp(sx, u, v);
        let u = rx0 * g[b01][0] + ry1 * g[b01][1];
        let v = rx1 * g[b11][0] + ry1 * g[b11][1];
        let b = lerp(sx, u, v);
        lerp(sy, a, b)
    }
}

struct Stitch {
    width: i64,
    height: i64,
    wrap_x: i64,
    wrap_y: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub base_x: f64,
    pub base_y: f64,
    pub octaves: u32,
    pub fractal_sum: bool,
    pub stitch: bool,
    /// The primitive subregion in user space: `x, y, width, height`. Only `stitchTiles` reads it.
    pub tile: [f64; 4],
}

impl Params {
    /// The value of one colour channel (0 red, 1 green, 2 blue, 3 alpha) at a point of the filter's user space, before it is
    /// mapped to a byte: `turbulence(...)` of the spec.
    pub fn turbulence(&self, noise: &Noise, channel: usize, point: [f64; 2]) -> f64 {
        let (mut fx, mut fy) = (self.base_x, self.base_y);
        let mut stitch = None;
        if self.stitch {
            let [tx, ty, tw, th] = self.tile;
            if fx != 0.0 {
                let lo = (tw * fx).floor() / tw;
                let hi = (tw * fx).ceil() / tw;
                fx = if fx / lo < hi / fx { lo } else { hi };
            }
            if fy != 0.0 {
                let lo = (th * fy).floor() / th;
                let hi = (th * fy).ceil() / th;
                fy = if fy / lo < hi / fy { lo } else { hi };
            }
            let width = (tw * fx + 0.5) as i64;
            let height = (th * fy + 0.5) as i64;
            stitch = Some(Stitch {
                width,
                height,
                wrap_x: (tx * fx + PERLIN_N as f64 + width as f64) as i64,
                wrap_y: (ty * fy + PERLIN_N as f64 + height as f64) as i64,
            });
        }
        let mut sum = 0.0f64;
        let mut vec = [point[0] * fx, point[1] * fy];
        let mut ratio = 1.0f64;
        for _ in 0..self.octaves {
            let n = noise.noise2(channel, vec, stitch.as_ref());
            sum += if self.fractal_sum { n / ratio } else { n.abs() / ratio };
            vec[0] *= 2.0;
            vec[1] *= 2.0;
            ratio *= 2.0;
            if let Some(s) = stitch.as_mut() {
                s.width *= 2;
                s.wrap_x = 2 * s.wrap_x - PERLIN_N;
                s.height *= 2;
                s.wrap_y = 2 * s.wrap_y - PERLIN_N;
            }
        }
        sum
    }

    /// The four channels as bytes, not premultiplied: `(sum * 255 + 255) / 2` for fractal noise, `sum * 255` for turbulence,
    /// clamped, as the spec's "color" step.
    pub fn pixel(&self, noise: &Noise, point: [f64; 2]) -> [u8; 4] {
        let mut out = [0u8; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let sum = self.turbulence(noise, c, point);
            let v = if self.fractal_sum { (sum * 255.0 + 255.0) / 2.0 } else { sum * 255.0 };
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_is_set_up_as_the_spec_says() {
        assert_eq!(setup_seed(0), 1);
        assert_eq!(setup_seed(-5), 6);
        assert_eq!(setup_seed(RAND_M + 10), RAND_M - 1);
        assert_eq!(random(1), 16807);
        assert_eq!(random(16807), 282475249);
    }

    #[test]
    fn noise_is_zero_on_the_lattice_and_deterministic() {
        let n = Noise::new(3);
        let p = Params { base_x: 0.05, base_y: 0.05, octaves: 1, fractal_sum: true, stitch: false, tile: [0.0; 4] };
        assert_eq!(p.turbulence(&n, 0, [0.0, 0.0]), 0.0);
        assert_eq!(p.pixel(&n, [0.0, 0.0]), [128, 128, 128, 128]);
        let q = Params { octaves: 3, ..p };
        let a: Vec<[u8; 4]> = (0..16).map(|i| q.pixel(&Noise::new(3), [i as f64 * 7.3, 11.1])).collect();
        let b: Vec<[u8; 4]> = (0..16).map(|i| q.pixel(&n, [i as f64 * 7.3, 11.1])).collect();
        assert_eq!(a, b);
        assert_ne!(a[1], a[2]);
    }

    #[test]
    fn stitched_noise_repeats_with_the_tile() {
        let n = Noise::new(7);
        let p = Params { base_x: 0.1, base_y: 0.1, octaves: 2, fractal_sum: false, stitch: true, tile: [0.0, 0.0, 40.0, 40.0] };
        for c in 0..4 {
            let a = p.turbulence(&n, c, [3.0, 5.0]);
            let b = p.turbulence(&n, c, [43.0, 45.0]);
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
    }
}
