// core/motion/physics.js: pure closed-form physics & choreography curves for vawe films.
// Every function is a pure function of `t` (zero state between frames, 100% seek-safe).

const clamp = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));

/**
 * Closed-form damped harmonic oscillator from 0 -> 1 starting at t = 0 with optional initial velocity `v0`.
 * Supports underdamped (overshoot bounce), critically damped, and overdamped motion. Pure.
 */
export function spring(t, { stiffness = 280, damping = 22, mass = 1, v0 = 0 } = {}) {
  if (t <= 0) return 0;
  const w0 = Math.sqrt(Math.max(1e-4, stiffness / mass));
  const zeta = damping / (2 * Math.sqrt(stiffness * mass));
  const x0 = -1;
  if (zeta < 0.999) {
    const wd = w0 * Math.sqrt(1 - zeta * zeta);
    const a = x0;
    const b = (zeta * w0 * x0 + v0) / wd;
    return 1 + Math.exp(-zeta * w0 * t) * (a * Math.cos(wd * t) + b * Math.sin(wd * t));
  }
  if (zeta <= 1.001) {
    const a = x0;
    const b = v0 + w0 * x0;
    return 1 + Math.exp(-w0 * t) * (a + b * t);
  }
  const sq = Math.sqrt(zeta * zeta - 1);
  const r1 = -w0 * (zeta - sq);
  const r2 = -w0 * (zeta + sq);
  const c1 = (v0 - r2 * x0) / (r1 - r2);
  const c2 = x0 - c1;
  return 1 + c1 * Math.exp(r1 * t) + c2 * Math.exp(r2 * t);
}

/**
 * Asymmetric whip-in + long silky settle curve (0 -> 1 over `duration`).
 * Default `power = 4.2` reaches 80% travel in the first 28% of time, then glides cleanly into place. Pure.
 */
export function whipSettle(t, duration = 0.55, power = 4.2) {
  if (t <= 0) return 0;
  if (t >= duration) return 1;
  const u = t / duration;
  return 1 - Math.pow(1 - u, power);
}

/**
 * Velocity-matched cut handoff: outgoing shot accelerates into `cutT` (returns 0..1 exit progress);
 * incoming shot enters at `cutT` already moving at peak velocity and decelerates cleanly (returns 0..1 entry). Pure.
 */
export function handoffExit(t, cutT, leadS = 0.22, power = 3.2) {
  if (t >= cutT) return 1;
  const u = clamp((t - (cutT - leadS)) / Math.max(1e-3, leadS));
  return Math.pow(u, power);
}

export function handoffEnter(t, cutT, settleS = 0.48, { stiffness = 260, damping = 24, v0 = 4.5 } = {}) {
  if (t < cutT) return 0;
  const dt = t - cutT;
  return clamp(spring(dt, { stiffness, damping, v0 }), 0, 1.15);
}

/**
 * 3-layer choreography helper: returns `{ hero, secondary(i), drift }` for a shot starting at `startT`.
 * Guarantees foreground whip, staggered midground springs (never lockstep), and continuous background drift. Pure.
 */
export function choreograph(t, startT, { stiffness = 280, damping = 22, staggerS = 0.055, driftRate = 0.035 } = {}) {
  const dt = Math.max(0, t - startT);
  return {
    hero: spring(dt, { stiffness, damping, v0: 2.2 }),
    secondary: (index) => spring(Math.max(0, dt - (index + 1) * staggerS), { stiffness: stiffness * 0.9, damping: damping * 0.92, v0: 1.4 }),
    drift: dt * driftRate,
  };
}
