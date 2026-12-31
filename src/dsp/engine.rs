//! Core Tempo-Synced Time & Volume Engine for Frame Trap (Detra Audio)
//!
//! Features:
//! - Sample-rate agnostic stereo ring buffer (4 bars @ 40 BPM = 24s capacity)
//! - Cubic Hermite 4-point fractional-delay interpolation
//! - Clickless Adaptive Dual-Read-Head De-Click Crossfader (0-25 ms)
//! - Bass-Safe 4th-Order Linkwitz-Riley (LR4) Sub-Bypass Crossover (40-500 Hz)
//! - Flexible Loop Length: 1/2 Bar, 1 Bar, 2 Bars, 4 Bars
//! - Trigger Sync Quantization: Off, 1/4 Beat, 1 Beat, 1 Bar
//! - Lock-free 256-bin Live Scrolling Waveform Ghost for the CRT UI

use crate::curve::Curve;
use crate::dsp::crossover::StereoLr4Crossover;
use crate::dsp::fx::{process_tape_drive, DjTiltFilter, SmearSpace, WowFlutter};
use crate::state::EvalCurve;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub const WAVEFORM_BINS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopLength {
    HalfBar,  // 2 beats
    OneBar,   // 4 beats
    TwoBars,  // 8 beats
    FourBars, // 16 beats
}

impl LoopLength {
    pub fn beats(self) -> f64 {
        match self {
            Self::HalfBar => 2.0,
            Self::OneBar => 4.0,
            Self::TwoBars => 8.0,
            Self::FourBars => 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerSync {
    Off,
    QuarterBeat, // 0.25 beats (1/16 note)
    OneBeat,     // 1.0 beat
    OneBar,      // 4.0 beats
}

impl TriggerSync {
    pub fn quant_beats(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::QuarterBeat => 0.25,
            Self::OneBeat => 1.0,
            Self::OneBar => 4.0,
        }
    }
}

/// Lock-free shared telemetry between audio thread and egui editor.
pub struct WaveformGhost {
    bins: [AtomicU32; WAVEFORM_BINS],
    playhead_phase: AtomicU32,
    active_time_slot: AtomicUsize,
    active_vol_slot: AtomicUsize,
}

impl Default for WaveformGhost {
    fn default() -> Self {
        Self::new()
    }
}

impl WaveformGhost {
    pub fn new() -> Self {
        Self {
            bins: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            playhead_phase: AtomicU32::new(0.0f32.to_bits()),
            active_time_slot: AtomicUsize::new(1),
            active_vol_slot: AtomicUsize::new(0),
        }
    }

    #[inline]
    pub fn write_bin(&self, phase: f32, peak: f32) {
        let idx =
            ((phase.clamp(0.0, 0.9999) * WAVEFORM_BINS as f32) as usize).min(WAVEFORM_BINS - 1);
        let prev = f32::from_bits(self.bins[idx].load(Ordering::Relaxed));
        let blended = peak.max(prev * 0.92).clamp(0.0, 1.0);
        self.bins[idx].store(blended.to_bits(), Ordering::Relaxed);
        self.playhead_phase
            .store(phase.to_bits(), Ordering::Relaxed);
    }

    /// Populate a realistic rhythmic drum+synth waveform for headless UI preview rendering.
    pub fn seed_demo_waveform(&self) {
        for i in 0..WAVEFORM_BINS {
            let p = i as f32 / WAVEFORM_BINS as f32;
            let beat_pos = (p * 4.0).fract();
            let sub_pos = (p * 16.0).fract();
            let kick = (-beat_pos * 11.0).exp() * 0.92;
            let snare = if (p * 4.0) as usize % 2 == 1 {
                (-beat_pos * 7.5).exp() * 0.85
            } else {
                0.0
            };
            let hat = (-sub_pos * 16.0).exp() * 0.34;
            let pad = 0.22 + 0.14 * (p * PI * 6.0).sin().abs();
            let v = (kick.max(snare) + hat * 0.35 + pad * 0.45).clamp(0.06, 0.96);
            self.bins[i].store(v.to_bits(), Ordering::Relaxed);
        }
        self.playhead_phase
            .store(0.36f32.to_bits(), Ordering::Relaxed);
    }

    pub fn read_bins(&self, out: &mut [f32; WAVEFORM_BINS]) {
        for (dst, src) in out.iter_mut().zip(self.bins.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
    }

    pub fn park_playhead(&self) {
        self.playhead_phase
            .store(0.0f32.to_bits(), Ordering::Relaxed);
    }

    pub fn playhead(&self) -> f32 {
        f32::from_bits(self.playhead_phase.load(Ordering::Relaxed))
    }

    pub fn set_active_slots(&self, time_slot: usize, vol_slot: usize) {
        self.active_time_slot.store(time_slot, Ordering::Relaxed);
        self.active_vol_slot.store(vol_slot, Ordering::Relaxed);
    }

    pub fn active_slots(&self) -> (usize, usize) {
        (
            self.active_time_slot.load(Ordering::Relaxed),
            self.active_vol_slot.load(Ordering::Relaxed),
        )
    }
}

pub struct ProcessControl {
    pub tempo_bpm: f64,
    pub loop_length: LoopLength,
    pub trigger_sync: TriggerSync,
    pub time_mix: f32,
    pub vol_mix: f32,
    pub dry_wet: f32,
    pub output_gain: f32,
    pub bass_safe: bool,
    pub bass_freq_hz: f32,
    pub declick_ms: f32,
    pub tape_drive: f32,
    pub wow_flutter: f32,
    pub dj_tilt: f32,
    pub smear: f32,
}

pub struct FrameTrapEngine {
    sample_rate: f32,
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    write_pos: usize,

    // Free-run beat clock fallback when host transport is stopped
    free_beats: f64,
    last_quant_step: i64,

    // Active & pending quantized slot indices
    pub active_time_slot: usize,
    pub active_vol_slot: usize,
    pending_time_slot: Option<usize>,
    pending_vol_slot: Option<usize>,

    // Dual-read-head de-click crossfader state
    prev_delay: f32,
    prev_delay_slope: f32,
    fade_delay: f32,
    fade_slope: f32,
    fade_pos: f32,
    fade_len: f32,
    last_vol: f32,

    // Explicit slot-change de-click and stopped-host dry bypass
    force_time_crossfade: bool,
    pub parked: bool,
    transport_initialized: bool,
    pub transport_wet: f32,

    // Salt & Pepper DSP modules
    crossover: StereoLr4Crossover,
    wow_flutter: WowFlutter,
    tilt_filter: DjTiltFilter,
    smear: SmearSpace,
}

impl FrameTrapEngine {
    pub fn new(sample_rate: f32) -> Self {
        let mut eng = Self {
            sample_rate: sample_rate.max(8000.0),
            buf_l: Vec::new(),
            buf_r: Vec::new(),
            write_pos: 0,
            free_beats: 0.0,
            last_quant_step: -1,
            active_time_slot: 1, // Start on Half-Frame (1/2x) so it's immediately musical!
            active_vol_slot: 1,
            pending_time_slot: None,
            pending_vol_slot: None,
            prev_delay: 0.0,
            prev_delay_slope: 0.0,
            fade_delay: 0.0,
            fade_slope: 0.0,
            fade_pos: 1.0,
            fade_len: 1.0,
            last_vol: 1.0,
            force_time_crossfade: false,
            parked: false,
            transport_initialized: false,
            transport_wet: 1.0,
            crossover: StereoLr4Crossover::new(sample_rate),
            wow_flutter: WowFlutter::new(sample_rate),
            tilt_filter: DjTiltFilter::new(sample_rate),
            smear: SmearSpace::new(sample_rate),
        };
        eng.set_sample_rate(sample_rate);
        eng
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr.max(8000.0);
        // 4 bars @ 40 BPM = 24 seconds + 1s safety margin for wow/flutter & Hermite guard
        let capacity = ((self.sample_rate * 25.0) as usize).max(65536);
        if self.buf_l.len() != capacity {
            self.buf_l.resize(capacity, 0.0);
            self.buf_r.resize(capacity, 0.0);
        }
        self.crossover.set_sample_rate(self.sample_rate);
        self.wow_flutter.set_sample_rate(self.sample_rate);
        self.tilt_filter.set_sample_rate(self.sample_rate);
        self.smear.set_sample_rate(self.sample_rate);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write_pos = 0;
        self.prev_delay = 0.0;
        self.prev_delay_slope = 0.0;
        self.fade_pos = 1.0;
        self.fade_len = 1.0;
        self.fade_delay = 0.0;
        self.fade_slope = 0.0;
        self.last_vol = 1.0;
        self.force_time_crossfade = false;
        self.transport_initialized = false;
        self.crossover.reset();
        self.wow_flutter.reset();
        self.tilt_filter.reset();
        self.smear.reset();
    }

    pub fn request_time_slot(&mut self, slot: usize, sync: TriggerSync) {
        let s = slot.min(35);
        if sync == TriggerSync::Off {
            self.active_time_slot = s;
            self.pending_time_slot = None;
        } else if s != self.active_time_slot {
            self.pending_time_slot = Some(s);
        } else {
            self.pending_time_slot = None;
        }
    }

    pub fn request_vol_slot(&mut self, slot: usize, sync: TriggerSync) {
        let s = slot.min(35);
        if sync == TriggerSync::Off {
            self.active_vol_slot = s;
            self.pending_vol_slot = None;
        } else if s != self.active_vol_slot {
            self.pending_vol_slot = Some(s);
        } else {
            self.pending_vol_slot = None;
        }
    }

    /// Cubic Hermite (Catmull-Rom) 4-point fractional delay reader.
    #[inline]
    fn read_hermite(&self, buf: &[f32], delay_samples: f32) -> f32 {
        let len = buf.len();
        let max_d = (len - 4) as f32;
        let d = delay_samples.clamp(0.0, max_d);
        let d_int = d.floor() as usize;
        let frac = d - d_int as f32;

        // Read index corresponding to `write_pos - d_int`
        let idx = |offset: isize| -> usize {
            let p = self.write_pos as isize - d_int as isize + offset;
            p.rem_euclid(len as isize) as usize
        };

        let y_m1 = buf[idx(1)];
        let y0 = buf[idx(0)];
        let y1 = buf[idx(-1)];
        let y2 = buf[idx(-2)];

        let c0 = y0;
        let c1 = 0.5 * (y1 - y_m1);
        let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);

        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    /// Advance transport beat position (host-locked or internal 120 BPM free-run).
    #[inline]
    pub fn advance_beats(
        &mut self,
        host_playing: bool,
        host_pos_beats: Option<f64>,
        sample_offset_in_block: usize,
        tempo_bpm: f64,
    ) -> f64 {
        let bpm = tempo_bpm.clamp(40.0, 300.0);
        let beats_per_sample = bpm / (60.0 * self.sample_rate as f64);
        if host_playing {
            if let Some(base) = host_pos_beats {
                let b = base + sample_offset_in_block as f64 * beats_per_sample;
                self.free_beats = b;
                return b;
            }
        }
        self.free_beats += beats_per_sample;
        self.free_beats
    }

    pub fn request_time_crossfade(&mut self) {
        if !self.parked {
            self.force_time_crossfade = true;
        }
    }

    pub fn is_crossfading(&self) -> bool {
        self.force_time_crossfade || self.fade_pos < self.fade_len
    }

    #[inline]
    pub fn advance_clock(
        &mut self,
        host_mode: bool,
        host_playing: bool,
        host_pos_beats: Option<f64>,
        sample_offset: usize,
        tempo_bpm: f64,
    ) -> f64 {
        let parked = host_mode && !host_playing;
        if !self.transport_initialized {
            self.transport_initialized = true;
            self.parked = parked;
            self.transport_wet = if parked { 0.0 } else { 1.0 };
            if parked {
                self.clear_delay_state();
                self.last_vol = 1.0;
            }
        } else if self.parked != parked {
            self.parked = parked;
            if self.transport_wet <= 0.0 {
                self.clear_transport_state();
            }
            self.force_time_crossfade = true;
            self.last_quant_step = -1;
        }
        if parked {
            self.free_beats = 0.0;
            0.0
        } else {
            self.advance_beats(host_playing, host_pos_beats, sample_offset, tempo_bpm)
        }
    }

    fn clear_delay_state(&mut self) {
        self.prev_delay = 0.0;
        self.prev_delay_slope = 0.0;
        self.fade_delay = 0.0;
        self.fade_slope = 0.0;
        self.fade_pos = 1.0;
        self.fade_len = 1.0;
        self.force_time_crossfade = false;
    }

    fn clear_transport_state(&mut self) {
        self.clear_delay_state();
        self.last_vol = 1.0;
        self.wow_flutter.reset();
        self.tilt_filter.reset();
        self.smear.reset();
    }

    #[cfg(test)]
    pub fn clock_beats_for_test(&self) -> f64 {
        self.free_beats
    }

    pub fn delay_state(&self) -> (f32, f32) {
        (self.prev_delay, self.fade_delay)
    }

    pub fn apply_pending_immediately(&mut self) {
        if let Some(s) = self.pending_time_slot.take() {
            self.active_time_slot = s;
        }
        if let Some(s) = self.pending_vol_slot.take() {
            self.active_vol_slot = s;
        }
    }

    /// Commit any quantized slot switch on beat grid boundary.
    #[inline]
    pub fn check_quantized_switches(&mut self, current_beats: f64, sync: TriggerSync) {
        let q = sync.quant_beats();
        if q <= 0.0 {
            if let Some(s) = self.pending_time_slot.take() {
                self.active_time_slot = s;
            }
            if let Some(s) = self.pending_vol_slot.take() {
                self.active_vol_slot = s;
            }
            return;
        }
        let step = (current_beats / q).floor() as i64;
        if step != self.last_quant_step {
            self.last_quant_step = step;
            if let Some(s) = self.pending_time_slot.take() {
                self.active_time_slot = s;
            }
            if let Some(s) = self.pending_vol_slot.take() {
                self.active_vol_slot = s;
            }
        }
    }

    /// Process one stereo sample frame using stack-copied `EvalCurve` (100% allocation-free).
    #[inline]
    pub fn process_sample_eval(
        &mut self,
        in_l: f32,
        in_r: f32,
        current_beats: f64,
        time_curve: &EvalCurve,
        vol_curve: &EvalCurve,
        ctrl: &ProcessControl,
        ghost: Option<&WaveformGhost>,
    ) -> (f32, f32) {
        let loop_beats = ctrl.loop_length.beats();
        let phase = ((current_beats.rem_euclid(loop_beats)) / loop_beats) as f32;
        self.process_sample_with_values(
            in_l,
            in_r,
            phase,
            if self.parked {
                1.0
            } else {
                time_curve.evaluate(phase)
            },
            if self.parked {
                1.0
            } else {
                vol_curve.evaluate(phase)
            },
            ctrl,
            ghost,
        )
    }

    /// Process one stereo sample frame using `Curve`.
    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f32,
        in_r: f32,
        current_beats: f64,
        time_curve: &Curve,
        vol_curve: &Curve,
        ctrl: &ProcessControl,
        ghost: Option<&WaveformGhost>,
    ) -> (f32, f32) {
        let loop_beats = ctrl.loop_length.beats();
        let phase = ((current_beats.rem_euclid(loop_beats)) / loop_beats) as f32;
        self.process_sample_with_values(
            in_l,
            in_r,
            phase,
            time_curve.evaluate(phase),
            vol_curve.evaluate(phase),
            ctrl,
            ghost,
        )
    }

    #[inline]
    fn process_sample_with_values(
        &mut self,
        in_l: f32,
        in_r: f32,
        phase: f32,
        y_time: f32,
        raw_vol: f32,
        ctrl: &ProcessControl,
        ghost: Option<&WaveformGhost>,
    ) -> (f32, f32) {
        let loop_beats = ctrl.loop_length.beats();
        // Update live scrolling waveform ghost
        if let Some(g) = ghost {
            if self.parked {
                g.playhead_phase.store(0.0f32.to_bits(), Ordering::Relaxed);
            } else {
                let peak = in_l.abs().max(in_r.abs());
                g.write_bin(phase, peak);
            }
        }

        // 1. Bass-Safe LR4 Crossover Split
        let (low_l, low_r, proc_in_l, proc_in_r) = if ctrl.bass_safe {
            self.crossover.set_freq(ctrl.bass_freq_hz);
            let ((ll, lr), (hl, hr)) = self.crossover.split(in_l, in_r);
            (ll, lr, hl, hr)
        } else {
            (0.0, 0.0, in_l, in_r)
        };

        // 2. Write incoming signal into stereo ring buffer
        self.buf_l[self.write_pos] = proc_in_l;
        self.buf_r[self.write_pos] = proc_in_r;

        // 3. Evaluate Time Curve -> target fractional delay in samples
        let bpm = ctrl.tempo_bpm.clamp(40.0, 300.0);
        let loop_samples = (loop_beats * 60.0 / bpm) as f32 * self.sample_rate;
        let max_safe = (self.buf_l.len() - 16) as f32;
        let eff_loop_samples = loop_samples.min(max_safe * 0.95);

        let target_delay = ((1.0 - y_time) * eff_loop_samples).clamp(0.0, max_safe - 256.0);

        // 4. Clickless Adaptive De-Click Crossfader
        let expected_delay = (self.prev_delay + self.prev_delay_slope).clamp(0.0, max_safe - 256.0);
        let jump = (target_delay - expected_delay).abs();
        let declick_samples =
            (ctrl.declick_ms.clamp(0.0, 25.0) * 0.001 * self.sample_rate).max(0.0);

        let forced = std::mem::take(&mut self.force_time_crossfade);
        if (jump > 12.0 || forced) && declick_samples >= 2.0 {
            self.fade_delay = expected_delay;
            self.fade_slope = self.prev_delay_slope.clamp(-2.5, 2.5);
            self.fade_pos = 0.0;
            self.fade_len = declick_samples;
            if jump <= 12.0 {
                self.prev_delay_slope = (target_delay - self.prev_delay).clamp(-2.5, 2.5);
            }
        } else {
            self.prev_delay_slope = (target_delay - self.prev_delay).clamp(-2.5, 2.5);
        }
        self.prev_delay = target_delay;

        // 5. Wow & Flutter analog pitch modulation
        let (wf_l, wf_r) = self.wow_flutter.next_delay_samples(ctrl.wow_flutter);

        let mut time_l = self.read_hermite(&self.buf_l, target_delay + wf_l);
        let mut time_r = self.read_hermite(&self.buf_r, target_delay + wf_r);

        if self.fade_pos < self.fade_len {
            let old_l = self.read_hermite(&self.buf_l, self.fade_delay + wf_l);
            let old_r = self.read_hermite(&self.buf_r, self.fade_delay + wf_r);
            let t = (self.fade_pos / self.fade_len).clamp(0.0, 1.0);
            let w_new = 0.5 - 0.5 * (t * PI).cos();
            let w_old = 1.0 - w_new;
            time_l = old_l * w_old + time_l * w_new;
            time_r = old_r * w_old + time_r * w_new;

            self.fade_delay = (self.fade_delay + self.fade_slope).clamp(0.0, max_safe - 256.0);
            self.fade_pos += 1.0;
        }

        // Advance ring buffer write head
        self.write_pos += 1;
        if self.write_pos >= self.buf_l.len() {
            self.write_pos = 0;
        }

        // 6. Time Mix
        let tm = ctrl.time_mix.clamp(0.0, 1.0);
        let mut wet_l = proc_in_l * (1.0 - tm) + time_l * tm;
        let mut wet_r = proc_in_r * (1.0 - tm) + time_r * tm;

        // 7. Volume / Gate Curve with subtle 1.5ms anti-click envelope smoothing
        let vol_coeff = (1.0 / (0.0015 * self.sample_rate).max(1.0)).min(1.0);
        self.last_vol += vol_coeff * (raw_vol - self.last_vol);
        let eff_vol = 1.0 - ctrl.vol_mix.clamp(0.0, 1.0) * (1.0 - self.last_vol);
        wet_l *= eff_vol;
        wet_r *= eff_vol;

        // 8. Salt & Pepper FX Strip (Tape Drive -> DJ Tilt -> Smear)
        wet_l = process_tape_drive(wet_l, ctrl.tape_drive);
        wet_r = process_tape_drive(wet_r, ctrl.tape_drive);

        let (flt_l, flt_r) = self.tilt_filter.process(wet_l, wet_r, ctrl.dj_tilt);
        let (sm_l, sm_r) = self.smear.process(flt_l, flt_r, ctrl.smear);

        // 9. Recombine Bass-Safe Low Band + Master Dry/Wet + Output Gain
        let recombined_l = if ctrl.bass_safe { low_l + sm_l } else { sm_l };
        let recombined_r = if ctrl.bass_safe { low_r + sm_r } else { sm_r };

        let dw = ctrl.dry_wet.clamp(0.0, 1.0);
        let mut out_l = (in_l * (1.0 - dw) + recombined_l * dw) * ctrl.output_gain;
        let mut out_r = (in_r * (1.0 - dw) + recombined_r * dw) * ctrl.output_gain;

        // Stopped HOST transport: smoothly bypass the entire effect chain.
        if self.parked || self.transport_wet < 1.0 {
            let fade_ms = ctrl.declick_ms.clamp(6.0, 25.0);
            let step = 1.0 / (fade_ms * 0.001 * self.sample_rate).max(1.0);
            if self.parked {
                self.transport_wet = (self.transport_wet - step).max(0.0);
            } else {
                self.transport_wet = (self.transport_wet + step).min(1.0);
            }
            if self.transport_wet <= 0.0 {
                out_l = in_l;
                out_r = in_r;
                self.clear_delay_state();
                self.last_vol = 1.0;
            } else {
                let t = self.transport_wet;
                let w = t * t * (3.0 - 2.0 * t);
                out_l = in_l * (1.0 - w) + out_l * w;
                out_r = in_r * (1.0 - w) + out_r * w;
            }
        }

        // Final finite guard (prevents NaN/Inf propagation under any extreme input)
        let safe_l = if out_l.is_finite() { out_l } else { 0.0 };
        let safe_r = if out_r.is_finite() { out_r } else { 0.0 };
        (safe_l, safe_r)
    }
}
