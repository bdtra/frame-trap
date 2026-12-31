//! Frame Trap: Arcade CRT Hardware CRT / Fightstick UI (Detra Audio)

use crate::curve::{Curve, CurveMode};
use crate::dsp::engine::{WaveformGhost, WAVEFORM_BINS};
use crate::state::SharedCurves;
use crate::{
    ClockModeParam, FrameTrapParams, LoopLengthParam, TimeBankParam, TriggerSyncParam, VolBankParam,
};
use nih_plug::prelude::*;
use nih_plug_egui::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2,
};
use std::f32::consts::PI;
use std::sync::Arc;

pub const WINDOW_WIDTH: u32 = 1140;
pub const WINDOW_HEIGHT: u32 = 720;

// ============================================================================
// Palette: Matte Fightstick Obsidian, Hot-Magenta Ruby, DBZ Gold, Prism Cyan
// ============================================================================
const BG_MATTE: Color32 = Color32::from_rgb(13, 13, 18);
const PANEL_SLATE: Color32 = Color32::from_rgb(20, 20, 29);
const PANEL_DARK: Color32 = Color32::from_rgb(15, 15, 22);
const PANEL_BORDER: Color32 = Color32::from_rgb(44, 44, 62);
const CRT_BG: Color32 = Color32::from_rgb(8, 9, 15);

const MAGENTA_HOT: Color32 = Color32::from_rgb(255, 42, 122);
const MAGENTA_BRIGHT: Color32 = Color32::from_rgb(255, 118, 174);
const MAGENTA_DIM: Color32 = Color32::from_rgb(110, 22, 58);

const GOLD_DBZ: Color32 = Color32::from_rgb(255, 168, 38);
const GOLD_BRIGHT: Color32 = Color32::from_rgb(255, 212, 112);

const CYAN_PRISM: Color32 = Color32::from_rgb(56, 232, 255);
const VIOLET_PRISM: Color32 = Color32::from_rgb(162, 89, 255);
const ORANGE_TAPE: Color32 = Color32::from_rgb(255, 108, 56);

const TEXT_BRIGHT: Color32 = Color32::from_rgb(242, 244, 252);
const TEXT_MUTED: Color32 = Color32::from_rgb(142, 148, 172);
const TEXT_DIM: Color32 = Color32::from_rgb(92, 96, 118);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CurveViewMode {
    Time,
    Volume,
    Dual,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GridSnap {
    Off,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySec,
    EighthTrip,
    SixtTrip,
    QuarterTrip,
    ThirtySecTrip,
}

impl GridSnap {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySec => "1/32",
            Self::EighthTrip => "1/8T",
            Self::SixtTrip => "1/16T",
            Self::QuarterTrip => "1/4T",
            Self::ThirtySecTrip => "1/32T",
        }
    }

    pub fn divisions(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Quarter => Some(4.0),
            Self::Eighth => Some(8.0),
            Self::Sixteenth => Some(16.0),
            Self::ThirtySec => Some(32.0),
            Self::EighthTrip => Some(12.0),
            Self::SixtTrip => Some(24.0),
            Self::QuarterTrip => Some(6.0),
            Self::ThirtySecTrip => Some(48.0),
        }
    }

    pub fn snap(self, v: f32) -> f32 {
        if let Some(d) = self.divisions() {
            (v * d).round() / d
        } else {
            v
        }
    }
}

pub struct EditorUiState {
    pub view_mode: CurveViewMode,
    pub edit_target_is_time: bool,
    pub grid_snap: GridSnap,
    pub selected_point: Option<usize>,
    pub dragging_point: Option<usize>,
    pub default_mode: CurveMode,
}

impl Default for EditorUiState {
    fn default() -> Self {
        Self {
            view_mode: CurveViewMode::Dual,
            edit_target_is_time: true,
            grid_snap: GridSnap::Sixteenth,
            selected_point: None,
            dragging_point: None,
            default_mode: CurveMode::Linear,
        }
    }
}

pub fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_MATTE;
    visuals.panel_fill = BG_MATTE;
    visuals.extreme_bg_color = CRT_BG;
    visuals.faint_bg_color = PANEL_DARK;
    visuals.widgets.noninteractive.bg_fill = PANEL_SLATE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_BRIGHT);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 28, 40);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_BRIGHT);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 38, 54);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.bg_fill = Color32::from_rgb(48, 32, 52);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.selection.bg_fill = MAGENTA_DIM;
    visuals.selection.stroke = Stroke::new(1.0_f32, MAGENTA_HOT);
    ctx.set_visuals(visuals);
}

// ============================================================================
// Main UI Entry Point
// ============================================================================

pub fn draw_frame_trap_ui(
    ctx: &egui::Context,
    setter: &ParamSetter,
    params: &Arc<FrameTrapParams>,
    shared_curves: &Arc<SharedCurves>,
    ghost: &Arc<WaveformGhost>,
    ui_state: &mut EditorUiState,
) {
    shared_curves.load_time_bank(params.time_bank.value().index());
    shared_curves.load_vol_bank(params.vol_bank.value().index());

    let panel_frame = egui::Frame::new()
        .fill(BG_MATTE)
        .inner_margin(egui::Margin::ZERO);

    egui::CentralPanel::default()
        .frame(panel_frame)
        .show(ctx, |ui| {
            // 0. TOP PRISM RAINBOW LIGHT FLARE BAR (3px)
            draw_prism_accent_bar(ui);

            egui::Frame::new()
                .fill(BG_MATTE)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    // 1. HEADER BAR
                    draw_header(ui, setter, params);
                    ui.add_space(8.0);

                    // 2. MAIN TWO-COLUMN WORKSPACE (exact pixel budget inside 1112px)
                    let left_w = 696.0_f32;
                    let right_w = 404.0_f32;

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;

                        // LEFT COLUMN: Toolbar + CRT Curve Canvas + Bottom Control Deck
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            draw_curve_toolbar(ui, left_w, params, shared_curves, ui_state);
                            ui.add_space(6.0);
                            draw_crt_curve_canvas(
                                ui,
                                left_w,
                                412.0,
                                params,
                                shared_curves,
                                ghost,
                                ui_state,
                            );
                            ui.add_space(10.0);
                            draw_bottom_control_deck(ui, left_w, setter, params);
                        });

                        // RIGHT COLUMN: 36-Slot Sanwa Time Matrix + 36-Slot Sanwa Volume Matrix
                        ui.vertical(|ui| {
                            ui.set_width(right_w);
                            draw_sanwa_time_matrix(
                                ui,
                                right_w,
                                setter,
                                params,
                                shared_curves,
                                ui_state,
                            );
                            ui.add_space(10.0);
                            draw_sanwa_vol_matrix(
                                ui,
                                right_w,
                                setter,
                                params,
                                shared_curves,
                                ui_state,
                            );
                        });
                    });
                });
        });

    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

// ============================================================================
// Top Prism Accent Bar
// ============================================================================

fn draw_prism_accent_bar(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 3.0), Sense::hover());
    let p = ui.painter();
    let stops = [
        MAGENTA_HOT,
        ORANGE_TAPE,
        GOLD_DBZ,
        Color32::from_rgb(255, 228, 77),
        CYAN_PRISM,
        VIOLET_PRISM,
        MAGENTA_HOT,
    ];
    let segs = 40usize;
    let sw = rect.width() / segs as f32;
    for i in 0..segs {
        let t = i as f32 / segs as f32 * (stops.len() - 1) as f32;
        let idx = (t.floor() as usize).min(stops.len() - 2);
        let frac = t - idx as f32;
        let c = lerp_color(stops[idx], stops[idx + 1], frac);
        let r = Rect::from_min_max(
            Pos2::new(rect.min.x + i as f32 * sw, rect.min.y),
            Pos2::new(rect.min.x + (i + 1) as f32 * sw + 0.5, rect.max.y),
        );
        p.rect_filled(r, 0.0, c);
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8,
        (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8,
        (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8,
    )
}

// ============================================================================
// Header Bar
// ============================================================================

fn draw_header(ui: &mut egui::Ui, setter: &ParamSetter, params: &Arc<FrameTrapParams>) {
    ui.horizontal(|ui| {
        let (gem_rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
        draw_ruby_gem(ui.painter(), gem_rect);

        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("FRAME TRAP")
                        .font(FontId::new(22.0, FontFamily::Proportional))
                        .strong()
                        .color(TEXT_BRIGHT),
                );
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(Color32::from_rgb(30, 20, 36))
                    .stroke(Stroke::new(1.0_f32, MAGENTA_DIM))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("DETRA AUDIO")
                                .font(FontId::new(9.5, FontFamily::Monospace))
                                .strong()
                                .color(MAGENTA_BRIGHT),
                        );
                    });
            });
            ui.label(
                egui::RichText::new("CH-03 // TIME & GATE ENGINE  •  MIDI T: C1-B3  V: C4-B6")
                    .font(FontId::new(10.0, FontFamily::Monospace))
                    .color(TEXT_MUTED),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.spacing_mut().button_padding.x = 4.0;
            let cur_sync = params.trigger_sync.value();
            for &(val, lbl) in &[
                (TriggerSyncParam::OneBar, "1 BAR"),
                (TriggerSyncParam::OneBeat, "1 BEAT"),
                (TriggerSyncParam::QuarterBeat, "1/4 BT"),
                (TriggerSyncParam::Off, "INSTANT"),
            ] {
                if pill_button(ui, lbl, cur_sync == val, GOLD_DBZ, 44.0) {
                    setter.begin_set_parameter(&params.trigger_sync);
                    setter.set_parameter(&params.trigger_sync, val);
                    setter.end_set_parameter(&params.trigger_sync);
                }
            }
            ui.label(
                egui::RichText::new("SYNC")
                    .font(FontId::new(10.0, FontFamily::Monospace))
                    .color(TEXT_MUTED),
            );

            ui.add_space(10.0);

            let cur_loop = params.loop_length.value();
            for &(val, lbl) in &[
                (LoopLengthParam::FourBars, "4 BARS"),
                (LoopLengthParam::TwoBars, "2 BARS"),
                (LoopLengthParam::OneBar, "1 BAR"),
                (LoopLengthParam::HalfBar, "1/2 BAR"),
            ] {
                if pill_button(ui, lbl, cur_loop == val, CYAN_PRISM, 46.0) {
                    setter.begin_set_parameter(&params.loop_length);
                    setter.set_parameter(&params.loop_length, val);
                    setter.end_set_parameter(&params.loop_length);
                }
            }
            ui.label(
                egui::RichText::new("LOOP")
                    .font(FontId::new(10.0, FontFamily::Monospace))
                    .color(TEXT_MUTED),
            );

            ui.add_space(10.0);

            let cur_clock = params.clock_mode.value();
            for &(val, lbl) in &[
                (ClockModeParam::Free, "FREE"),
                (ClockModeParam::Host, "HOST"),
            ] {
                if pill_button(ui, lbl, cur_clock == val, MAGENTA_BRIGHT, 38.0) {
                    setter.begin_set_parameter(&params.clock_mode);
                    setter.set_parameter(&params.clock_mode, val);
                    setter.end_set_parameter(&params.clock_mode);
                }
            }
        });
    });
}

fn draw_ruby_gem(p: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.46;

    p.circle_filled(
        c,
        r * 1.18,
        Color32::from_rgba_unmultiplied(255, 42, 122, 32),
    );

    let top = c + Vec2::new(0.0, -r);
    let ul = c + Vec2::new(-r * 0.78, -r * 0.34);
    let ur = c + Vec2::new(r * 0.78, -r * 0.34);
    let ll = c + Vec2::new(-r * 0.62, r * 0.42);
    let lr = c + Vec2::new(r * 0.62, r * 0.42);
    let bot = c + Vec2::new(0.0, r);
    let mid = c + Vec2::new(0.0, -r * 0.06);

    p.add(Shape::convex_polygon(
        vec![top, ur, mid, ul],
        MAGENTA_BRIGHT,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![ul, mid, ll],
        MAGENTA_HOT,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![ur, lr, mid],
        Color32::from_rgb(205, 18, 92),
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![ll, mid, bot],
        Color32::from_rgb(160, 14, 72),
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![mid, lr, bot],
        Color32::from_rgb(112, 10, 52),
        Stroke::NONE,
    ));

    let glint = vec![
        top + Vec2::new(0.0, 2.0),
        c + Vec2::new(r * 0.25, -r * 0.22),
        c + Vec2::new(-r * 0.15, -r * 0.16),
    ];
    p.add(Shape::convex_polygon(
        glint,
        Color32::from_rgba_unmultiplied(255, 235, 248, 185),
        Stroke::NONE,
    ));

    let rim = vec![top, ur, lr, bot, ll, ul, top];
    p.add(Shape::line(
        rim,
        Stroke::new(1.1_f32, Color32::from_rgb(255, 165, 205)),
    ));
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool, accent: Color32, min_w: f32) -> bool {
    let bg = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38)
    } else {
        PANEL_DARK
    };
    let stroke = if active {
        Stroke::new(1.2_f32, accent)
    } else {
        Stroke::new(1.0_f32, PANEL_BORDER)
    };
    let txt_col = if active { accent } else { TEXT_MUTED };

    let btn = egui::Button::new(
        egui::RichText::new(label)
            .font(FontId::new(9.8, FontFamily::Monospace))
            .strong()
            .color(txt_col),
    )
    .fill(bg)
    .stroke(stroke)
    .corner_radius(CornerRadius::same(4))
    .min_size(Vec2::new(min_w, 22.0));

    ui.add(btn).clicked()
}

// ============================================================================
// Curve Editor Toolbar (Cleanly spaced, zero overlap)
// ============================================================================

fn draw_curve_toolbar(
    ui: &mut egui::Ui,
    width: f32,
    params: &Arc<FrameTrapParams>,
    shared_curves: &Arc<SharedCurves>,
    ui_state: &mut EditorUiState,
) {
    egui::Frame::new()
        .fill(PANEL_SLATE)
        .stroke(Stroke::new(1.0_f32, PANEL_BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(width - 18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                // View Mode pills
                if pill_button(
                    ui,
                    "TIME",
                    ui_state.view_mode == CurveViewMode::Time,
                    MAGENTA_HOT,
                    38.0,
                ) {
                    ui_state.view_mode = CurveViewMode::Time;
                    ui_state.edit_target_is_time = true;
                }
                if pill_button(
                    ui,
                    "VOL",
                    ui_state.view_mode == CurveViewMode::Volume,
                    GOLD_DBZ,
                    34.0,
                ) {
                    ui_state.view_mode = CurveViewMode::Volume;
                    ui_state.edit_target_is_time = false;
                }
                if pill_button(
                    ui,
                    "DUAL",
                    ui_state.view_mode == CurveViewMode::Dual,
                    CYAN_PRISM,
                    38.0,
                ) {
                    ui_state.view_mode = CurveViewMode::Dual;
                }

                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("SNAP")
                        .font(FontId::new(9.5, FontFamily::Monospace))
                        .color(TEXT_DIM),
                );
                egui::ComboBox::from_id_salt("grid_snap_combo")
                    .width(58.0)
                    .selected_text(
                        egui::RichText::new(ui_state.grid_snap.label())
                            .font(FontId::new(10.0, FontFamily::Monospace))
                            .strong()
                            .color(CYAN_PRISM),
                    )
                    .show_ui(ui, |ui| {
                        for &s in &[
                            GridSnap::Off,
                            GridSnap::Quarter,
                            GridSnap::Eighth,
                            GridSnap::Sixteenth,
                            GridSnap::ThirtySec,
                            GridSnap::QuarterTrip,
                            GridSnap::EighthTrip,
                            GridSnap::SixtTrip,
                            GridSnap::ThirtySecTrip,
                        ] {
                            if ui
                                .selectable_label(ui_state.grid_snap == s, s.label())
                                .clicked()
                            {
                                ui_state.grid_snap = s;
                            }
                        }
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if pill_button(ui, "RESET", false, TEXT_MUTED, 44.0) {
                        let ts = params.time_slot.value().clamp(0, 35) as usize;
                        let vs = params.vol_slot.value().clamp(0, 35) as usize;
                        if ui_state.edit_target_is_time {
                            shared_curves.reset_time_slot(ts);
                        } else {
                            shared_curves.reset_vol_slot(vs);
                        }
                    }

                    let mutate_btn = egui::Button::new(
                        egui::RichText::new("MUTATE")
                            .font(FontId::new(10.0, FontFamily::Monospace))
                            .strong()
                            .color(BG_MATTE),
                    )
                    .fill(MAGENTA_HOT)
                    .stroke(Stroke::new(1.0_f32, MAGENTA_BRIGHT))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(58.0, 22.0));

                    if ui.add(mutate_btn).clicked() {
                        let ts = params.time_slot.value().clamp(0, 35) as usize;
                        let vs = params.vol_slot.value().clamp(0, 35) as usize;
                        if ui_state.edit_target_is_time {
                            shared_curves.mutate_time_slot(ts);
                        } else {
                            shared_curves.mutate_vol_slot(vs);
                        }
                    }

                    ui.add_space(4.0);

                    for &(mode, lbl) in &[
                        (CurveMode::Tension(-0.6), "TENS"),
                        (CurveMode::Smooth, "SMTH"),
                        (CurveMode::Hold, "HOLD"),
                        (CurveMode::Linear, "LIN"),
                    ] {
                        let is_cur = std::mem::discriminant(&ui_state.default_mode)
                            == std::mem::discriminant(&mode);
                        if pill_button(ui, lbl, is_cur, GOLD_DBZ, 38.0) {
                            ui_state.default_mode = mode;
                            if let Some(sel) = ui_state.selected_point {
                                let ts = params.time_slot.value().clamp(0, 35) as usize;
                                let vs = params.vol_slot.value().clamp(0, 35) as usize;
                                if ui_state.edit_target_is_time {
                                    let mut c = shared_curves.get_time_curve(ts);
                                    if sel < c.points.len() {
                                        c.points[sel].mode = mode;
                                        shared_curves.set_time_curve(ts, &c);
                                    }
                                } else {
                                    let mut c = shared_curves.get_vol_curve(vs);
                                    if sel < c.points.len() {
                                        c.points[sel].mode = mode;
                                        shared_curves.set_vol_curve(vs, &c);
                                    }
                                }
                            }
                        }
                    }
                });
            });
        });
}

// ============================================================================
// CRT Oscilloscope Curve Editor Canvas
// ============================================================================

fn draw_crt_curve_canvas(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    params: &Arc<FrameTrapParams>,
    shared_curves: &Arc<SharedCurves>,
    ghost: &Arc<WaveformGhost>,
    ui_state: &mut EditorUiState,
) {
    let (outer_rect, response) =
        ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let p = ui.painter();

    p.rect_filled(outer_rect, CornerRadius::same(8), CRT_BG);
    p.rect_stroke(
        outer_rect,
        CornerRadius::same(8),
        Stroke::new(1.5_f32, PANEL_BORDER),
        StrokeKind::Inside,
    );

    let pad_l = 36.0;
    let pad_r = 34.0;
    let pad_t = 22.0;
    let pad_b = 24.0;
    let grid = Rect::from_min_max(
        Pos2::new(outer_rect.min.x + pad_l, outer_rect.min.y + pad_t),
        Pos2::new(outer_rect.max.x - pad_r, outer_rect.max.y - pad_b),
    );

    // Subtle CRT phosphor horizontal scanlines
    let mut sy = outer_rect.min.y + 3.0;
    while sy < outer_rect.max.y - 2.0 {
        p.line_segment(
            [
                Pos2::new(outer_rect.min.x + 2.0, sy),
                Pos2::new(outer_rect.max.x - 2.0, sy),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 5)),
        );
        sy += 3.0;
    }

    // 1. Live Scrolling Waveform Ghost behind grid
    let mut bins = [0.0f32; WAVEFORM_BINS];
    ghost.read_bins(&mut bins);
    let mid_y = grid.center().y;
    let half_h = grid.height() * 0.42;
    let bin_w = grid.width() / WAVEFORM_BINS as f32;
    for (i, &amp) in bins.iter().enumerate() {
        let a = amp.clamp(0.0, 1.0);
        if a > 0.01 {
            let x = grid.min.x + (i as f32 + 0.5) * bin_w;
            let h = a * half_h;
            p.line_segment(
                [Pos2::new(x, mid_y - h), Pos2::new(x, mid_y + h)],
                Stroke::new(
                    (bin_w * 0.85).max(1.2_f32),
                    Color32::from_rgba_unmultiplied(56, 232, 255, 28),
                ),
            );
        }
    }

    // 2. Beat & Subdivision Grid
    let divs = ui_state.grid_snap.divisions().unwrap_or(16.0) as usize;
    for i in 0..=divs {
        let frac = i as f32 / divs as f32;
        let x = grid.min.x + frac * grid.width();
        let is_beat = (i * 4) % divs == 0;
        let col = if is_beat {
            Color32::from_rgba_unmultiplied(150, 160, 200, 52)
        } else {
            Color32::from_rgba_unmultiplied(120, 130, 170, 20)
        };
        p.line_segment(
            [Pos2::new(x, grid.min.y), Pos2::new(x, grid.max.y)],
            Stroke::new(1.0_f32, col),
        );
    }
    for j in 0..=4 {
        let frac = j as f32 / 4.0;
        let y = grid.min.y + frac * grid.height();
        let col = if j == 0 || j == 4 {
            Color32::from_rgba_unmultiplied(150, 160, 200, 58)
        } else {
            Color32::from_rgba_unmultiplied(120, 130, 170, 22)
        };
        p.line_segment(
            [Pos2::new(grid.min.x, y), Pos2::new(grid.max.x, y)],
            Stroke::new(1.0_f32, col),
        );
    }

    // Axis Labels
    let beat_labels = ["BEAT 1", "BEAT 2", "BEAT 3", "BEAT 4"];
    for (b, lbl) in beat_labels.iter().enumerate() {
        let x = grid.min.x + (b as f32 / 4.0) * grid.width() + 4.0;
        p.text(
            Pos2::new(x, grid.max.y + 11.0),
            Align2::LEFT_CENTER,
            *lbl,
            FontId::new(9.5, FontFamily::Monospace),
            TEXT_DIM,
        );
    }
    for &(frac, lbl) in &[(0.0, "0"), (0.5, "-1/2"), (1.0, "-1B")] {
        let y = grid.min.y + frac * grid.height();
        p.text(
            Pos2::new(grid.min.x - 6.0, y),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::new(9.0, FontFamily::Monospace),
            MAGENTA_BRIGHT,
        );
    }
    for &(frac, lbl) in &[(0.0, "100"), (0.5, "50"), (1.0, "0%")] {
        let y = grid.min.y + frac * grid.height();
        p.text(
            Pos2::new(grid.max.x + 6.0, y),
            Align2::LEFT_CENTER,
            lbl,
            FontId::new(9.0, FontFamily::Monospace),
            GOLD_BRIGHT,
        );
    }

    // 3. Active Curves
    let ts = params.time_slot.value().clamp(0, 35) as usize;
    let vs = params.vol_slot.value().clamp(0, 35) as usize;
    let mut time_curve = shared_curves.get_time_curve(ts);
    let mut vol_curve = shared_curves.get_vol_curve(vs);

    match ui_state.view_mode {
        CurveViewMode::Time => {
            draw_curve_glow(p, grid, &time_curve, MAGENTA_HOT, 1.0);
        }
        CurveViewMode::Volume => {
            draw_curve_glow(p, grid, &vol_curve, GOLD_DBZ, 1.0);
        }
        CurveViewMode::Dual => {
            if ui_state.edit_target_is_time {
                draw_curve_glow(p, grid, &vol_curve, GOLD_DBZ, 0.58);
                draw_curve_glow(p, grid, &time_curve, MAGENTA_HOT, 1.0);
            } else {
                draw_curve_glow(p, grid, &time_curve, MAGENTA_HOT, 0.58);
                draw_curve_glow(p, grid, &vol_curve, GOLD_DBZ, 1.0);
            }
        }
    }

    // 4. Interactive Breakpoint Editing
    let active_is_time = match ui_state.view_mode {
        CurveViewMode::Time => true,
        CurveViewMode::Volume => false,
        CurveViewMode::Dual => ui_state.edit_target_is_time,
    };
    let active_col = if active_is_time {
        MAGENTA_HOT
    } else {
        GOLD_DBZ
    };
    let active_curve = if active_is_time {
        &mut time_curve
    } else {
        &mut vol_curve
    };

    let to_screen = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            grid.min.x + x.clamp(0.0, 1.0) * grid.width(),
            grid.max.y - y.clamp(0.0, 1.0) * grid.height(),
        )
    };
    let from_screen = |pos: Pos2| -> (f32, f32) {
        let nx = ((pos.x - grid.min.x) / grid.width()).clamp(0.0, 1.0);
        let ny = ((grid.max.y - pos.y) / grid.height()).clamp(0.0, 1.0);
        (nx, ny)
    };

    let mut dirty = false;

    if let Some(pos) = response.interact_pointer_pos() {
        if response.secondary_clicked() {
            if let Some((idx, dist)) = find_nearest_point(active_curve, pos, to_screen) {
                if dist < 14.0 && idx > 0 && idx + 1 < active_curve.points.len() {
                    active_curve.remove_point(idx);
                    ui_state.selected_point = None;
                    dirty = true;
                }
            }
        }

        if response.double_clicked() && grid.contains(pos) {
            let (raw_x, raw_y) = from_screen(pos);
            let sx = ui_state.grid_snap.snap(raw_x);
            let sy = ui_state.grid_snap.snap(raw_y);
            let idx = active_curve.add_point(sx, sy, ui_state.default_mode);
            ui_state.selected_point = Some(idx);
            dirty = true;
        }

        if response.drag_started() {
            if let Some((idx, dist)) = find_nearest_point(active_curve, pos, to_screen) {
                if dist < 16.0 {
                    ui_state.dragging_point = Some(idx);
                    ui_state.selected_point = Some(idx);
                }
            }
        }

        if response.dragged() {
            if let Some(idx) = ui_state.dragging_point {
                if idx < active_curve.points.len() {
                    let (raw_x, raw_y) = from_screen(pos);
                    let sy = ui_state.grid_snap.snap(raw_y).clamp(0.0, 1.0);
                    let last = active_curve.points.len() - 1;
                    if idx == 0 {
                        active_curve.points[0].x = 0.0;
                        active_curve.points[0].y = sy;
                    } else if idx == last {
                        active_curve.points[last].x = 1.0;
                        active_curve.points[last].y = sy;
                    } else {
                        let min_x = active_curve.points[idx - 1].x + 0.005;
                        let max_x = active_curve.points[idx + 1].x - 0.005;
                        let sx = ui_state.grid_snap.snap(raw_x).clamp(min_x, max_x);
                        active_curve.points[idx].x = sx;
                        active_curve.points[idx].y = sy;
                    }
                    dirty = true;
                }
            }
        }
    }

    if response.drag_stopped() {
        ui_state.dragging_point = None;
    }

    if dirty {
        if active_is_time {
            shared_curves.set_time_curve(ts, active_curve);
        } else {
            shared_curves.set_vol_curve(vs, active_curve);
        }
    }

    // Breakpoint Handles
    for (i, pt) in active_curve.points.iter().enumerate() {
        let sp = to_screen(pt.x, pt.y);
        let selected = ui_state.selected_point == Some(i);
        let rad = if selected { 6.0_f32 } else { 4.8_f32 };
        p.circle_filled(
            sp,
            rad + 3.0,
            Color32::from_rgba_unmultiplied(active_col.r(), active_col.g(), active_col.b(), 60),
        );
        p.circle_filled(sp, rad, CRT_BG);
        p.circle_stroke(sp, rad, Stroke::new(1.8_f32, active_col));
    }

    // 5. Luminous Cyan Playhead Sweep
    let ph = ghost.playhead().clamp(0.0, 1.0);
    let ph_x = grid.min.x + ph * grid.width();
    p.line_segment(
        [Pos2::new(ph_x, grid.min.y), Pos2::new(ph_x, grid.max.y)],
        Stroke::new(4.5_f32, Color32::from_rgba_unmultiplied(56, 232, 255, 42)),
    );
    p.line_segment(
        [Pos2::new(ph_x, grid.min.y), Pos2::new(ph_x, grid.max.y)],
        Stroke::new(1.5_f32, CYAN_PRISM),
    );
    let top_ph = Pos2::new(ph_x, grid.min.y);
    p.add(Shape::convex_polygon(
        vec![
            top_ph + Vec2::new(0.0, -5.0),
            top_ph + Vec2::new(4.5, 0.0),
            top_ph + Vec2::new(0.0, 5.0),
            top_ph + Vec2::new(-4.5, 0.0),
        ],
        CYAN_PRISM,
        Stroke::NONE,
    ));

    // CRT Top HUD
    let hud_text = format!(
        "T{:02}: {}   |   V{:02}: {}",
        ts + 1,
        shared_curves.time_slot_name(ts),
        vs + 1,
        shared_curves.vol_slot_name(vs)
    );
    p.text(
        Pos2::new(grid.min.x + 2.0, outer_rect.min.y + 11.0),
        Align2::LEFT_CENTER,
        hud_text,
        FontId::new(9.5, FontFamily::Monospace),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(grid.max.x - 2.0, outer_rect.min.y + 11.0),
        Align2::RIGHT_CENTER,
        "DRAG: MOVE  •  DBL-CLICK: ADD  •  R-CLICK: DEL",
        FontId::new(8.5, FontFamily::Monospace),
        TEXT_DIM,
    );
}

fn find_nearest_point(
    curve: &Curve,
    pos: Pos2,
    to_screen: impl Fn(f32, f32) -> Pos2,
) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (i, pt) in curve.points.iter().enumerate() {
        let d = to_screen(pt.x, pt.y).distance(pos);
        if best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((i, d));
        }
    }
    best
}

fn draw_curve_glow(p: &egui::Painter, grid: Rect, curve: &Curve, color: Color32, opacity: f32) {
    let samples = 180usize;
    let mut pts = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let x = i as f32 / samples as f32;
        let y = curve.evaluate(x);
        pts.push(Pos2::new(
            grid.min.x + x * grid.width(),
            grid.max.y - y * grid.height(),
        ));
    }

    // Subtle glassy fill under the curve (keeps CRT dark and high-contrast)
    let fill_alpha = (13.0 * opacity) as u8;
    let fill_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), fill_alpha);
    for pair in pts.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let quad = vec![a, b, Pos2::new(b.x, grid.max.y), Pos2::new(a.x, grid.max.y)];
        p.add(Shape::convex_polygon(quad, fill_col, Stroke::NONE));
    }

    // Outer phosphor glow stroke
    let glow_alpha = (70.0 * opacity) as u8;
    p.add(Shape::line(
        pts.clone(),
        Stroke::new(
            5.0_f32,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), glow_alpha),
        ),
    ));

    // Crisp neon core stroke
    let core_alpha = (255.0 * opacity) as u8;
    p.add(Shape::line(
        pts,
        Stroke::new(
            2.2_f32,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), core_alpha),
        ),
    ));
}

// ============================================================================
// Bottom Control Deck: Engine & Bass-Safe + Salt & Pepper FX
// ============================================================================

fn draw_bottom_control_deck(
    ui: &mut egui::Ui,
    width: f32,
    setter: &ParamSetter,
    params: &Arc<FrameTrapParams>,
) {
    let gap = 10.0_f32;
    let left_card_w = 404.0_f32;
    let right_card_w = width - left_card_w - gap; // 282px

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Card 1: MIX, DE-CLICK & BASS-SAFE SPLIT
        egui::Frame::new()
            .fill(PANEL_SLATE)
            .stroke(Stroke::new(1.0_f32, PANEL_BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(left_card_w - 22.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MIX & BASS-SAFE ENGINE")
                                .font(FontId::new(10.5, FontFamily::Monospace))
                                .strong()
                                .color(CYAN_PRISM),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let bs = params.bass_safe.value();
                            if pill_button(
                                ui,
                                if bs { "BASS-SAFE ON" } else { "BASS-SAFE OFF" },
                                bs,
                                CYAN_PRISM,
                                92.0,
                            ) {
                                setter.begin_set_parameter(&params.bass_safe);
                                setter.set_parameter(&params.bass_safe, !bs);
                                setter.end_set_parameter(&params.bass_safe);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.time_mix,
                            "TIME MIX",
                            MAGENTA_HOT,
                            false,
                        );
                        draw_rotary_knob(ui, setter, &params.vol_mix, "VOL MIX", GOLD_DBZ, false);
                        draw_rotary_knob(ui, setter, &params.dry_wet, "DRY/WET", CYAN_PRISM, false);
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.declick_ms,
                            "DE-CLICK",
                            CYAN_PRISM,
                            false,
                        );
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.bass_freq,
                            "SPLIT HZ",
                            GOLD_DBZ,
                            false,
                        );
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.output_gain,
                            "OUT GAIN",
                            TEXT_BRIGHT,
                            false,
                        );
                    });
                });
            });

        // Card 2: SALT & PEPPER FX STRIP
        egui::Frame::new()
            .fill(PANEL_SLATE)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(86, 36, 72)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(right_card_w - 22.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("SALT & PEPPER FX")
                                .font(FontId::new(10.5, FontFamily::Monospace))
                                .strong()
                                .color(MAGENTA_BRIGHT),
                        );
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.tape_drive,
                            "TAPE DRV",
                            ORANGE_TAPE,
                            false,
                        );
                        draw_rotary_knob(
                            ui,
                            setter,
                            &params.wow_flutter,
                            "WOW/FLUT",
                            MAGENTA_HOT,
                            false,
                        );
                        draw_rotary_knob(ui, setter, &params.dj_tilt, "DJ TILT", CYAN_PRISM, true);
                        draw_rotary_knob(ui, setter, &params.smear, "SMEAR", VIOLET_PRISM, false);
                    });
                });
            });
    });
}

fn draw_rotary_knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    accent: Color32,
    bipolar: bool,
) {
    let w = 60.0_f32;
    let h = 96.0_f32;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let p = ui.painter();

    let norm = param.unmodulated_normalized_value();

    if response.drag_started() {
        setter.begin_set_parameter(param);
    }
    if response.dragged() {
        let delta = -response.drag_delta().y * 0.005;
        let next = (norm + delta).clamp(0.0, 1.0);
        setter.set_parameter_normalized(param, next);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }
    if response.double_clicked() {
        setter.begin_set_parameter(param);
        setter.set_parameter_normalized(param, param.default_normalized_value());
        setter.end_set_parameter(param);
    }

    let center = Pos2::new(rect.center().x, rect.min.y + 34.0);
    let radius = 20.5_f32;

    let start_ang = 0.75 * PI;
    let sweep = 1.5 * PI;

    draw_arc(
        p,
        center,
        radius + 4.5,
        start_ang,
        start_ang + sweep,
        Stroke::new(3.0_f32, Color32::from_rgb(34, 34, 48)),
    );

    let val_ang = start_ang + norm * sweep;
    if bipolar {
        let mid_ang = start_ang + 0.5 * sweep;
        let col = if norm < 0.5 { CYAN_PRISM } else { GOLD_DBZ };
        let (a0, a1) = if val_ang < mid_ang {
            (val_ang, mid_ang)
        } else {
            (mid_ang, val_ang)
        };
        if (a1 - a0).abs() > 0.02 {
            draw_arc(p, center, radius + 4.5, a0, a1, Stroke::new(3.4_f32, col));
        }
    } else if norm > 0.005 {
        draw_arc(
            p,
            center,
            radius + 4.5,
            start_ang,
            val_ang,
            Stroke::new(3.4_f32, accent),
        );
    }

    p.circle_filled(center, radius, Color32::from_rgb(20, 20, 28));
    p.circle_stroke(
        center,
        radius,
        Stroke::new(1.5_f32, Color32::from_rgb(58, 58, 78)),
    );
    p.circle_filled(center, radius - 4.0, Color32::from_rgb(26, 26, 36));

    let dir = Vec2::new(val_ang.cos(), val_ang.sin());
    p.line_segment(
        [center + dir * 4.0, center + dir * (radius - 3.0)],
        Stroke::new(
            2.4_f32,
            if bipolar && norm > 0.5 {
                GOLD_DBZ
            } else {
                accent
            },
        ),
    );

    p.text(
        Pos2::new(rect.center().x, rect.min.y + 69.0),
        Align2::CENTER_CENTER,
        label,
        FontId::new(8.6, FontFamily::Monospace),
        TEXT_MUTED,
    );
    p.text(
        Pos2::new(rect.center().x, rect.min.y + 84.0),
        Align2::CENTER_CENTER,
        param.to_string(),
        FontId::new(9.5, FontFamily::Monospace),
        TEXT_BRIGHT,
    );
}

fn draw_arc(p: &egui::Painter, center: Pos2, radius: f32, a0: f32, a1: f32, stroke: Stroke) {
    let steps = 28usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
        pts.push(center + Vec2::new(a.cos() * radius, a.sin() * radius));
    }
    p.add(Shape::line(pts, stroke));
}

// ============================================================================
// Right Column: 36-Slot Sanwa Arcade Button Matrices
// ============================================================================

fn draw_sanwa_time_matrix(
    ui: &mut egui::Ui,
    width: f32,
    setter: &ParamSetter,
    params: &Arc<FrameTrapParams>,
    shared_curves: &Arc<SharedCurves>,
    ui_state: &mut EditorUiState,
) {
    let active_slot = params.time_slot.value().clamp(0, 35) as usize;
    let cur_bank = params.time_bank.value();

    egui::Frame::new()
        .fill(PANEL_SLATE)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(86, 32, 64)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width - 22.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("TIME MATRIX")
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .strong()
                            .color(MAGENTA_HOT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("time_bank_combo")
                            .width(164.0)
                            .selected_text(
                                egui::RichText::new(
                                    shared_curves.time_bank_names()[cur_bank.index()],
                                )
                                .font(FontId::new(10.0, FontFamily::Monospace))
                                .color(TEXT_BRIGHT),
                            )
                            .show_ui(ui, |ui| {
                                for &(b, lbl) in &[
                                    (TimeBankParam::Essentials, "CH-03 Essentials"),
                                    (TimeBankParam::Combo, "Combo & Glitch"),
                                    (TimeBankParam::Turntable, "Turntable & Crate"),
                                    (TimeBankParam::Boss, "Boss Phase & Chaos"),
                                ] {
                                    if ui.selectable_label(cur_bank == b, lbl).clicked() {
                                        setter.begin_set_parameter(&params.time_bank);
                                        setter.set_parameter(&params.time_bank, b);
                                        setter.end_set_parameter(&params.time_bank);
                                        shared_curves.load_time_bank(b.index());
                                    }
                                }
                            });
                    });
                });

                ui.label(
                    egui::RichText::new(format!(
                        "ACTIVE {:02} · {}",
                        active_slot + 1,
                        shared_curves.time_slot_name(active_slot)
                    ))
                    .font(FontId::new(10.5, FontFamily::Monospace))
                    .strong()
                    .color(MAGENTA_BRIGHT),
                );
                ui.add_space(6.0);

                for row in 0..6 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for col in 0..6 {
                            let idx = row * 6 + col;
                            let name = shared_curves.time_slot_name(idx);
                            if draw_sanwa_button(ui, idx + 1, idx == active_slot, MAGENTA_HOT, name)
                            {
                                setter.begin_set_parameter(&params.time_slot);
                                setter.set_parameter(&params.time_slot, idx as i32);
                                setter.end_set_parameter(&params.time_slot);
                                ui_state.edit_target_is_time = true;
                            }
                        }
                    });
                    if row < 5 {
                        ui.add_space(5.0);
                    }
                }
            });
        });
}

fn draw_sanwa_vol_matrix(
    ui: &mut egui::Ui,
    width: f32,
    setter: &ParamSetter,
    params: &Arc<FrameTrapParams>,
    shared_curves: &Arc<SharedCurves>,
    ui_state: &mut EditorUiState,
) {
    let active_slot = params.vol_slot.value().clamp(0, 35) as usize;
    let cur_bank = params.vol_bank.value();

    egui::Frame::new()
        .fill(PANEL_SLATE)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(92, 66, 26)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width - 22.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("VOLUME / GATE MATRIX")
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .strong()
                            .color(GOLD_DBZ),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("vol_bank_combo")
                            .width(164.0)
                            .selected_text(
                                egui::RichText::new(
                                    shared_curves.vol_bank_names()[cur_bank.index()],
                                )
                                .font(FontId::new(10.0, FontFamily::Monospace))
                                .color(TEXT_BRIGHT),
                            )
                            .show_ui(ui, |ui| {
                                for &(b, lbl) in &[
                                    (VolBankParam::Sidechain, "Sidechain & Pump"),
                                    (VolBankParam::Gates, "Arcade & Trance Gates"),
                                    (VolBankParam::Chops, "MPC & Rhythmic Chops"),
                                ] {
                                    if ui.selectable_label(cur_bank == b, lbl).clicked() {
                                        setter.begin_set_parameter(&params.vol_bank);
                                        setter.set_parameter(&params.vol_bank, b);
                                        setter.end_set_parameter(&params.vol_bank);
                                        shared_curves.load_vol_bank(b.index());
                                    }
                                }
                            });
                    });
                });

                ui.label(
                    egui::RichText::new(format!(
                        "ACTIVE {:02} · {}",
                        active_slot + 1,
                        shared_curves.vol_slot_name(active_slot)
                    ))
                    .font(FontId::new(10.5, FontFamily::Monospace))
                    .strong()
                    .color(GOLD_BRIGHT),
                );
                ui.add_space(6.0);

                for row in 0..6 {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        for col in 0..6 {
                            let idx = row * 6 + col;
                            let name = shared_curves.vol_slot_name(idx);
                            if draw_sanwa_button(ui, idx + 1, idx == active_slot, GOLD_DBZ, name) {
                                setter.begin_set_parameter(&params.vol_slot);
                                setter.set_parameter(&params.vol_slot, idx as i32);
                                setter.end_set_parameter(&params.vol_slot);
                                ui_state.edit_target_is_time = false;
                            }
                        }
                    });
                    if row < 5 {
                        ui.add_space(5.0);
                    }
                }
            });
        });
}

/// Tactile Sanwa Arcade Button / MPC Pad widget with glowing LED ring.
fn draw_sanwa_button(
    ui: &mut egui::Ui,
    num: usize,
    active: bool,
    accent: Color32,
    tooltip: &str,
) -> bool {
    let size = Vec2::new(58.0, 34.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();

    let hovered = response.hovered();

    // Outer fightstick bezel
    let bezel_col = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 56)
    } else if hovered {
        Color32::from_rgb(38, 38, 54)
    } else {
        Color32::from_rgb(15, 15, 22)
    };
    p.rect_filled(rect, CornerRadius::same(8), bezel_col);

    // LED rim glow
    let rim_stroke = if active {
        Stroke::new(1.8_f32, accent)
    } else if hovered {
        Stroke::new(
            1.2_f32,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
        )
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(46, 46, 64))
    };
    p.rect_stroke(rect, CornerRadius::same(8), rim_stroke, StrokeKind::Inside);

    // Recessed Sanwa plunger cap
    let cap = rect.shrink(3.5);
    let cap_col = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34)
    } else {
        Color32::from_rgb(24, 24, 34)
    };
    p.rect_filled(cap, CornerRadius::same(5), cap_col);

    // Subtle top bevel highlight on plunger
    p.line_segment(
        [
            Pos2::new(cap.min.x + 4.0, cap.min.y + 1.0),
            Pos2::new(cap.max.x - 4.0, cap.min.y + 1.0),
        ],
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, if active { 55 } else { 18 }),
        ),
    );

    let num_col = if active {
        Color32::WHITE
    } else if hovered {
        TEXT_BRIGHT
    } else {
        TEXT_MUTED
    };
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("{:02}", num),
        FontId::new(11.0, FontFamily::Monospace),
        num_col,
    );

    let clicked = response.clicked();
    response.on_hover_text(format!("{:02} · {}", num, tooltip));
    clicked
}
