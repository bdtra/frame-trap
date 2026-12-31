//! Salt & Pepper FX Strip for Frame Trap:
//! 1. Tape Drive: warm asymmetric analog soft-clip saturation
//! 2. Wow & Flutter: dual-LFO stereo analog tape pitch modulation
//! 3. DJ Tilt Filter: bipolar resonant Cytomic TPT SVF (LP < 0 < HP)
//! 4. Smear (Space): short stereo all-pass diffusion + micro-tank for cinematic stutters

use std::f32::consts::{PI, TAU};

// ============================================================================
// 1. Tape Drive
// ============================================================================

#[inline]
pub fn process_tape_drive(x: f32, drive_01: f32) -> f32 {
    if drive_01 <= 1e-4 {
        return x;
    }
    let d = drive_01.clamp(0.0, 1.0);
    let pre = 1.0 + d * 4.5;
    let bias = d * 0.09;
    let norm = 1.0 / (pre.tanh().max(0.25));
    let sat = ((x * pre + bias).tanh() - bias.tanh()) * norm * (1.0 - 0.14 * d);
    x * (1.0 - d) + sat * d
}

// ============================================================================
// 2. Wow & Flutter LFO
// ============================================================================

pub struct WowFlutter {
    sample_rate: f32,
    wow_phase: f32,
    flutter_phase: f32,
}

impl WowFlutter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000.0),
            wow_phase: 0.0,
            flutter_phase: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.max(8000.0);
    }

    pub fn reset(&mut self) {
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
    }

    /// Returns stereo extra delay in samples (always >= 0) to add to the read head.
    #[inline]
    pub fn next_delay_samples(&mut self, amount_01: f32) -> (f32, f32) {
        if amount_01 <= 1e-4 {
            return (0.0, 0.0);
        }
        let inv_sr = 1.0 / self.sample_rate;
        self.wow_phase = (self.wow_phase + 0.72 * inv_sr).fract();
        self.flutter_phase = (self.flutter_phase + 5.85 * inv_sr).fract();

        let amt = amount_01.clamp(0.0, 1.0);
        // Up to ~3.2 ms wow + ~0.6 ms flutter
        let max_wow = 0.0032 * self.sample_rate * amt;
        let max_flut = 0.0006 * self.sample_rate * amt;

        let wl = 0.5 + 0.5 * (self.wow_phase * TAU).sin();
        let wr = 0.5 + 0.5 * ((self.wow_phase + 0.08) * TAU).sin();
        let fl = 0.5 + 0.5 * (self.flutter_phase * TAU).sin();
        let fr = 0.5 + 0.5 * ((self.flutter_phase + 0.23) * TAU).sin();

        (wl * max_wow + fl * max_flut, wr * max_wow + fr * max_flut)
    }
}

// ============================================================================
// 3. DJ Tilt Filter (Cytomic TPT State Variable Filter)
// ============================================================================

#[derive(Default, Clone, Copy)]
struct TptSvf {
    ic1eq: f32,
    ic2eq: f32,
}

impl TptSvf {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(&mut self, v0: f32, g: f32, k: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        let lp = v2;
        let hp = v0 - k * v1 - v2;
        (lp, hp)
    }
}

pub struct DjTiltFilter {
    sample_rate: f32,
    ch: [TptSvf; 2],
}

impl DjTiltFilter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000.0),
            ch: [TptSvf::default(); 2],
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.max(8000.0);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.ch[0].reset();
        self.ch[1].reset();
    }

    /// `tilt` in `[-1.0, +1.0]`: negative = resonant LP, 0 = bypass, positive = resonant HP.
    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, tilt: f32) -> (f32, f32) {
        let t = tilt.clamp(-1.0, 1.0);
        if t.abs() < 0.005 {
            return (in_l, in_r);
        }
        let mag = t.abs();
        let fc = if t < 0.0 {
            // 19000 Hz down to 130 Hz logarithmically
            19000.0 * (130.0f32 / 19000.0).powf(mag)
        } else {
            // 25 Hz up to 7800 Hz logarithmically
            25.0 * (7800.0f32 / 25.0).powf(mag)
        };
        let fc = fc.clamp(20.0, self.sample_rate * 0.44);
        let g = (PI * fc / self.sample_rate).tan();
        let q = 0.80 + 1.15 * mag;
        let k = 1.0 / q;

        let (lp_l, hp_l) = self.ch[0].process(in_l, g, k);
        let (lp_r, hp_r) = self.ch[1].process(in_r, g, k);

        let wet_l = if t < 0.0 { lp_l } else { hp_l };
        let wet_r = if t < 0.0 { lp_r } else { hp_r };

        // Smooth edge fade in first 4% of travel so bypass -> active is clickless
        let blend = (mag / 0.04).min(1.0);
        (
            in_l * (1.0 - blend) + wet_l * blend,
            in_r * (1.0 - blend) + wet_r * blend,
        )
    }
}

// ============================================================================
// 4. Smear (Space): Short Stereo All-Pass Diffuser
// ============================================================================

struct AllPassLine {
    buf: Vec<f32>,
    idx: usize,
    gain: f32,
}

impl AllPassLine {
    fn new(len: usize, gain: f32) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            gain,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.idx = 0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let d = self.buf[self.idx];
        let v = x + d * self.gain;
        self.buf[self.idx] = v;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        d - v * self.gain
    }
}

pub struct SmearSpace {
    ap_l: [AllPassLine; 4],
    ap_r: [AllPassLine; 4],
    fb_l: f32,
    fb_r: f32,
    damp_l: f32,
    damp_r: f32,
}

impl SmearSpace {
    pub fn new(sample_rate: f32) -> Self {
        Self::build(sample_rate)
    }

    fn build(sr: f32) -> Self {
        let scale = (sr.max(8000.0) / 48000.0).max(0.25);
        let mk =
            |base: usize, g: f32| AllPassLine::new(((base as f32 * scale) as usize).max(16), g);
        Self {
            // Prime-spaced stereo delays (~7ms to ~29ms at 48kHz)
            ap_l: [mk(347, 0.56), mk(571, 0.54), mk(883, 0.52), mk(1327, 0.50)],
            ap_r: [mk(389, 0.56), mk(613, 0.54), mk(937, 0.52), mk(1409, 0.50)],
            fb_l: 0.0,
            fb_r: 0.0,
            damp_l: 0.0,
            damp_r: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        *self = Self::build(sr);
    }

    pub fn reset(&mut self) {
        for a in &mut self.ap_l {
            a.reset();
        }
        for a in &mut self.ap_r {
            a.reset();
        }
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.damp_l = 0.0;
        self.damp_r = 0.0;
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, amount_01: f32) -> (f32, f32) {
        if amount_01 <= 1e-4 {
            return (in_l, in_r);
        }
        let amt = amount_01.clamp(0.0, 1.0);
        let fb_gain = 0.12 + 0.36 * amt;

        // Cross-fed stereo diffusion input
        let mut xl = in_l + self.fb_r * fb_gain;
        let mut xr = in_r + self.fb_l * fb_gain;

        for a in &mut self.ap_l {
            xl = a.process(xl);
        }
        for a in &mut self.ap_r {
            xr = a.process(xr);
        }

        // Gentle 1-pole high-frequency damping in feedback loop
        self.damp_l += 0.35 * (xl - self.damp_l);
        self.damp_r += 0.35 * (xr - self.damp_r);
        self.fb_l = self.damp_l.clamp(-2.0, 2.0);
        self.fb_r = self.damp_r.clamp(-2.0, 2.0);

        let wet = amt * 0.65;
        let dry = 1.0 - amt * 0.25;
        (in_l * dry + xl * wet, in_r * dry + xr * wet)
    }
}
