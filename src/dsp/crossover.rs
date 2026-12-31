//! 4th-Order Linkwitz-Riley (LR4) Bass-Safe Crossover
//!
//! Two cascaded 2nd-order Butterworth low-pass + two cascaded 2nd-order Butterworth
//! high-pass biquads per channel. `low + high` sums to a flat 0 dB all-pass response
//! with zero phase cancellation at the crossover frequency.

use std::f32::consts::{PI, SQRT_2};

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_butterworth_lp(&mut self, freq_hz: f32, sample_rate: f32) {
        let fc = freq_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = 2.0 * PI * fc / sample_rate;
        let cos_w = w0.cos();
        let sin_w = w0.sin();
        let alpha = sin_w / SQRT_2; // Q = 1 / sqrt(2)
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - cos_w) * 0.5) / a0;
        self.b1 = (1.0 - cos_w) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_butterworth_hp(&mut self, freq_hz: f32, sample_rate: f32) {
        let fc = freq_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = 2.0 * PI * fc / sample_rate;
        let cos_w = w0.cos();
        let sin_w = w0.sin();
        let alpha = sin_w / SQRT_2;
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w) * 0.5) / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
}

pub struct StereoLr4Crossover {
    sample_rate: f32,
    last_freq: f32,
    lp1: [Biquad; 2],
    lp2: [Biquad; 2],
    hp1: [Biquad; 2],
    hp2: [Biquad; 2],
}

impl StereoLr4Crossover {
    pub fn new(sample_rate: f32) -> Self {
        let mut xover = Self {
            sample_rate: sample_rate.max(8000.0),
            last_freq: -1.0,
            lp1: [Biquad::default(); 2],
            lp2: [Biquad::default(); 2],
            hp1: [Biquad::default(); 2],
            hp2: [Biquad::default(); 2],
        };
        xover.set_freq(120.0);
        xover
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.max(8000.0);
        let f = if self.last_freq > 0.0 {
            self.last_freq
        } else {
            120.0
        };
        self.last_freq = -1.0;
        self.set_freq(f);
        self.reset();
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.lp1[ch].reset();
            self.lp2[ch].reset();
            self.hp1[ch].reset();
            self.hp2[ch].reset();
        }
    }

    #[inline]
    pub fn set_freq(&mut self, freq_hz: f32) {
        let f = freq_hz.clamp(40.0, 500.0);
        if (f - self.last_freq).abs() > 0.05 {
            self.last_freq = f;
            for ch in 0..2 {
                self.lp1[ch].set_butterworth_lp(f, self.sample_rate);
                self.lp2[ch].set_butterworth_lp(f, self.sample_rate);
                self.hp1[ch].set_butterworth_hp(f, self.sample_rate);
                self.hp2[ch].set_butterworth_hp(f, self.sample_rate);
            }
        }
    }

    /// Returns `((low_l, low_r), (high_l, high_r))`.
    #[inline]
    pub fn split(&mut self, in_l: f32, in_r: f32) -> ((f32, f32), (f32, f32)) {
        let low_l = self.lp2[0].process(self.lp1[0].process(in_l));
        let low_r = self.lp2[1].process(self.lp1[1].process(in_r));
        let high_l = self.hp2[0].process(self.hp1[0].process(in_l));
        let high_r = self.hp2[1].process(self.hp1[1].process(in_r));
        ((low_l, low_r), (high_l, high_r))
    }
}
