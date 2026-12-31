//! Spline / Breakpoint Curve Engine for Frame Trap
//!
//! Conventions:
//! - Horizontal axis `x` is normalized loop phase in `[0.0, 1.0]`.
//! - Vertical axis `y` is in `[0.0, 1.0]`.
//!   - For **Time** curves: `y = 1.0` = 0 delay (real-time / live), `y = 0.0` = 1 full loop of delay.
//!     Effective playback speed is `v = 1.0 + dy/dx`:
//!     - flat (`dy/dx = 0`) => 1x normal speed
//!     - `dy/dx = -0.5` => 0.5x half-speed
//!     - `dy/dx = -1.0` => 0x freeze/hold
//!     - `dy/dx = -2.0` => -1x reverse
//!     - `dy/dx = +1.0` => 2x double-speed
//!   - For **Volume** curves: `y = 1.0` = unity gain, `y = 0.0` = silence.

use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveMode {
    Linear,
    Hold,
    Smooth,
    /// Exponential/logarithmic tension in `[-1.0, 1.0]`.
    /// Positive tension bows downward (fast start, slow end / convex brake);
    /// Negative tension bows upward (slow start, fast end / concave brake).
    Tension(f32),
}

impl CurveMode {
    pub fn label(self) -> &'static str {
        match self {
            CurveMode::Linear => "LIN",
            CurveMode::Hold => "HOLD",
            CurveMode::Smooth => "SMOOTH",
            CurveMode::Tension(_) => "TENS",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Breakpoint {
    pub x: f32,
    pub y: f32,
    pub mode: CurveMode,
}

impl Breakpoint {
    pub const fn new(x: f32, y: f32, mode: CurveMode) -> Self {
        Self { x, y, mode }
    }
}

#[derive(Clone, Debug)]
pub struct Curve {
    pub points: Vec<Breakpoint>,
}

impl Curve {
    pub fn new(mut points: Vec<Breakpoint>) -> Self {
        if points.is_empty() {
            points.push(Breakpoint::new(0.0, 1.0, CurveMode::Linear));
            points.push(Breakpoint::new(1.0, 1.0, CurveMode::Linear));
        }
        let mut c = Self { points };
        c.normalize();
        c
    }

    pub fn flat(y: f32) -> Self {
        Self::new(vec![
            Breakpoint::new(0.0, y, CurveMode::Linear),
            Breakpoint::new(1.0, y, CurveMode::Linear),
        ])
    }

    pub fn normalize(&mut self) {
        for p in &mut self.points {
            p.x = p.x.clamp(0.0, 1.0);
            p.y = p.y.clamp(0.0, 1.0);
        }
        self.points
            .sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        if self.points.first().map(|p| p.x > 0.0001).unwrap_or(true) {
            let y0 = self.points.first().map(|p| p.y).unwrap_or(1.0);
            self.points
                .insert(0, Breakpoint::new(0.0, y0, CurveMode::Linear));
        }
        if self.points.last().map(|p| p.x < 0.9999).unwrap_or(true) {
            let y1 = self.points.last().map(|p| p.y).unwrap_or(1.0);
            self.points
                .push(Breakpoint::new(1.0, y1, CurveMode::Linear));
        }
    }

    /// Evaluate curve at normalized phase `phase` in `[0.0, 1.0)`.
    /// Zero allocations, real-time audio-thread safe.
    #[inline]
    pub fn evaluate(&self, phase: f32) -> f32 {
        let pts = &self.points;
        let n = pts.len();
        if n == 0 {
            return 1.0;
        }
        if n == 1 {
            return pts[0].y;
        }
        let p = phase.clamp(0.0, 1.0);

        // Find rightmost segment where pts[i].x <= p
        let mut idx = 0usize;
        for i in 0..(n - 1) {
            if pts[i + 1].x > p {
                idx = i;
                break;
            }
            idx = i;
        }

        let a = pts[idx];
        let b = pts[(idx + 1).min(n - 1)];
        let dx = b.x - a.x;
        if dx <= 1e-6 {
            return b.y;
        }
        let t = ((p - a.x) / dx).clamp(0.0, 1.0);
        let shaped = match a.mode {
            CurveMode::Linear => t,
            CurveMode::Hold => 0.0,
            CurveMode::Smooth => 0.5 - 0.5 * (t * PI).cos(),
            CurveMode::Tension(k) => {
                let k = k.clamp(-1.0, 1.0);
                if k.abs() < 1e-4 {
                    t
                } else {
                    // Power shaping: positive k => faster start (concave up if rising, convex brake if falling)
                    // Negative k => slower start (exponential curve)
                    let exp = (2.0f32).powf(-k * 3.0);
                    t.powf(exp)
                }
            }
        };
        (a.y + (b.y - a.y) * shaped).clamp(0.0, 1.0)
    }

    /// Add a breakpoint cleanly while preserving sorted order.
    pub fn add_point(&mut self, x: f32, y: f32, mode: CurveMode) -> usize {
        let x = x.clamp(0.001, 0.999);
        let y = y.clamp(0.0, 1.0);
        self.points.push(Breakpoint::new(x, y, mode));
        self.normalize();
        self.points
            .iter()
            .position(|p| (p.x - x).abs() < 1e-4 && (p.y - y).abs() < 1e-4)
            .unwrap_or(0)
    }

    /// Remove a breakpoint by index (preserves endpoints 0 and len-1).
    pub fn remove_point(&mut self, idx: usize) {
        if idx > 0 && idx + 1 < self.points.len() {
            self.points.remove(idx);
        }
    }
}

/// Deterministic xorshift64 PRNG for musical Mutate button (no external rand crate needed).
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }
    fn range_usize(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u64() as usize) % (hi - lo)
        }
    }
}

/// Generate a musical, grid-snapped Time curve mutation (mix of stutters, half-speed drags,
/// tape brakes, and reverse flicks).
pub fn mutate_time_curve(seed: u64) -> Curve {
    let mut rng = Rng::new(seed);
    let mut pts = Vec::with_capacity(24);
    let mut x = 0.0f32;
    let mut y = 1.0f32;

    while x < 0.999 {
        let remaining = 1.0 - x;
        let step_choices = [0.0625f32, 0.125, 0.25, 0.25, 0.5];
        let step = step_choices[rng.range_usize(0, step_choices.len())].min(remaining);
        let nx = (x + step).min(1.0);
        let action = rng.range_usize(0, 6);

        match action {
            0 => {
                // Live / normal speed
                pts.push(Breakpoint::new(x, 1.0, CurveMode::Linear));
                pts.push(Breakpoint::new(nx, 1.0, CurveMode::Linear));
                y = 1.0;
            }
            1 => {
                // Half-speed drag
                let start_y = y.max(0.5);
                let end_y = (start_y - step * 0.5).max(0.0);
                pts.push(Breakpoint::new(x, start_y, CurveMode::Linear));
                pts.push(Breakpoint::new(nx, end_y, CurveMode::Linear));
                y = end_y;
            }
            2 => {
                // Stutter repeat (2 or 4 micro-slices)
                let reps = if step >= 0.25 { 4 } else { 2 };
                let sub = step / reps as f32;
                let base_y = 1.0;
                for r in 0..reps {
                    let rx = x + r as f32 * sub;
                    let ry = (base_y - r as f32 * sub).max(0.0);
                    pts.push(Breakpoint::new(rx, ry, CurveMode::Hold));
                }
                y = (base_y - step).max(0.0);
            }
            3 => {
                // Tape brake
                let end_y = (1.0 - step * 0.85).max(0.05);
                pts.push(Breakpoint::new(x, 1.0, CurveMode::Tension(-0.65)));
                pts.push(Breakpoint::new(nx, end_y, CurveMode::Linear));
                y = end_y;
            }
            4 => {
                // Reverse flick
                let start_y = 1.0;
                let end_y = (start_y - step * 2.0).max(0.0);
                pts.push(Breakpoint::new(x, start_y, CurveMode::Linear));
                pts.push(Breakpoint::new(nx, end_y, CurveMode::Linear));
                y = end_y;
            }
            _ => {
                // Freeze hold (slope -1)
                let start_y = 1.0;
                let end_y = (start_y - step).max(0.0);
                pts.push(Breakpoint::new(x, start_y, CurveMode::Linear));
                pts.push(Breakpoint::new(nx, end_y, CurveMode::Linear));
                y = end_y;
            }
        }
        x = nx;
    }

    if pts.last().map(|p| p.x < 1.0).unwrap_or(true) {
        pts.push(Breakpoint::new(1.0, y, CurveMode::Linear));
    }
    Curve::new(pts)
}

/// Generate a musical, grid-snapped Volume/Gate curve mutation.
pub fn mutate_volume_curve(seed: u64) -> Curve {
    let mut rng = Rng::new(seed);
    let steps = if rng.range_usize(0, 2) == 0 { 16 } else { 8 };
    let mut pts = Vec::with_capacity(steps * 2 + 2);
    let step_w = 1.0 / steps as f32;
    let is_pump = rng.range_usize(0, 3) == 0;

    if is_pump {
        // Sidechain / rhythmic pump variation
        let beats = [4usize, 8][rng.range_usize(0, 2)];
        let bw = 1.0 / beats as f32;
        let depth = 0.05 + rng.next_f32() * 0.25;
        let tens = -0.35 - rng.next_f32() * 0.45;
        for b in 0..beats {
            let bx = b as f32 * bw;
            pts.push(Breakpoint::new(bx, depth, CurveMode::Tension(tens)));
            pts.push(Breakpoint::new(
                (bx + bw * 0.92).min(1.0),
                1.0,
                CurveMode::Linear,
            ));
        }
        pts.push(Breakpoint::new(1.0, depth, CurveMode::Linear));
    } else {
        // Rhythmic trance / MPC gate pattern
        for i in 0..steps {
            let x0 = i as f32 * step_w;
            let x1 = ((i + 1) as f32 * step_w - 0.004).max(x0 + 0.001);
            let on = (i % 4 == 0) || rng.next_f32() > 0.38;
            let lvl = if on {
                if i % 4 == 0 {
                    1.0
                } else {
                    0.65 + rng.next_f32() * 0.35
                }
            } else {
                0.0
            };
            pts.push(Breakpoint::new(x0, lvl, CurveMode::Hold));
            pts.push(Breakpoint::new(x1.min(1.0), lvl, CurveMode::Linear));
        }
        pts.push(Breakpoint::new(1.0, 1.0, CurveMode::Linear));
    }
    Curve::new(pts)
}
