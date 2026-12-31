//! Frame Trap: CH-03 Tempo-Synced Time & Gate Engine by Detra Audio
//!
//! VST3 + CLAP plugin compatible with Ableton Live, FL Studio, and REAPER.

pub mod curve;
pub mod dsp;
pub mod editor;
pub mod presets;
pub mod state;

use crate::dsp::engine::{FrameTrapEngine, LoopLength, ProcessControl, TriggerSync, WaveformGhost};
use crate::state::{EvalCurve, SharedCurves};
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, EguiState};
use std::sync::Arc;

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum LoopLengthParam {
    #[name = "1/2 Bar"]
    HalfBar,
    #[name = "1 Bar"]
    OneBar,
    #[name = "2 Bars"]
    TwoBars,
    #[name = "4 Bars"]
    FourBars,
}

impl LoopLengthParam {
    pub fn to_dsp(self) -> LoopLength {
        match self {
            Self::HalfBar => LoopLength::HalfBar,
            Self::OneBar => LoopLength::OneBar,
            Self::TwoBars => LoopLength::TwoBars,
            Self::FourBars => LoopLength::FourBars,
        }
    }
}

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum TriggerSyncParam {
    #[name = "Instant"]
    Off,
    #[name = "1/4 Beat"]
    QuarterBeat,
    #[name = "1 Beat"]
    OneBeat,
    #[name = "1 Bar"]
    OneBar,
}

impl TriggerSyncParam {
    pub fn to_dsp(self) -> TriggerSync {
        match self {
            Self::Off => TriggerSync::Off,
            Self::QuarterBeat => TriggerSync::QuarterBeat,
            Self::OneBeat => TriggerSync::OneBeat,
            Self::OneBar => TriggerSync::OneBar,
        }
    }
}

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum ClockModeParam {
    #[name = "HOST"]
    Host,
    #[name = "FREE"]
    Free,
}

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum TimeBankParam {
    #[name = "CH-03 Essentials"]
    Essentials,
    #[name = "Combo & Glitch"]
    Combo,
    #[name = "Turntable & Crate"]
    Turntable,
    #[name = "Boss Phase & Chaos"]
    Boss,
}

impl TimeBankParam {
    pub fn index(self) -> usize {
        match self {
            Self::Essentials => 0,
            Self::Combo => 1,
            Self::Turntable => 2,
            Self::Boss => 3,
        }
    }
}

#[derive(Enum, PartialEq, Eq, Clone, Copy, Debug)]
pub enum VolBankParam {
    #[name = "Sidechain & Pump"]
    Sidechain,
    #[name = "Arcade & Trance Gates"]
    Gates,
    #[name = "MPC & Rhythmic Chops"]
    Chops,
}

impl VolBankParam {
    pub fn index(self) -> usize {
        match self {
            Self::Sidechain => 0,
            Self::Gates => 1,
            Self::Chops => 2,
        }
    }
}

#[derive(Params)]
pub struct FrameTrapParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    #[id = "time_slot"]
    pub time_slot: IntParam,

    #[id = "vol_slot"]
    pub vol_slot: IntParam,

    #[id = "time_bank"]
    pub time_bank: EnumParam<TimeBankParam>,

    #[id = "vol_bank"]
    pub vol_bank: EnumParam<VolBankParam>,

    #[id = "loop_len"]
    pub loop_length: EnumParam<LoopLengthParam>,

    #[id = "trig_sync"]
    pub trigger_sync: EnumParam<TriggerSyncParam>,

    #[id = "clock_mode"]
    pub clock_mode: EnumParam<ClockModeParam>,

    #[id = "time_mix"]
    pub time_mix: FloatParam,

    #[id = "vol_mix"]
    pub vol_mix: FloatParam,

    #[id = "dry_wet"]
    pub dry_wet: FloatParam,

    #[id = "out_gain"]
    pub output_gain: FloatParam,

    #[id = "bass_safe"]
    pub bass_safe: BoolParam,

    #[id = "bass_freq"]
    pub bass_freq: FloatParam,

    #[id = "declick"]
    pub declick_ms: FloatParam,

    #[id = "tape_drv"]
    pub tape_drive: FloatParam,

    #[id = "wow_flut"]
    pub wow_flutter: FloatParam,

    #[id = "dj_tilt"]
    pub dj_tilt: FloatParam,

    #[id = "smear"]
    pub smear: FloatParam,
}

impl Default for FrameTrapParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(editor::WINDOW_WIDTH, editor::WINDOW_HEIGHT),

            time_slot: IntParam::new("Time Slot", 1, IntRange::Linear { min: 0, max: 35 }),
            vol_slot: IntParam::new("Volume Slot", 1, IntRange::Linear { min: 0, max: 35 }),

            time_bank: EnumParam::new("Time Bank", TimeBankParam::Essentials),
            vol_bank: EnumParam::new("Volume Bank", VolBankParam::Sidechain),

            loop_length: EnumParam::new("Loop Length", LoopLengthParam::OneBar),
            trigger_sync: EnumParam::new("Trigger Sync", TriggerSyncParam::OneBeat),
            clock_mode: EnumParam::new("Clock Mode", ClockModeParam::Host),

            time_mix: FloatParam::new("Time Mix", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(10.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0)),

            vol_mix: FloatParam::new("Volume Mix", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(10.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0)),

            dry_wet: FloatParam::new("Dry / Wet", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(10.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0)),

            output_gain: FloatParam::new(
                "Output Gain",
                util::db_to_gain(0.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-18.0),
                    max: util::db_to_gain(12.0),
                    factor: FloatRange::gain_skew_factor(-18.0, 12.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(10.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(1)),

            bass_safe: BoolParam::new("Bass-Safe Split", true),

            bass_freq: FloatParam::new(
                "Bass-Safe Freq",
                120.0,
                FloatRange::Skewed {
                    min: 40.0,
                    max: 500.0,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(15.0))
            .with_unit(" Hz")
            .with_value_to_string(formatters::v2s_f32_rounded(0)),

            declick_ms: FloatParam::new(
                "De-Click",
                6.0,
                FloatRange::Linear {
                    min: 0.0,
                    max: 25.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(10.0))
            .with_unit(" ms")
            .with_value_to_string(formatters::v2s_f32_rounded(1)),

            tape_drive: FloatParam::new(
                "Tape Drive",
                0.22,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(12.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0)),

            wow_flutter: FloatParam::new(
                "Wow & Flutter",
                0.15,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(15.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0)),

            dj_tilt: FloatParam::new(
                "DJ Tilt Filter",
                0.0,
                FloatRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(15.0))
            .with_value_to_string(Arc::new(|v| {
                if v.abs() < 0.01 {
                    "BYPASS".to_string()
                } else if v < 0.0 {
                    format!("LP {:.0}%", -v * 100.0)
                } else {
                    format!("HP {:.0}%", v * 100.0)
                }
            })),

            smear: FloatParam::new(
                "Smear (Space)",
                0.18,
                FloatRange::Linear { min: 0.0, max: 1.0 },
            )
            .with_smoother(SmoothingStyle::Linear(15.0))
            .with_unit("%")
            .with_value_to_string(formatters::v2s_f32_percentage(0)),
        }
    }
}

pub struct FrameTrap {
    params: Arc<FrameTrapParams>,
    engine: FrameTrapEngine,
    shared_curves: Arc<SharedCurves>,
    waveform_ghost: Arc<WaveformGhost>,
    cached_rev: u64,
    last_snapshotted_time_slot: usize,
    last_snapshotted_vol_slot: usize,
    cached_time_slot: usize,
    cached_vol_slot: usize,
    cached_time_bank: usize,
    cached_vol_bank: usize,
    cached_time_curve: EvalCurve,
    cached_vol_curve: EvalCurve,
}

impl Default for FrameTrap {
    fn default() -> Self {
        let shared_curves = Arc::new(SharedCurves::new());
        let (tc, vc) = shared_curves
            .try_snapshot(1, 1)
            .unwrap_or((EvalCurve::default(), EvalCurve::default()));
        Self {
            params: Arc::new(FrameTrapParams::default()),
            engine: FrameTrapEngine::new(48000.0),
            shared_curves,
            waveform_ghost: Arc::new(WaveformGhost::new()),
            cached_rev: 0,
            last_snapshotted_time_slot: 1,
            last_snapshotted_vol_slot: 1,
            cached_time_slot: 1,
            cached_vol_slot: 1,
            cached_time_bank: 0,
            cached_vol_bank: 0,
            cached_time_curve: tc,
            cached_vol_curve: vc,
        }
    }
}

impl Plugin for FrameTrap {
    const NAME: &'static str = "Frame Trap";
    const VENDOR: &'static str = "Detra Audio";
    const URL: &'static str = "https://detra.audio/frame-trap";
    const EMAIL: &'static str = "brandon@detra.audio";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let params = self.params.clone();
        let curves = self.shared_curves.clone();
        let ghost = self.waveform_ghost.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            editor::EditorUiState::default(),
            |egui_ctx, _| {
                editor::configure_theme(egui_ctx);
            },
            move |egui_ctx, setter, ui_state| {
                editor::draw_frame_trap_ui(egui_ctx, setter, &params, &curves, &ghost, ui_state);
            },
        )
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine.set_sample_rate(buffer_config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.engine.reset();
        self.cached_rev = 0;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let transport = context.transport();
        let clock = ClockInput {
            tempo_bpm: transport.tempo.unwrap_or(120.0).clamp(40.0, 300.0),
            playing: transport.playing,
            pos_beats: transport.pos_beats(),
        };
        self.process_block(buffer, clock, || context.next_event())
    }
}

#[derive(Clone, Copy)]
struct ClockInput {
    tempo_bpm: f64,
    playing: bool,
    pos_beats: Option<f64>,
}

impl FrameTrap {
    /// Persistent snapshot tracking catches changes made before a block (UI/automation)
    /// as well as sample-accurate MIDI and quantized changes inside a block.
    #[inline]
    fn refresh_curves(&mut self) {
        let t = self.engine.active_time_slot;
        let v = self.engine.active_vol_slot;
        let rev = self.shared_curves.revision();
        if rev != self.cached_rev
            || t != self.last_snapshotted_time_slot
            || v != self.last_snapshotted_vol_slot
        {
            if let Some((tc, vc)) = self.shared_curves.try_snapshot(t, v) {
                let changed_time_curve = self.cached_time_curve.points
                    [..self.cached_time_curve.len]
                    != tc.points[..tc.len];
                let time_changed = t != self.last_snapshotted_time_slot || changed_time_curve;
                self.cached_time_curve = tc;
                self.cached_vol_curve = vc;
                self.cached_rev = rev;
                self.last_snapshotted_time_slot = t;
                self.last_snapshotted_vol_slot = v;
                if time_changed {
                    self.engine.request_time_crossfade();
                }
            }
            // If the UI holds the lock, leave tracking unchanged and retry next sample.
        }
    }

    fn process_block(
        &mut self,
        buffer: &mut Buffer,
        clock: ClockInput,
        mut next_midi: impl FnMut() -> Option<PluginNoteEvent<Self>>,
    ) -> ProcessStatus {
        let sync = self.params.trigger_sync.value().to_dsp();
        let loop_len = self.params.loop_length.value().to_dsp();
        let bass_safe = self.params.bass_safe.value();

        // Handle bank changes from parameter automation
        let tb = self.params.time_bank.value().index();
        if tb != self.cached_time_bank {
            self.cached_time_bank = tb;
            self.shared_curves.load_time_bank(tb);
            self.shared_curves.notify_bank_change();
        }
        let vb = self.params.vol_bank.value().index();
        if vb != self.cached_vol_bank {
            self.cached_vol_bank = vb;
            self.shared_curves.load_vol_bank(vb);
            self.shared_curves.notify_bank_change();
        }

        // Sync UI/parameter slot requests
        let p_ts = self.params.time_slot.value().clamp(0, 35) as usize;
        if p_ts != self.cached_time_slot {
            self.cached_time_slot = p_ts;
            self.engine.request_time_slot(p_ts, sync);
        }
        let p_vs = self.params.vol_slot.value().clamp(0, 35) as usize;
        if p_vs != self.cached_vol_slot {
            self.cached_vol_slot = p_vs;
            self.engine.request_vol_slot(p_vs, sync);
        }

        // Host transport info (Ableton Live, FL Studio, REAPER)
        let tempo_bpm = clock.tempo_bpm;
        let host_playing = clock.playing;
        let host_pos_beats = clock.pos_beats;
        let host_mode = self.params.clock_mode.value() == ClockModeParam::Host;

        // Pre-fetch next MIDI event (Time: 36..=71, Volume: 72..=107)
        let mut next_event = next_midi();

        let num_channels = buffer.channels();
        let num_samples = buffer.samples();
        let editor_open = self.params.editor_state.is_open();

        self.refresh_curves();
        let slices = buffer.as_slice();

        for i in 0..num_samples {
            // Process sample-accurate MIDI slot triggers
            while let Some(ev) = next_event {
                if ev.timing() > i as u32 {
                    break;
                }
                if let NoteEvent::NoteOn { note, velocity, .. } = ev {
                    if velocity > 0.0 {
                        if (36..=71).contains(&note) {
                            self.engine.request_time_slot((note - 36) as usize, sync);
                        } else if (72..=107).contains(&note) {
                            self.engine.request_vol_slot((note - 72) as usize, sync);
                        }
                    }
                }
                next_event = next_midi();
            }

            let beats =
                self.engine
                    .advance_clock(host_mode, host_playing, host_pos_beats, i, tempo_bpm);
            self.engine.check_quantized_switches(beats, sync);
            if self.engine.parked {
                // A parked clock never reaches a quantization boundary; prepare the
                // selected slots now so playback starts with the requested sound.
                self.engine.apply_pending_immediately();
            }
            self.refresh_curves();

            let ctrl = ProcessControl {
                tempo_bpm,
                loop_length: loop_len,
                trigger_sync: sync,
                time_mix: self.params.time_mix.smoothed.next(),
                vol_mix: self.params.vol_mix.smoothed.next(),
                dry_wet: self.params.dry_wet.smoothed.next(),
                output_gain: self.params.output_gain.smoothed.next(),
                bass_safe,
                bass_freq_hz: self.params.bass_freq.smoothed.next(),
                declick_ms: self.params.declick_ms.smoothed.next(),
                tape_drive: self.params.tape_drive.smoothed.next(),
                wow_flutter: self.params.wow_flutter.smoothed.next(),
                dj_tilt: self.params.dj_tilt.smoothed.next(),
                smear: self.params.smear.smoothed.next(),
            };

            let in_l = if num_channels >= 1 { slices[0][i] } else { 0.0 };
            let in_r = if num_channels >= 2 {
                slices[1][i]
            } else {
                in_l
            };

            let ghost_ref = if editor_open {
                Some(self.waveform_ghost.as_ref())
            } else {
                None
            };

            let (out_l, out_r) = self.engine.process_sample_eval(
                in_l,
                in_r,
                beats,
                &self.cached_time_curve,
                &self.cached_vol_curve,
                &ctrl,
                ghost_ref,
            );

            if num_channels >= 1 {
                slices[0][i] = out_l;
            }
            if num_channels >= 2 {
                slices[1][i] = out_r;
            }
        }

        if self.engine.parked {
            self.waveform_ghost.park_playhead();
        }
        if editor_open {
            self.waveform_ghost
                .set_active_slots(self.engine.active_time_slot, self.engine.active_vol_slot);
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for FrameTrap {
    const CLAP_ID: &'static str = "com.detra.frametrap";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("CH-03 Tempo-Synced Time, Glitch & Gate Engine by Detra Audio");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Glitch,
        ClapFeature::MultiEffects,
    ];
}

impl Vst3Plugin for FrameTrap {
    const VST3_CLASS_ID: [u8; 16] = *b"FrameTrap_DA_001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Modulation,
        Vst3SubCategory::Tools,
    ];
}

nih_export_clap!(FrameTrap);
nih_export_vst3!(FrameTrap);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::crossover::StereoLr4Crossover;
    use crate::presets::{build_all_time_banks, build_all_vol_banks};
    use std::f32::consts::TAU;

    fn default_ctrl() -> ProcessControl {
        ProcessControl {
            tempo_bpm: 120.0,
            loop_length: LoopLength::OneBar,
            trigger_sync: TriggerSync::Off,
            time_mix: 1.0,
            vol_mix: 1.0,
            dry_wet: 1.0,
            output_gain: 1.0,
            bass_safe: true,
            bass_freq_hz: 120.0,
            declick_ms: 6.0,
            tape_drive: 0.3,
            wow_flutter: 0.2,
            dj_tilt: 0.0,
            smear: 0.25,
        }
    }

    #[test]
    fn test_all_presets_dsp_stability_no_nan_or_inf() {
        let time_banks = build_all_time_banks();
        let vol_banks = build_all_vol_banks();
        assert_eq!(time_banks.len(), 4);
        assert_eq!(vol_banks.len(), 3);

        let mut engine = FrameTrapEngine::new(48000.0);
        let ctrl = default_ctrl();

        for bank in &time_banks {
            assert_eq!(bank.slots.len(), 36);
            for slot in &bank.slots {
                engine.reset();
                let tc = EvalCurve::from_curve(&slot.curve);
                let vc = EvalCurve::default();
                for n in 0..4096 {
                    let x = (n as f32 * 440.0 * TAU / 48000.0).sin() * 0.7;
                    let beats = engine.advance_beats(false, None, n, 120.0);
                    let (ol, or) = engine.process_sample_eval(x, -x, beats, &tc, &vc, &ctrl, None);
                    assert!(
                        ol.is_finite() && or.is_finite(),
                        "Non-finite in time slot {}",
                        slot.name
                    );
                    assert!(
                        ol.abs() < 8.0 && or.abs() < 8.0,
                        "Exploded output in time slot {}",
                        slot.name
                    );
                }
            }
        }

        for bank in &vol_banks {
            assert_eq!(bank.slots.len(), 36);
            for slot in &bank.slots {
                engine.reset();
                let tc = EvalCurve::default();
                let vc = EvalCurve::from_curve(&slot.curve);
                for n in 0..2048 {
                    let x = (n as f32 * 330.0 * TAU / 48000.0).sin() * 0.7;
                    let beats = engine.advance_beats(false, None, n, 120.0);
                    let (ol, or) = engine.process_sample_eval(x, x, beats, &tc, &vc, &ctrl, None);
                    assert!(
                        ol.is_finite() && or.is_finite(),
                        "Non-finite in vol slot {}",
                        slot.name
                    );
                }
            }
        }
    }

    #[test]
    fn test_half_speed_reverse_and_freeze_curve_math() {
        let time_banks = build_all_time_banks();
        let essentials = &time_banks[0];

        // Slot 1: Half-Frame (1/2x) -> y(0)=1.0, y(0.5)=0.75, y(1.0)=0.5
        let half = &essentials.slots[1].curve;
        assert!((half.evaluate(0.0) - 1.0).abs() < 1e-3);
        assert!((half.evaluate(0.5) - 0.75).abs() < 1e-3);
        assert!((half.evaluate(1.0) - 0.5).abs() < 1e-3);

        // Slot 7: Super Cancel Rev -> slope -2.0 over [0, 0.5] => y(0)=1.0, y(0.25)=0.5, y(0.5)=0.0
        let rev = &essentials.slots[7].curve;
        assert!((rev.evaluate(0.0) - 1.0).abs() < 1e-3);
        assert!((rev.evaluate(0.25) - 0.5).abs() < 1e-3);

        // Slot 25: Hitstun Freeze -> slope -1.0 => y(0)=1.0, y(0.5)=0.5, y(1.0)=0.0
        let freeze = &essentials.slots[25].curve;
        assert!((freeze.evaluate(0.0) - 1.0).abs() < 1e-3);
        assert!((freeze.evaluate(0.5) - 0.5).abs() < 1e-3);
        assert!((freeze.evaluate(1.0) - 0.0).abs() < 1e-3);
    }

    #[test]
    fn test_bass_safe_lr4_crossover_flatness() {
        let sr = 48000.0f32;
        let test_freqs = [60.0f32, 120.0, 240.0, 1000.0, 4000.0];
        for &f in &test_freqs {
            let mut xover = StereoLr4Crossover::new(sr);
            xover.set_freq(120.0);
            let mut in_energy = 0.0f64;
            let mut sum_energy = 0.0f64;
            let total = 16384usize;
            let skip = 4096usize;
            for n in 0..total {
                let x = (n as f32 * f * TAU / sr).sin();
                let ((ll, _), (hl, _)) = xover.split(x, x);
                if n >= skip {
                    let s = ll + hl;
                    in_energy += (x as f64) * (x as f64);
                    sum_energy += (s as f64) * (s as f64);
                }
            }
            let db = 10.0 * (sum_energy / in_energy).log10();
            assert!(
                db.abs() < 0.15,
                "LR4 sum not flat at {} Hz: {:.3} dB",
                f,
                db
            );
        }
    }

    #[test]
    fn test_clickless_declick_crossfader_reduces_discontinuity() {
        let sr = 48000.0f32;
        let time_banks = build_all_time_banks();
        let stutter = EvalCurve::from_curve(&time_banks[0].slots[18].curve); // Sanwa 16th
        let flat_vol = EvalCurve::default();

        let run = |declick_ms: f32| -> f32 {
            let mut engine = FrameTrapEngine::new(sr);
            let mut ctrl = default_ctrl();
            ctrl.bass_safe = false;
            ctrl.tape_drive = 0.0;
            ctrl.wow_flutter = 0.0;
            ctrl.smear = 0.0;
            ctrl.declick_ms = declick_ms;

            let mut max_delta = 0.0f32;
            let mut prev = 0.0f32;
            for n in 0..48000 {
                let x = (n as f32 * 220.0 * TAU / sr).sin() * 0.8;
                let beats = engine.advance_beats(false, None, n, 120.0);
                let (ol, _) =
                    engine.process_sample_eval(x, x, beats, &stutter, &flat_vol, &ctrl, None);
                if n > 8000 {
                    max_delta = max_delta.max((ol - prev).abs());
                }
                prev = ol;
            }
            max_delta
        };

        let raw_click = run(0.0);
        let smooth_click = run(8.0);
        assert!(
            smooth_click < raw_click * 0.65,
            "De-click did not sufficiently smooth discontinuity: raw={:.4}, smooth={:.4}",
            raw_click,
            smooth_click
        );
    }

    struct PluginRun {
        p: FrameTrap,
        n: usize,
    }

    impl PluginRun {
        fn new() -> Self {
            let mut p = FrameTrap::default();
            let params = Arc::get_mut(&mut p.params).unwrap();
            params.trigger_sync = EnumParam::new("Trigger Sync", TriggerSyncParam::Off);
            params.bass_safe = BoolParam::new("Bass-Safe Split", false);
            let zero = |name: &str| {
                FloatParam::new(
                    name,
                    0.0,
                    FloatRange::Linear {
                        min: -1.0,
                        max: 1.0,
                    },
                )
            };
            params.tape_drive = zero("Tape Drive");
            params.wow_flutter = zero("Wow & Flutter");
            params.dj_tilt = zero("DJ Tilt Filter");
            params.smear = zero("Smear (Space)");
            params.vol_slot = IntParam::new("Volume Slot", 0, IntRange::Linear { min: 0, max: 35 });
            Self { p, n: 0 }
        }

        fn params(&mut self) -> &mut FrameTrapParams {
            Arc::get_mut(&mut self.p.params).unwrap()
        }

        fn time(&mut self, slot: i32) {
            self.params().time_slot =
                IntParam::new("Time Slot", slot, IntRange::Linear { min: 0, max: 35 });
        }

        fn vol(&mut self, slot: i32) {
            self.params().vol_slot =
                IntParam::new("Volume Slot", slot, IntRange::Linear { min: 0, max: 35 });
        }

        fn run(
            &mut self,
            count: usize,
            playing: bool,
            notes: &[u8],
        ) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
            // The host initializes parameter smoothers during activation.
            let p = &self.p.params;
            for param in [
                &p.time_mix,
                &p.vol_mix,
                &p.dry_wet,
                &p.output_gain,
                &p.bass_freq,
                &p.declick_ms,
                &p.tape_drive,
                &p.wow_flutter,
                &p.dj_tilt,
                &p.smear,
            ] {
                param.smoothed.reset(param.value());
            }
            let input: Vec<f32> = (0..count)
                .map(|i| {
                    0.5 * ((self.n + i) as f32 * 431.0 * TAU / 48000.0).sin()
                        + 0.2 * ((self.n + i) as f32 * 137.0 * TAU / 48000.0).cos()
                })
                .collect();
            let mut left = input.clone();
            let mut right: Vec<f32> = input.iter().map(|x| -0.5 * x).collect();
            let mut events: std::collections::VecDeque<PluginNoteEvent<FrameTrap>> = notes
                .iter()
                .map(|&note| NoteEvent::NoteOn {
                    timing: 0,
                    voice_id: None,
                    channel: 0,
                    note,
                    velocity: 1.0,
                })
                .collect();
            {
                let mut buffer = Buffer::default();
                unsafe {
                    buffer.set_slices(count, |slices| {
                        slices.clear();
                        slices.push(&mut left[..]);
                        slices.push(&mut right[..]);
                    });
                }
                let clock = ClockInput {
                    tempo_bpm: 120.0,
                    playing,
                    pos_beats: Some(self.n as f64 * 2.0 / 48000.0),
                };
                self.p
                    .process_block(&mut buffer, clock, || events.pop_front());
            }
            self.n += count;
            (input, left, right)
        }
    }

    fn assert_curve_eq(actual: &EvalCurve, expected: &crate::curve::Curve) {
        assert_eq!(&actual.points[..actual.len], &expected.points[..]);
    }

    #[test]
    fn test_instant_slot_switch_to_bypass_updates_audio_immediately() {
        let mut run = PluginRun::new();
        let (input, wet, _) = run.run(12000, true, &[]);
        assert_curve_eq(
            &run.p.cached_time_curve,
            &run.p.shared_curves.get_time_curve(1),
        );
        assert!(input.iter().zip(&wet).any(|(a, b)| (a - b).abs() > 0.05));

        // Separate audio block: the UI/automation switch happens before process().
        run.time(0);
        let (first_in, first_out, _) = run.run(1, true, &[]);
        assert_eq!(run.p.last_snapshotted_time_slot, 0);
        assert_curve_eq(&run.p.cached_time_curve, &crate::curve::Curve::flat(1.0));
        assert!(
            run.p.engine.is_crossfading(),
            "time slot change must start a de-click crossfade"
        );
        assert!((first_out[0] - wet[wet.len() - 1]).abs() < 0.15);
        assert!(first_in[0].is_finite());

        let (input, out, right) = run.run(1024, true, &[]);
        for i in 400..input.len() {
            assert!(
                (out[i] - input[i]).abs() < 1e-5,
                "bypass sample {}: {} != {}",
                i,
                out[i],
                input[i]
            );
            assert!((right[i] + 0.5 * input[i]).abs() < 1e-5);
        }

        // Gate bypass and MIDI triggers across block boundaries.
        run.vol(1);
        run.run(4000, true, &[]);
        assert_curve_eq(
            &run.p.cached_vol_curve,
            &run.p.shared_curves.get_vol_curve(1),
        );
        run.vol(0);
        run.run(1, true, &[]);
        assert_eq!(run.p.last_snapshotted_vol_slot, 0);
        assert_curve_eq(&run.p.cached_vol_curve, &crate::curve::Curve::flat(1.0));

        run.run(2000, true, &[37, 73]);
        assert_eq!(run.p.last_snapshotted_time_slot, 1);
        assert_eq!(run.p.last_snapshotted_vol_slot, 1);
        assert_curve_eq(
            &run.p.cached_time_curve,
            &run.p.shared_curves.get_time_curve(1),
        );
        assert_curve_eq(
            &run.p.cached_vol_curve,
            &run.p.shared_curves.get_vol_curve(1),
        );

        run.run(1024, true, &[36, 72]);
        let (input, out, _) = run.run(64, true, &[]);
        assert_eq!(run.p.last_snapshotted_time_slot, 0);
        assert_eq!(run.p.last_snapshotted_vol_slot, 0);
        for i in 0..input.len() {
            assert!((out[i] - input[i]).abs() < 1e-5);
        }
    }

    #[test]
    fn test_bank_edits_reset_and_quantized_switches_refresh_snapshot() {
        let mut run = PluginRun::new();
        run.run(100, true, &[]);

        let rev = run.p.shared_curves.revision();
        run.params().time_bank = EnumParam::new("Time Bank", TimeBankParam::Combo);
        run.params().vol_bank = EnumParam::new("Volume Bank", VolBankParam::Gates);
        // Simulate the editor loading the bank before the audio thread sees it.
        run.p.shared_curves.load_time_bank(1);
        assert!(run.p.shared_curves.revision() > rev);
        run.run(1, true, &[]);
        assert_curve_eq(
            &run.p.cached_time_curve,
            &run.p.shared_curves.get_time_curve(1),
        );
        assert_curve_eq(
            &run.p.cached_vol_curve,
            &run.p.shared_curves.get_vol_curve(0),
        );
        assert!(run.p.engine.is_crossfading());

        let edited = crate::curve::Curve::flat(0.8);
        run.p.shared_curves.set_time_curve(1, &edited);
        run.run(1, true, &[]);
        assert_curve_eq(&run.p.cached_time_curve, &edited);
        run.p.shared_curves.reset_time_slot(1);
        run.run(1, true, &[]);
        assert_curve_eq(
            &run.p.cached_time_curve,
            &run.p.shared_curves.get_time_curve(1),
        );

        run.params().trigger_sync = EnumParam::new("Trigger Sync", TriggerSyncParam::OneBeat);
        run.run(1, true, &[]);
        run.time(0);
        run.run(100, true, &[]);
        assert_eq!(run.p.last_snapshotted_time_slot, 1);
        run.run(24000, true, &[]);
        assert_eq!(run.p.last_snapshotted_time_slot, 0);
        assert_curve_eq(&run.p.cached_time_curve, &crate::curve::Curve::flat(1.0));

        // Switching sync to Instant applies a previously queued change.
        run.time(2);
        let cur = run.n % 24000;
        if cur < 23000 {
            run.run(1, true, &[]);
        }
        run.params().trigger_sync = EnumParam::new("Trigger Sync", TriggerSyncParam::Off);
        run.run(1, true, &[]);
        assert_eq!(run.p.last_snapshotted_time_slot, 2);
    }

    #[test]
    fn test_host_stop_parks_playhead_and_smoothly_passes_dry_audio() {
        let mut run = PluginRun::new();
        assert_eq!(run.p.params.clock_mode.value(), ClockModeParam::Host);

        // Restore colored FX to verify that stopped HOST bypasses the entire chain.
        let fx = FrameTrapParams::default();
        let p = run.params();
        p.bass_safe = fx.bass_safe;
        p.tape_drive = fx.tape_drive;
        p.wow_flutter = fx.wow_flutter;
        p.smear = fx.smear;
        p.output_gain = FloatParam::new(
            "Output Gain",
            0.5,
            FloatRange::Linear { min: 0.0, max: 1.0 },
        );
        run.vol(1);

        let (_, playing, _) = run.run(12000, true, &[]);
        assert!(run.p.engine.delay_state().0 > 0.0);

        let (input, stopped, right) = run.run(1024, false, &[]);
        assert_eq!(run.p.waveform_ghost.playhead(), 0.0);
        // Initial stopped sample remains close to the preceding processed output.
        assert!((stopped[0] - playing[playing.len() - 1]).abs() < 0.2);
        assert!((stopped[0] - input[0]).abs() > 0.001 || (stopped[1] - input[1]).abs() > 0.001);
        assert!((0..100).any(|i| (stopped[i] - input[i]).abs() > 0.001));
        for i in 400..input.len() {
            assert_eq!(stopped[i], input[i]);
            assert_eq!(right[i], -0.5 * input[i]);
        }
        assert_eq!(run.p.engine.delay_state(), (0.0, 0.0));

        let (input, resumed, _) = run.run(2000, true, &[]);
        assert!((resumed[0] - input[0]).abs() < 0.01);
        assert!((1000..2000).any(|i| (resumed[i] - input[i]).abs() > 0.05));
        assert!(resumed.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn test_free_clock_runs_at_host_bpm_while_stopped() {
        let mut run = PluginRun::new();
        let (initial_in, initial_out, _) = run.run(64, false, &[]);
        assert_eq!(initial_in, initial_out);

        run.params().clock_mode = EnumParam::new("Clock Mode", ClockModeParam::Free);
        let (input, out, _) = run.run(12000, false, &[]);
        assert!(!run.p.engine.parked);
        // 12,000 samples at 48 kHz and 120 BPM = 0.5 beat; one bar = 4 beats.
        assert!((run.p.engine.clock_beats_for_test() - 0.5).abs() < 0.001);
        assert!((1000..12000).any(|i| (out[i] - input[i]).abs() > 0.05));

        run.params().clock_mode = EnumParam::new("Clock Mode", ClockModeParam::Host);
        let (input, out, _) = run.run(1024, false, &[]);
        assert!(run.p.engine.parked);
        assert_eq!(input[1023], out[1023]);
        assert_eq!(run.p.engine.clock_beats_for_test(), 0.0);
    }

    #[test]
    fn test_extended_triplet_grid_snaps() {
        use crate::editor::GridSnap;
        assert_eq!(GridSnap::QuarterTrip.label(), "1/4T");
        assert_eq!(GridSnap::ThirtySecTrip.label(), "1/32T");
        assert!((GridSnap::QuarterTrip.snap(0.17) - 1.0 / 6.0).abs() < 1e-6);
        assert!((GridSnap::ThirtySecTrip.snap(0.021) - 1.0 / 48.0).abs() < 1e-6);
    }
}
