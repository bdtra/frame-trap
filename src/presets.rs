//! Curated Original Preset Banks for Frame Trap (Detra Audio)
//!
//! 4 Time Banks x 36 Slots = 144 Time presets
//! 3 Volume Banks x 36 Slots = 108 Volume/Gate presets
//! 100% original names & mathematically crafted curves.

use crate::curve::{Breakpoint, Curve, CurveMode};

pub const NUM_SLOTS: usize = 36;
pub const NUM_TIME_BANKS: usize = 4;
pub const NUM_VOL_BANKS: usize = 3;

#[derive(Clone, Debug)]
pub struct PresetSlot {
    pub name: &'static str,
    pub curve: Curve,
}

#[derive(Clone, Debug)]
pub struct PresetBank {
    pub name: &'static str,
    pub slots: Vec<PresetSlot>,
}

// ============================================================================
// Curve Builder Helpers
// ============================================================================

fn lin(x: f32, y: f32) -> Breakpoint {
    Breakpoint::new(x, y, CurveMode::Linear)
}

fn hold(x: f32, y: f32) -> Breakpoint {
    Breakpoint::new(x, y, CurveMode::Hold)
}

fn smooth(x: f32, y: f32) -> Breakpoint {
    Breakpoint::new(x, y, CurveMode::Smooth)
}

fn tens(x: f32, y: f32, k: f32) -> Breakpoint {
    Breakpoint::new(x, y, CurveMode::Tension(k))
}

/// Constant speed playback over the full loop: speed = 1 + dy/dx, so y(1) = 1 - (1 - speed) = speed.
fn constant_speed(speed: f32) -> Curve {
    let end_y = speed.clamp(0.0, 1.0);
    Curve::new(vec![lin(0.0, 1.0), lin(1.0, end_y)])
}

/// Repeat a slice of length `slice_len` starting at `start_x` for `count` repetitions.
fn stutter_repeat(start_x: f32, slice_len: f32, count: usize) -> Curve {
    let mut pts = Vec::new();
    if start_x > 0.0001 {
        pts.push(lin(0.0, 1.0));
        pts.push(lin(start_x, 1.0));
    }
    for i in 0..count {
        let x = (start_x + i as f32 * slice_len).min(1.0);
        let y = (1.0 - i as f32 * slice_len).max(0.0);
        pts.push(hold(x, y));
    }
    let end_x = (start_x + count as f32 * slice_len).min(1.0);
    if end_x < 0.9999 {
        pts.push(lin(end_x, 1.0));
        pts.push(lin(1.0, 1.0));
    } else {
        let last_y = pts.last().map(|p| p.y).unwrap_or(1.0);
        pts.push(lin(1.0, last_y));
    }
    Curve::new(pts)
}

/// Reverse segment over `[start_x, end_x]` (slope -2.0).
fn reverse_segments(segs: &[(f32, f32)]) -> Curve {
    let mut pts = Vec::new();
    let mut cursor = 0.0f32;
    for &(s, e) in segs {
        if s > cursor + 1e-4 {
            pts.push(lin(cursor, 1.0));
            pts.push(lin(s, 1.0));
        }
        let dur = (e - s).max(0.001);
        let drop = (dur * 2.0).min(1.0);
        pts.push(lin(s, 1.0));
        pts.push(lin(e, (1.0 - drop).max(0.0)));
        cursor = e;
    }
    if cursor < 0.9999 {
        pts.push(lin(cursor, 1.0));
        pts.push(lin(1.0, 1.0));
    }
    Curve::new(pts)
}

/// Tape brake over `[start_x, end_x]` with smooth concave deceleration.
fn tape_brake(start_x: f32, end_x: f32, depth: f32, tension: f32) -> Curve {
    let mut pts = Vec::new();
    if start_x > 1e-4 {
        pts.push(lin(0.0, 1.0));
        pts.push(lin(start_x, 1.0));
    }
    let end_y = (1.0 - depth).clamp(0.0, 1.0);
    pts.push(tens(start_x, 1.0, tension));
    pts.push(lin(end_x, end_y));
    if end_x < 0.9999 {
        pts.push(lin(end_x + 0.001, 1.0));
        pts.push(lin(1.0, 1.0));
    }
    Curve::new(pts)
}

/// Scratch sawtooth pattern: alternating fast forward & reverse teeth.
fn scratch_teeth(start_x: f32, end_x: f32, teeth: usize, depth: f32) -> Curve {
    let mut pts = Vec::new();
    if start_x > 1e-4 {
        pts.push(lin(0.0, 1.0));
        pts.push(lin(start_x, 1.0));
    }
    let total = (end_x - start_x).max(0.01);
    let tooth_w = total / teeth.max(1) as f32;
    for i in 0..teeth {
        let x0 = start_x + i as f32 * tooth_w;
        let xm = x0 + tooth_w * 0.45;
        let x1 = (x0 + tooth_w).min(end_x);
        pts.push(lin(x0, 1.0));
        pts.push(lin(xm, (1.0 - depth).clamp(0.0, 1.0)));
        pts.push(lin(x1, 1.0));
    }
    if end_x < 0.9999 {
        pts.push(lin(1.0, 1.0));
    }
    Curve::new(pts)
}

/// Sidechain pump curve with `pulses` per loop.
fn sidechain_pump(pulses: usize, depth: f32, tension: f32, hold_frac: f32) -> Curve {
    let mut pts = Vec::new();
    let w = 1.0 / pulses.max(1) as f32;
    let floor_y = (1.0 - depth).clamp(0.0, 1.0);
    for i in 0..pulses {
        let x0 = i as f32 * w;
        let xh = x0 + w * hold_frac.clamp(0.0, 0.4);
        let x1 = ((i + 1) as f32 * w - 0.004).max(xh + 0.002).min(1.0);
        if hold_frac > 0.01 {
            pts.push(hold(x0, floor_y));
            pts.push(tens(xh, floor_y, tension));
        } else {
            pts.push(tens(x0, floor_y, tension));
        }
        pts.push(lin(x1, 1.0));
    }
    pts.push(lin(1.0, floor_y));
    Curve::new(pts)
}

/// Step-sequencer gate from a slice of step levels in `0.0..=1.0`.
fn step_gate(steps: &[f32], duty: f32) -> Curve {
    let n = steps.len().max(1);
    let w = 1.0 / n as f32;
    let duty = duty.clamp(0.15, 0.98);
    let mut pts = Vec::with_capacity(n * 3 + 2);
    for (i, &lvl) in steps.iter().enumerate() {
        let x0 = i as f32 * w;
        let x_on_end = x0 + w * duty;
        let x1 = ((i + 1) as f32 * w - 0.001).max(x_on_end);
        let l = lvl.clamp(0.0, 1.0);
        if l > 0.001 {
            pts.push(hold(x0, l));
            if duty < 0.95 {
                pts.push(hold(x_on_end.min(1.0), 0.0));
            } else {
                pts.push(lin(x1.min(1.0), l));
            }
        } else {
            pts.push(hold(x0, 0.0));
        }
    }
    let last_y = pts.last().map(|p| p.y).unwrap_or(0.0);
    pts.push(lin(1.0, last_y));
    Curve::new(pts)
}

/// Sine-like smooth tremolo with `cycles` per loop.
fn smooth_tremolo(cycles: usize, depth: f32) -> Curve {
    let mut pts = Vec::new();
    let half_w = 0.5 / cycles.max(1) as f32;
    let lo = (1.0 - depth).clamp(0.0, 1.0);
    for i in 0..cycles {
        let x0 = i as f32 * 2.0 * half_w;
        let xm = x0 + half_w;
        pts.push(smooth(x0, 1.0));
        pts.push(smooth(xm, lo));
    }
    pts.push(lin(1.0, 1.0));
    Curve::new(pts)
}

// ============================================================================
// 4 TIME BANKS (36 SLOTS EACH = 144 ORIGINAL PRESETS)
// ============================================================================

fn build_time_bank_essentials() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Neutral (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Half-Frame (1/2x)",
            curve: constant_speed(0.5),
        },
        PresetSlot {
            name: "Hitstop 1/3x",
            curve: constant_speed(1.0 / 3.0),
        },
        PresetSlot {
            name: "Abyss Crawl 1/4x",
            curve: constant_speed(0.25),
        },
        PresetSlot {
            name: "Two-Thirds Drift",
            curve: constant_speed(2.0 / 3.0),
        },
        PresetSlot {
            name: "First-Half Drag",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 0.75),
                lin(0.502, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Back-Half Drag",
            curve: Curve::new(vec![lin(0.0, 1.0), lin(0.5, 1.0), lin(1.0, 0.75)]),
        },
        PresetSlot {
            name: "Super Cancel Rev",
            curve: reverse_segments(&[(0.0, 0.5), (0.5, 1.0)]),
        },
        PresetSlot {
            name: "Beat Mirror Rev",
            curve: reverse_segments(&[(0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.0)]),
        },
        PresetSlot {
            name: "Crossup Reverse",
            curve: reverse_segments(&[(0.25, 0.5), (0.75, 1.0)]),
        },
        PresetSlot {
            name: "Tape Brake KO",
            curve: tape_brake(0.0, 1.0, 0.88, -0.68),
        },
        PresetSlot {
            name: "Sudden Brake",
            curve: tape_brake(0.75, 1.0, 0.25, -0.62),
        },
        PresetSlot {
            name: "Half-Bar Brake",
            curve: tape_brake(0.5, 1.0, 0.48, -0.65),
        },
        PresetSlot {
            name: "Deck Spool Up",
            curve: Curve::new(vec![tens(0.0, 1.0, 0.72), lin(0.5, 0.72), lin(1.0, 0.72)]),
        },
        PresetSlot {
            name: "Twin Spool",
            curve: Curve::new(vec![
                tens(0.0, 1.0, -0.65),
                lin(0.498, 0.55),
                tens(0.5, 1.0, -0.65),
                lin(1.0, 0.55),
            ]),
        },
        PresetSlot {
            name: "Turbo Dash (2x)",
            curve: Curve::new(vec![
                lin(0.0, 0.5),
                lin(0.5, 1.0),
                lin(0.501, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Quarter Mash (1/4)",
            curve: stutter_repeat(0.0, 0.25, 4),
        },
        PresetSlot {
            name: "Eighth Mash (1/8)",
            curve: stutter_repeat(0.0, 0.125, 8),
        },
        PresetSlot {
            name: "Sanwa 16th",
            curve: stutter_repeat(0.0, 0.0625, 16),
        },
        PresetSlot {
            name: "Triplet Chain",
            curve: stutter_repeat(0.0, 1.0 / 12.0, 12),
        },
        PresetSlot {
            name: "Rushdown Ramp",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.25, 0.75),
                hold(0.375, 0.625),
                hold(0.5, 0.5),
                hold(0.5625, 0.4375),
                hold(0.625, 0.375),
                hold(0.6875, 0.3125),
                hold(0.75, 0.25),
                hold(0.78125, 0.21875),
                hold(0.8125, 0.1875),
                hold(0.84375, 0.15625),
                hold(0.875, 0.125),
                hold(0.90625, 0.09375),
                hold(0.9375, 0.0625),
                hold(0.96875, 0.03125),
                lin(1.0, 0.0),
            ]),
        },
        PresetSlot {
            name: "Cooldown Unwind",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                hold(0.125, 0.875),
                hold(0.1875, 0.8125),
                hold(0.25, 0.75),
                hold(0.375, 0.625),
                hold(0.5, 0.5),
                hold(0.75, 0.25),
                lin(1.0, 0.25),
            ]),
        },
        PresetSlot {
            name: "Beat-4 Ratchet",
            curve: stutter_repeat(0.75, 0.0625, 4),
        },
        PresetSlot {
            name: "MPC Roll",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.625, 1.0),
                hold(0.625, 1.0),
                hold(0.6875, 0.9375),
                hold(0.75, 0.875),
                hold(0.8125, 0.8125),
                hold(0.875, 0.75),
                hold(0.90625, 0.71875),
                hold(0.9375, 0.6875),
                hold(0.96875, 0.65625),
                lin(1.0, 0.625),
            ]),
        },
        PresetSlot {
            name: "Offbeat Feint",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.875),
                hold(0.25, 1.0),
                hold(0.375, 0.875),
                hold(0.5, 1.0),
                hold(0.625, 0.875),
                hold(0.75, 1.0),
                hold(0.875, 0.875),
                lin(1.0, 0.875),
            ]),
        },
        PresetSlot {
            name: "Hitstun Freeze",
            curve: Curve::new(vec![lin(0.0, 1.0), lin(1.0, 0.0)]),
        },
        PresetSlot {
            name: "Blockstun Chop",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 1.0),
                lin(0.25, 0.875),
                lin(0.252, 1.0),
                lin(0.375, 1.0),
                lin(0.5, 0.875),
                lin(0.502, 1.0),
                lin(0.625, 1.0),
                lin(0.75, 0.875),
                lin(0.752, 1.0),
                lin(0.875, 1.0),
                lin(1.0, 0.875),
            ]),
        },
        PresetSlot {
            name: "Staircase Drop",
            curve: stutter_repeat(0.0, 0.125, 8),
        },
        PresetSlot {
            name: "Half-Rev Mixup",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.75, 0.625),
                lin(0.752, 1.0),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Boom Bap Swing",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.125, 0.96),
                smooth(0.25, 1.0),
                smooth(0.375, 0.96),
                smooth(0.5, 1.0),
                smooth(0.625, 0.96),
                smooth(0.75, 1.0),
                smooth(0.875, 0.96),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Double-Back Loop",
            curve: Curve::new(vec![hold(0.0, 1.0), hold(0.5, 0.5), lin(1.0, 0.5)]),
        },
        PresetSlot {
            name: "Side-Switch Swap",
            curve: Curve::new(vec![
                hold(0.0, 0.75),
                hold(0.25, 1.0),
                hold(0.5, 0.75),
                hold(0.75, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Dotted Bounce",
            curve: stutter_repeat(0.0, 0.1875, 5),
        },
        PresetSlot {
            name: "CRT Dip",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.06, 0.92),
                smooth(0.14, 1.0),
                smooth(0.25, 1.0),
                smooth(0.31, 0.92),
                smooth(0.39, 1.0),
                smooth(0.50, 1.0),
                smooth(0.56, 0.92),
                smooth(0.64, 1.0),
                smooth(0.75, 1.0),
                smooth(0.81, 0.92),
                smooth(0.89, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Vinyl Flick",
            curve: reverse_segments(&[(0.875, 1.0)]),
        },
        PresetSlot {
            name: "Time-Over Flip",
            curve: Curve::new(vec![
                tens(0.0, 1.0, -0.55),
                lin(0.5, 0.65),
                lin(0.502, 1.0),
                lin(1.0, 0.0),
            ]),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "CH-03 Essentials",
        slots,
    }
}

fn build_time_bank_combo() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Neutral (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Sanwa Mash",
            curve: stutter_repeat(0.0, 0.0625, 8),
        },
        PresetSlot {
            name: "3-Hit Confirm",
            curve: stutter_repeat(0.0, 0.0625, 3),
        },
        PresetSlot {
            name: "6-Hit Link",
            curve: stutter_repeat(0.25, 0.0625, 6),
        },
        PresetSlot {
            name: "Plink 32nd",
            curve: stutter_repeat(0.75, 0.03125, 8),
        },
        PresetSlot {
            name: "Fuzzy Guard",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.875),
                hold(0.1875, 0.8125),
                hold(0.25, 1.0),
                hold(0.5, 0.75),
                hold(0.625, 0.625),
                hold(0.75, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Roman Cancel",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 1.0),
                lin(0.501, 0.75),
                lin(0.75, 0.625),
                lin(0.752, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Vortex 16th",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                hold(0.125, 1.0),
                hold(0.1875, 0.875),
                hold(0.25, 1.0),
                hold(0.5, 0.75),
                hold(0.5625, 0.6875),
                hold(0.625, 1.0),
                hold(0.75, 0.875),
                hold(0.875, 0.75),
                lin(1.0, 0.75),
            ]),
        },
        PresetSlot {
            name: "Okizeme Loop",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.25, 0.75),
                hold(0.5, 0.5),
                hold(0.75, 0.75),
                lin(1.0, 0.75),
            ]),
        },
        PresetSlot {
            name: "Reset Stutter",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.375, 1.0),
                hold(0.375, 0.875),
                hold(0.4375, 0.8125),
                hold(0.5, 1.0),
                lin(0.875, 1.0),
                hold(0.875, 0.875),
                hold(0.9375, 0.8125),
                lin(1.0, 0.8125),
            ]),
        },
        PresetSlot {
            name: "Euclidean 5/16",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.1875, 0.8125),
                hold(0.375, 0.625),
                hold(0.5625, 0.4375),
                hold(0.75, 0.25),
                lin(1.0, 0.25),
            ]),
        },
        PresetSlot {
            name: "Tresillo Chop",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.1875, 0.8125),
                hold(0.375, 1.0),
                hold(0.5, 0.875),
                hold(0.6875, 0.6875),
                hold(0.875, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Glitch Cascade",
            curve: stutter_repeat(0.5, 0.03125, 16),
        },
        PresetSlot {
            name: "Micro-Parry",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.03125, 0.96875),
                hold(0.0625, 1.0),
                hold(0.25, 1.0),
                hold(0.28125, 0.96875),
                hold(0.3125, 1.0),
                hold(0.5, 1.0),
                hold(0.53125, 0.96875),
                hold(0.5625, 1.0),
                hold(0.75, 1.0),
                hold(0.78125, 0.96875),
                hold(0.8125, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Counter-Hit Roll",
            curve: stutter_repeat(0.5, 0.0625, 8),
        },
        PresetSlot {
            name: "Infinite Loop",
            curve: stutter_repeat(0.0, 0.0625, 16),
        },
        PresetSlot {
            name: "Corner Carry",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.875),
                hold(0.25, 0.75),
                hold(0.375, 0.625),
                lin(0.5, 1.0),
                lin(0.75, 0.875),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Juggle Bounce",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.875),
                hold(0.25, 1.0),
                hold(0.375, 0.75),
                hold(0.5, 0.875),
                hold(0.625, 0.625),
                hold(0.75, 1.0),
                hold(0.875, 0.5),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Buffer Skip",
            curve: Curve::new(vec![
                hold(0.0, 0.875),
                hold(0.25, 0.625),
                hold(0.5, 0.875),
                hold(0.75, 0.375),
                lin(1.0, 0.375),
            ]),
        },
        PresetSlot {
            name: "Cancel Window",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.875),
                hold(0.25, 1.0),
                hold(0.3125, 0.9375),
                lin(0.375, 1.0),
                lin(0.75, 0.875),
                hold(0.75, 1.0),
                hold(0.8125, 0.9375),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Frame Data 1/8T",
            curve: stutter_repeat(0.0, 1.0 / 12.0, 6),
        },
        PresetSlot {
            name: "Double-Tap",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                hold(0.125, 1.0),
                hold(0.5, 1.0),
                hold(0.5625, 0.9375),
                hold(0.625, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Triple-Tap",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                hold(0.125, 0.875),
                hold(0.1875, 1.0),
                hold(0.5, 1.0),
                hold(0.5625, 0.9375),
                hold(0.625, 0.875),
                hold(0.6875, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Buzzsaw 32nd",
            curve: stutter_repeat(0.0, 0.03125, 32),
        },
        PresetSlot {
            name: "Syncopated Trap",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.1875, 0.8125),
                hold(0.25, 1.0),
                hold(0.4375, 0.8125),
                hold(0.5, 1.0),
                hold(0.6875, 0.8125),
                hold(0.75, 0.75),
                hold(0.875, 0.625),
                lin(1.0, 0.625),
            ]),
        },
        PresetSlot {
            name: "Polyrhythm 3/4",
            curve: stutter_repeat(0.0, 1.0 / 6.0, 6),
        },
        PresetSlot {
            name: "Off-Grid Flicker",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.11, 0.89),
                hold(0.22, 1.0),
                hold(0.39, 0.82),
                hold(0.52, 1.0),
                hold(0.67, 0.78),
                hold(0.83, 0.64),
                lin(1.0, 0.64),
            ]),
        },
        PresetSlot {
            name: "Stutter Stairs",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                hold(0.125, 0.875),
                hold(0.25, 0.75),
                hold(0.3125, 0.6875),
                hold(0.375, 0.625),
                hold(0.5, 0.5),
                hold(0.5625, 0.4375),
                hold(0.625, 0.375),
                hold(0.75, 0.25),
                lin(1.0, 0.25),
            ]),
        },
        PresetSlot {
            name: "Reverse Juggle",
            curve: reverse_segments(&[(0.125, 0.25), (0.375, 0.5), (0.625, 0.75), (0.875, 1.0)]),
        },
        PresetSlot {
            name: "Half-Stutter",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.875),
                hold(0.25, 1.0),
                hold(0.3125, 0.9375),
                hold(0.375, 0.875),
                hold(0.4375, 0.8125),
                lin(0.5, 1.0),
                lin(0.75, 0.875),
                hold(0.75, 1.0),
                hold(0.8125, 0.9375),
                hold(0.875, 0.875),
                hold(0.9375, 0.8125),
                lin(1.0, 0.8125),
            ]),
        },
        PresetSlot {
            name: "Drop-In Mash",
            curve: stutter_repeat(0.25, 0.0625, 4),
        },
        PresetSlot {
            name: "Phantom Hit",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.24, 1.0),
                hold(0.25, 0.75),
                hold(0.375, 1.0),
                lin(0.74, 1.0),
                hold(0.75, 0.5),
                hold(0.875, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Chip Damage",
            curve: stutter_repeat(0.875, 0.03125, 4),
        },
        PresetSlot {
            name: "Guard Crush",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.875),
                hold(0.25, 0.75),
                tens(0.5, 1.0, -0.7),
                lin(1.0, 0.4),
            ]),
        },
        PresetSlot {
            name: "Hyper Combos",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.9375),
                lin(0.125, 1.0),
                lin(0.25, 0.75),
                hold(0.25, 1.0),
                hold(0.3125, 0.9375),
                lin(0.375, 1.0),
                lin(0.5, 0.75),
                hold(0.5, 1.0),
                hold(0.5625, 0.9375),
                hold(0.625, 0.875),
                hold(0.6875, 0.8125),
                lin(0.75, 1.0),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Pixel Shatter",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.875),
                hold(0.125, 0.9375),
                hold(0.1875, 0.75),
                hold(0.25, 0.875),
                hold(0.3125, 0.625),
                hold(0.375, 0.8125),
                hold(0.4375, 0.5),
                hold(0.5, 0.75),
                hold(0.5625, 0.375),
                hold(0.625, 0.625),
                hold(0.6875, 0.25),
                hold(0.75, 0.5),
                hold(0.8125, 0.125),
                hold(0.875, 0.375),
                hold(0.9375, 0.0625),
                lin(1.0, 0.0),
            ]),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "Combo & Glitch",
        slots,
    }
}

fn build_time_bank_turntable() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Neutral (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Baby Scratch",
            curve: scratch_teeth(0.0, 1.0, 4, 0.22),
        },
        PresetSlot {
            name: "Quarter-Circle Scratch",
            curve: scratch_teeth(0.0, 0.5, 4, 0.28),
        },
        PresetSlot {
            name: "Chirp Scratch",
            curve: scratch_teeth(0.0, 1.0, 8, 0.14),
        },
        PresetSlot {
            name: "Crab Scratch",
            curve: scratch_teeth(0.5, 1.0, 8, 0.12),
        },
        PresetSlot {
            name: "Transform Cut",
            curve: scratch_teeth(0.0, 1.0, 12, 0.10),
        },
        PresetSlot {
            name: "Spinback Guard",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.75, 1.0),
                tens(0.75, 1.0, 0.65),
                lin(1.0, 0.05),
            ]),
        },
        PresetSlot {
            name: "Wax Rewind",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 1.0),
                tens(0.5, 1.0, 0.5),
                lin(1.0, 0.0),
            ]),
        },
        PresetSlot {
            name: "Motor-Off Stop",
            curve: tape_brake(0.0, 1.0, 0.96, -0.78),
        },
        PresetSlot {
            name: "Slipmat Drag",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.35, 0.82),
                smooth(0.65, 0.88),
                smooth(1.0, 0.72),
            ]),
        },
        PresetSlot {
            name: "Needle Drop",
            curve: Curve::new(vec![tens(0.0, 1.0, 0.8), lin(0.18, 0.88), lin(1.0, 0.88)]),
        },
        PresetSlot {
            name: "Crate Warble",
            curve: Curve::new(vec![
                smooth(0.0, 0.96),
                smooth(0.16, 0.99),
                smooth(0.33, 0.94),
                smooth(0.50, 0.98),
                smooth(0.66, 0.93),
                smooth(0.83, 0.99),
                lin(1.0, 0.96),
            ]),
        },
        PresetSlot {
            name: "SP-404 Brake",
            curve: tape_brake(0.625, 1.0, 0.36, -0.70),
        },
        PresetSlot {
            name: "City Pop Bend",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.25, 0.94),
                smooth(0.5, 1.0),
                smooth(0.75, 0.94),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Cassette Chew",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.125, 0.88),
                smooth(0.25, 0.96),
                smooth(0.375, 0.82),
                smooth(0.5, 0.92),
                smooth(0.625, 0.78),
                smooth(0.75, 0.90),
                smooth(0.875, 0.74),
                lin(1.0, 0.85),
            ]),
        },
        PresetSlot {
            name: "Octave Up Pitch",
            curve: Curve::new(vec![
                lin(0.0, 0.75),
                lin(0.25, 1.0),
                lin(0.251, 0.75),
                lin(0.5, 1.0),
                lin(0.501, 0.75),
                lin(0.75, 1.0),
                lin(0.751, 0.75),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Fifth Up Pitch",
            curve: Curve::new(vec![
                lin(0.0, 0.875),
                lin(0.25, 1.0),
                lin(0.251, 0.875),
                lin(0.5, 1.0),
                lin(0.501, 0.875),
                lin(0.75, 1.0),
                lin(0.751, 0.875),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Octave Down Drag",
            curve: constant_speed(0.5),
        },
        PresetSlot {
            name: "Backspin Whip",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.82, 1.0),
                tens(0.82, 1.0, 0.75),
                lin(1.0, 0.0),
            ]),
        },
        PresetSlot {
            name: "Double-Chirp",
            curve: scratch_teeth(0.25, 0.5, 4, 0.16),
        },
        PresetSlot {
            name: "Flare Scratch",
            curve: scratch_teeth(0.0, 1.0, 6, 0.20),
        },
        PresetSlot {
            name: "Orbit Scratch",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.125, 0.75),
                smooth(0.25, 1.0),
                smooth(0.375, 0.70),
                smooth(0.5, 1.0),
                smooth(0.625, 0.75),
                smooth(0.75, 1.0),
                smooth(0.875, 0.65),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Tears Scratch",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 0.80),
                lin(0.1875, 0.80),
                lin(0.3125, 0.60),
                lin(0.5, 1.0),
                lin(0.625, 0.80),
                lin(0.6875, 0.80),
                lin(0.8125, 0.60),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Stab & Pull",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.08, 1.0),
                lin(0.16, 0.82),
                lin(0.25, 1.0),
                lin(0.5, 1.0),
                lin(0.58, 1.0),
                lin(0.66, 0.82),
                lin(0.75, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Vinyl Flutter",
            curve: Curve::new(vec![
                smooth(0.0, 0.98),
                smooth(0.0625, 1.0),
                smooth(0.125, 0.97),
                smooth(0.1875, 1.0),
                smooth(0.25, 0.97),
                smooth(0.375, 1.0),
                smooth(0.5, 0.97),
                smooth(0.625, 1.0),
                smooth(0.75, 0.97),
                smooth(0.875, 1.0),
                lin(1.0, 0.98),
            ]),
        },
        PresetSlot {
            name: "Pitch Dive",
            curve: Curve::new(vec![tens(0.0, 1.0, -0.45), lin(1.0, 0.25)]),
        },
        PresetSlot {
            name: "Pitch Climb",
            curve: Curve::new(vec![tens(0.0, 0.45, 0.45), lin(1.0, 1.0)]),
        },
        PresetSlot {
            name: "VHS Tracking",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.22, 0.95),
                smooth(0.25, 0.84),
                smooth(0.28, 0.98),
                smooth(0.72, 0.96),
                smooth(0.75, 0.82),
                smooth(0.78, 0.99),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "CRT Roll",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.125, 0.90),
                smooth(0.25, 0.96),
                smooth(0.375, 0.85),
                smooth(0.5, 0.94),
                smooth(0.625, 0.80),
                smooth(0.75, 0.92),
                smooth(0.875, 0.76),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Belt-Drive Sag",
            curve: Curve::new(vec![smooth(0.0, 1.0), smooth(0.5, 0.78), lin(1.0, 1.0)]),
        },
        PresetSlot {
            name: "Dub Siren Sweep",
            curve: Curve::new(vec![
                smooth(0.0, 0.85),
                smooth(0.25, 1.0),
                smooth(0.5, 0.70),
                smooth(0.75, 1.0),
                lin(1.0, 0.85),
            ]),
        },
        PresetSlot {
            name: "Tape Splice",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.48, 1.0),
                lin(0.50, 0.80),
                lin(0.52, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Turntable Stutter",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 0.88),
                lin(0.126, 1.0),
                lin(0.25, 0.88),
                lin(0.251, 1.0),
                lin(0.5, 0.75),
                lin(0.75, 1.0),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Dusty Loop",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.25, 0.92),
                hold(0.5, 0.5),
                smooth(0.75, 0.44),
                lin(1.0, 0.48),
            ]),
        },
        PresetSlot {
            name: "Breakbeat Backspin",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 1.0),
                lin(0.625, 0.75),
                lin(0.75, 1.0),
                tens(0.75, 1.0, 0.6),
                lin(1.0, 0.15),
            ]),
        },
        PresetSlot {
            name: "Power-Off Drain",
            curve: tape_brake(0.25, 1.0, 0.75, -0.75),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "Turntable & Crate",
        slots,
    }
}

fn build_time_bank_boss() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Neutral (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Boss Phase Warp",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 0.75),
                tens(0.5, 0.75, -0.6),
                lin(0.875, 0.35),
                lin(0.876, 1.0),
                lin(1.0, 0.75),
            ]),
        },
        PresetSlot {
            name: "Hyper Armor Drag",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.83),
                lin(0.5, 0.66),
                lin(0.75, 0.5),
                lin(1.0, 0.33),
            ]),
        },
        PresetSlot {
            name: "Kamehameha Brake",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 1.0),
                tens(0.25, 1.0, -0.72),
                lin(0.875, 0.25),
                lin(0.876, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Instant Transmission",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.25, 0.25),
                hold(0.375, 1.0),
                hold(0.75, 0.5),
                hold(0.875, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Spirit Bomb Swell",
            curve: Curve::new(vec![
                tens(0.0, 1.0, -0.5),
                lin(0.75, 0.45),
                lin(0.752, 0.75),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "DOOM Villain Flip",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.875),
                lin(0.251, 1.0),
                lin(0.5, 0.5),
                hold(0.5, 0.75),
                hold(0.75, 0.5),
                lin(1.0, 0.25),
            ]),
        },
        PresetSlot {
            name: "Metal Fingers Chop",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.1875, 0.8125),
                lin(0.375, 0.8125),
                lin(0.5, 0.5625),
                hold(0.5, 1.0),
                hold(0.6875, 0.8125),
                lin(0.875, 0.8125),
                lin(1.0, 0.5625),
            ]),
        },
        PresetSlot {
            name: "Channel 3 Static",
            curve: scratch_teeth(0.0, 1.0, 16, 0.08),
        },
        PresetSlot {
            name: "Prism Fracture",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 0.75),
                lin(0.126, 0.875),
                lin(0.25, 1.0),
                lin(0.251, 1.0),
                lin(0.375, 0.75),
                lin(0.376, 0.875),
                lin(0.5, 1.0),
                lin(0.501, 1.0),
                lin(0.75, 0.5),
                lin(0.751, 0.75),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Ruby Shatter",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.5),
                hold(0.25, 0.875),
                hold(0.375, 0.375),
                hold(0.5, 0.75),
                hold(0.625, 0.25),
                hold(0.75, 0.625),
                hold(0.875, 0.125),
                lin(1.0, 0.125),
            ]),
        },
        PresetSlot {
            name: "Gravity Well",
            curve: Curve::new(vec![tens(0.0, 1.0, -0.8), lin(1.0, 0.15)]),
        },
        PresetSlot {
            name: "Sub-Zero Freeze",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 1.0),
                lin(0.625, 0.5),
                lin(0.626, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Hyperbolic Time",
            curve: constant_speed(0.25),
        },
        PresetSlot {
            name: "Final Round Slow",
            curve: Curve::new(vec![smooth(0.0, 1.0), smooth(0.5, 0.75), smooth(1.0, 0.25)]),
        },
        PresetSlot {
            name: "KO Replay",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.25, 0.75),
                hold(0.5, 0.5),
                lin(0.5, 0.5),
                lin(1.0, 0.25),
            ]),
        },
        PresetSlot {
            name: "Parry Counter",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.75),
                lin(0.251, 0.5),
                lin(0.5, 1.0),
                lin(0.501, 1.0),
                lin(0.75, 0.75),
                lin(0.751, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Riser Ratchet",
            curve: stutter_repeat(0.0, 0.0625, 12),
        },
        PresetSlot {
            name: "Impact Rewind",
            curve: reverse_segments(&[(0.0, 0.25), (0.5, 0.75)]),
        },
        PresetSlot {
            name: "Abyssal Reverse",
            curve: reverse_segments(&[(0.0, 0.5)]),
        },
        PresetSlot {
            name: "Dimension Hop",
            curve: Curve::new(vec![
                hold(0.0, 0.5),
                hold(0.25, 1.0),
                hold(0.5, 0.25),
                hold(0.75, 0.75),
                lin(1.0, 0.75),
            ]),
        },
        PresetSlot {
            name: "Overdrive 2x",
            curve: Curve::new(vec![
                lin(0.0, 0.5),
                lin(0.5, 1.0),
                lin(0.501, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Slow-Mo Finish",
            curve: Curve::new(vec![lin(0.0, 1.0), lin(0.5, 1.0), lin(1.0, 0.625)]),
        },
        PresetSlot {
            name: "Glitch Matrix",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.0625, 0.75),
                hold(0.125, 0.9375),
                hold(0.1875, 0.5),
                hold(0.25, 1.0),
                lin(0.5, 0.5),
                hold(0.5, 0.875),
                hold(0.625, 0.625),
                lin(0.75, 1.0),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Time-Stop World",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 1.0),
                lin(0.75, 0.5),
                lin(0.752, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Arcade Glitch",
            curve: stutter_repeat(0.375, 0.03125, 10),
        },
        PresetSlot {
            name: "Boss Intro Drag",
            curve: Curve::new(vec![tens(0.0, 1.0, -0.4), lin(0.75, 0.45), lin(1.0, 0.45)]),
        },
        PresetSlot {
            name: "Phase-2 Stutter",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.5, 0.75),
                hold(0.5, 1.0),
                hold(0.5625, 0.9375),
                hold(0.625, 0.875),
                hold(0.6875, 0.8125),
                hold(0.75, 0.75),
                hold(0.8125, 0.6875),
                hold(0.875, 0.625),
                hold(0.9375, 0.5625),
                lin(1.0, 0.5),
            ]),
        },
        PresetSlot {
            name: "Chaos Pendulum",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.25, 0.5),
                smooth(0.5, 1.0),
                smooth(0.75, 0.25),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Vortex Collapse",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.25, 0.875),
                lin(0.5, 0.625),
                lin(0.75, 0.25),
                lin(1.0, 0.0),
            ]),
        },
        PresetSlot {
            name: "Mirage Echo",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.75),
                hold(0.25, 0.875),
                hold(0.375, 0.625),
                hold(0.5, 0.75),
                hold(0.625, 0.5),
                hold(0.75, 0.625),
                hold(0.875, 0.375),
                lin(1.0, 0.375),
            ]),
        },
        PresetSlot {
            name: "Laser Sweep",
            curve: Curve::new(vec![
                tens(0.0, 0.3, 0.65),
                lin(0.5, 1.0),
                tens(0.5, 1.0, -0.65),
                lin(1.0, 0.3),
            ]),
        },
        PresetSlot {
            name: "Frame Skip",
            curve: Curve::new(vec![
                hold(0.0, 1.0),
                hold(0.125, 0.75),
                hold(0.25, 0.5),
                hold(0.375, 1.0),
                hold(0.5, 0.75),
                hold(0.625, 0.5),
                hold(0.75, 1.0),
                hold(0.875, 0.75),
                lin(1.0, 0.75),
            ]),
        },
        PresetSlot {
            name: "Desync Warp",
            curve: Curve::new(vec![
                smooth(0.0, 1.0),
                smooth(0.3, 0.65),
                smooth(0.6, 0.92),
                smooth(0.85, 0.40),
                lin(1.0, 0.85),
            ]),
        },
        PresetSlot {
            name: "Turbo Reverse",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.33, 0.0),
                lin(0.332, 1.0),
                lin(0.66, 0.0),
                lin(0.662, 1.0),
                lin(1.0, 0.0),
            ]),
        },
        PresetSlot {
            name: "Cataclysm Brake",
            curve: tape_brake(0.0, 1.0, 0.99, -0.82),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "Boss Phase & Chaos",
        slots,
    }
}

// ============================================================================
// 3 VOLUME / GATE BANKS (36 SLOTS EACH = 108 ORIGINAL PRESETS)
// ============================================================================

fn build_vol_bank_sidechain() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Open (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Boom Bap Duck",
            curve: sidechain_pump(4, 0.82, 0.45, 0.06),
        },
        PresetSlot {
            name: "City Pop Pump",
            curve: sidechain_pump(4, 0.68, 0.30, 0.04),
        },
        PresetSlot {
            name: "4-Floor Tight",
            curve: sidechain_pump(4, 0.95, 0.65, 0.04),
        },
        PresetSlot {
            name: "4-Floor Deep",
            curve: sidechain_pump(4, 1.0, 0.25, 0.14),
        },
        PresetSlot {
            name: "4-Floor Gentle",
            curve: sidechain_pump(4, 0.45, 0.35, 0.02),
        },
        PresetSlot {
            name: "Punchy Kick Duck",
            curve: sidechain_pump(4, 0.92, 0.72, 0.08),
        },
        PresetSlot {
            name: "Half-Bar Swell",
            curve: sidechain_pump(2, 0.95, -0.25, 0.05),
        },
        PresetSlot {
            name: "Eighth Pump",
            curve: sidechain_pump(8, 0.80, 0.45, 0.05),
        },
        PresetSlot {
            name: "Dotted Pump",
            curve: Curve::new(vec![
                tens(0.0, 0.1, 0.4),
                lin(0.185, 1.0),
                tens(0.1875, 0.1, 0.4),
                lin(0.372, 1.0),
                tens(0.375, 0.1, 0.4),
                lin(0.56, 1.0),
                tens(0.5625, 0.1, 0.4),
                lin(0.748, 1.0),
                tens(0.75, 0.1, 0.4),
                lin(0.995, 1.0),
                lin(1.0, 0.1),
            ]),
        },
        PresetSlot {
            name: "Offbeat Breath",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                tens(0.125, 0.15, 0.45),
                lin(0.248, 1.0),
                tens(0.375, 0.15, 0.45),
                lin(0.498, 1.0),
                tens(0.625, 0.15, 0.45),
                lin(0.748, 1.0),
                tens(0.875, 0.15, 0.45),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Ghost-Note Duck",
            curve: Curve::new(vec![
                tens(0.0, 0.15, 0.5),
                lin(0.24, 1.0),
                tens(0.375, 0.45, 0.5),
                lin(0.49, 1.0),
                tens(0.5, 0.15, 0.5),
                lin(0.74, 1.0),
                tens(0.875, 0.45, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Reverse Swell",
            curve: Curve::new(vec![tens(0.0, 0.0, -0.55), lin(0.98, 1.0), lin(1.0, 0.0)]),
        },
        PresetSlot {
            name: "Transient Snap",
            curve: Curve::new(vec![
                tens(0.0, 1.0, -0.7),
                lin(0.245, 0.12),
                tens(0.25, 1.0, -0.7),
                lin(0.495, 0.12),
                tens(0.5, 1.0, -0.7),
                lin(0.745, 0.12),
                tens(0.75, 1.0, -0.7),
                lin(1.0, 0.12),
            ]),
        },
        PresetSlot {
            name: "Fade-In Rise",
            curve: Curve::new(vec![smooth(0.0, 0.0), lin(1.0, 1.0)]),
        },
        PresetSlot {
            name: "Fade-Out Drop",
            curve: Curve::new(vec![smooth(0.0, 1.0), lin(1.0, 0.0)]),
        },
        PresetSlot {
            name: "Double-Kick Duck",
            curve: Curve::new(vec![
                tens(0.0, 0.05, 0.5),
                lin(0.12, 1.0),
                tens(0.125, 0.05, 0.5),
                lin(0.49, 1.0),
                tens(0.5, 0.05, 0.5),
                lin(0.62, 1.0),
                tens(0.625, 0.05, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Sidechain Stomp",
            curve: sidechain_pump(4, 1.0, 0.10, 0.22),
        },
        PresetSlot {
            name: "Groove Breath",
            curve: smooth_tremolo(4, 0.62),
        },
        PresetSlot {
            name: "House Pump",
            curve: sidechain_pump(4, 0.88, 0.35, 0.10),
        },
        PresetSlot {
            name: "Lo-Fi Dip",
            curve: sidechain_pump(4, 0.55, 0.20, 0.05),
        },
        PresetSlot {
            name: "808 Pocket",
            curve: sidechain_pump(2, 0.90, 0.55, 0.10),
        },
        PresetSlot {
            name: "Snare Duck",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.248, 1.0),
                tens(0.25, 0.12, 0.55),
                lin(0.498, 1.0),
                lin(0.748, 1.0),
                tens(0.75, 0.12, 0.55),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Beat-1 Punch",
            curve: Curve::new(vec![tens(0.0, 0.0, 0.6), lin(0.25, 1.0), lin(1.0, 1.0)]),
        },
        PresetSlot {
            name: "Beat-3 Accent",
            curve: Curve::new(vec![
                lin(0.0, 0.65),
                lin(0.498, 0.65),
                tens(0.5, 1.0, -0.4),
                lin(0.75, 0.65),
                lin(1.0, 0.65),
            ]),
        },
        PresetSlot {
            name: "Pumping Swell",
            curve: sidechain_pump(4, 0.95, -0.35, 0.06),
        },
        PresetSlot {
            name: "Soft Compression",
            curve: sidechain_pump(4, 0.32, 0.40, 0.02),
        },
        PresetSlot {
            name: "Hard Duck",
            curve: sidechain_pump(4, 1.0, 0.78, 0.12),
        },
        PresetSlot {
            name: "Wave Breath",
            curve: smooth_tremolo(2, 0.85),
        },
        PresetSlot {
            name: "Heartbeat Pump",
            curve: Curve::new(vec![
                tens(0.0, 0.1, 0.5),
                lin(0.18, 1.0),
                tens(0.25, 0.25, 0.5),
                lin(0.48, 1.0),
                tens(0.5, 0.1, 0.5),
                lin(0.68, 1.0),
                tens(0.75, 0.25, 0.5),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Bounce Pocket",
            curve: sidechain_pump(4, 0.75, 0.50, 0.08),
        },
        PresetSlot {
            name: "Subtle Glue",
            curve: sidechain_pump(4, 0.22, 0.45, 0.02),
        },
        PresetSlot {
            name: "Heavy Sidechain",
            curve: sidechain_pump(4, 1.0, 0.0, 0.28),
        },
        PresetSlot {
            name: "Cinema Swell",
            curve: Curve::new(vec![
                smooth(0.0, 0.05),
                smooth(0.75, 1.0),
                smooth(1.0, 0.05),
            ]),
        },
        PresetSlot {
            name: "Drop-Out Duck",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.74, 1.0),
                hold(0.75, 0.0),
                hold(0.95, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Master Breath",
            curve: smooth_tremolo(1, 0.75),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "Sidechain & Pump",
        slots,
    }
}

fn build_vol_bank_gates() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Open (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "Parry 16th Gate",
            curve: step_gate(
                &[
                    1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1.,
                ],
                0.65,
            ),
        },
        PresetSlot {
            name: "Sanwa 8th Gate",
            curve: step_gate(&[1., 0., 1., 0., 1., 0., 1., 0.], 0.60),
        },
        PresetSlot {
            name: "Quarter Strobe",
            curve: step_gate(&[1., 0., 1., 0.], 0.50),
        },
        PresetSlot {
            name: "Triplet Gate",
            curve: step_gate(&[1., 0., 1., 1., 0., 1., 1., 0., 1., 1., 0., 1.], 0.65),
        },
        PresetSlot {
            name: "Tresillo 3-3-2",
            curve: step_gate(
                &[
                    1., 0., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 0., 0., 1., 0.,
                ],
                0.75,
            ),
        },
        PresetSlot {
            name: "Euro Trance 16th",
            curve: step_gate(
                &[
                    1., 0., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1., 1.,
                ],
                0.70,
            ),
        },
        PresetSlot {
            name: "Dotted-8th Gate",
            curve: step_gate(
                &[
                    1., 1., 0., 1., 1., 0., 1., 1., 0., 1., 1., 0., 1., 1., 0., 1.,
                ],
                0.72,
            ),
        },
        PresetSlot {
            name: "Syncopated Gate",
            curve: step_gate(
                &[
                    1., 0., 0., 1., 0., 1., 1., 0., 0., 1., 0., 1., 1., 0., 1., 0.,
                ],
                0.68,
            ),
        },
        PresetSlot {
            name: "Polyrhythm 5/16",
            curve: step_gate(
                &[
                    1., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1., 0., 1., 0., 0., 1.,
                ],
                0.65,
            ),
        },
        PresetSlot {
            name: "Offbeat Strobe",
            curve: step_gate(&[0., 1., 0., 1., 0., 1., 0., 1.], 0.65),
        },
        PresetSlot {
            name: "Double-Time Gate",
            curve: step_gate(
                &[
                    1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.,
                ],
                0.45,
            ),
        },
        PresetSlot {
            name: "Half-Time Gate",
            curve: step_gate(&[1., 0., 0., 0., 1., 0., 0., 0.], 0.70),
        },
        PresetSlot {
            name: "Gated Swell",
            curve: step_gate(
                &[
                    0.2, 0.0, 0.4, 0.0, 0.6, 0.0, 0.8, 0.0, 0.9, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0,
                ],
                0.75,
            ),
        },
        PresetSlot {
            name: "Build-Up Gate",
            curve: step_gate(
                &[
                    1., 0., 0., 0., 1., 0., 1., 0., 1., 1., 0., 1., 1., 1., 1., 1.,
                ],
                0.55,
            ),
        },
        PresetSlot {
            name: "Accelerando Gate",
            curve: step_gate(
                &[
                    1., 1., 0., 0., 1., 0., 1., 0., 1., 0., 1., 0., 1., 1., 1., 1.,
                ],
                0.48,
            ),
        },
        PresetSlot {
            name: "Decelerando Gate",
            curve: step_gate(
                &[
                    1., 1., 1., 1., 1., 0., 1., 0., 1., 0., 0., 0., 1., 0., 0., 0.,
                ],
                0.52,
            ),
        },
        PresetSlot {
            name: "Breakbeat Gate",
            curve: step_gate(
                &[
                    1., 0., 0., 1., 1., 0., 1., 0., 0., 1., 1., 0., 1., 0., 0., 1.,
                ],
                0.70,
            ),
        },
        PresetSlot {
            name: "Chopper 32nd",
            curve: step_gate(&[1.; 32], 0.42),
        },
        PresetSlot {
            name: "Funky 16th",
            curve: step_gate(
                &[
                    1., 0., 0.7, 1., 0., 0.8, 1., 0., 1., 0.6, 0., 1., 0.9, 0., 1., 0.7,
                ],
                0.65,
            ),
        },
        PresetSlot {
            name: "City Pop Chops",
            curve: step_gate(
                &[
                    1., 0.5, 1., 0., 0.8, 1., 0., 0.7, 1., 0.5, 1., 0., 0.9, 0., 1., 0.8,
                ],
                0.72,
            ),
        },
        PresetSlot {
            name: "Arcade Pulse",
            curve: step_gate(&[1., 0.4, 1., 0.4, 1., 0.4, 1., 0.4], 0.60),
        },
        PresetSlot {
            name: "Laser Gate",
            curve: step_gate(
                &[
                    1., 1., 0., 1., 0., 0., 1., 1., 1., 0., 1., 0., 0., 1., 1., 0.,
                ],
                0.58,
            ),
        },
        PresetSlot {
            name: "Boss Gate",
            curve: step_gate(
                &[
                    1., 0., 1., 0., 0., 1., 0., 1., 1., 0., 0., 1., 1., 1., 0., 1.,
                ],
                0.64,
            ),
        },
        PresetSlot {
            name: "Combo Gate",
            curve: step_gate(
                &[
                    1., 1., 1., 0., 1., 1., 0., 0., 1., 1., 1., 0., 1., 0., 1., 0.,
                ],
                0.62,
            ),
        },
        PresetSlot {
            name: "Stutter Gate",
            curve: step_gate(
                &[
                    1., 1., 1., 1., 0., 0., 0., 0., 1., 1., 1., 1., 0., 0., 1., 1.,
                ],
                0.45,
            ),
        },
        PresetSlot {
            name: "Gallop Gate",
            curve: step_gate(
                &[
                    1., 0., 1., 1., 1., 0., 1., 1., 1., 0., 1., 1., 1., 0., 1., 1.,
                ],
                0.65,
            ),
        },
        PresetSlot {
            name: "Shuffled Gate",
            curve: step_gate(&[1., 0., 0.8, 1., 0., 0.8, 1., 0., 0.8, 1., 0., 0.8], 0.68),
        },
        PresetSlot {
            name: "Bounce Gate",
            curve: step_gate(
                &[
                    1., 0., 0.6, 0., 1., 0., 0.9, 0., 1., 0., 0.6, 0., 1., 0.8, 0.9, 0.,
                ],
                0.72,
            ),
        },
        PresetSlot {
            name: "Step-Seq Gate",
            curve: step_gate(
                &[
                    1., 0.8, 0.6, 0.4, 1., 0.8, 0.6, 0.4, 1., 0.8, 0.6, 0.4, 1., 0.8, 0.6, 0.4,
                ],
                0.70,
            ),
        },
        PresetSlot {
            name: "Binary Gate",
            curve: step_gate(
                &[
                    1., 0., 1., 1., 0., 0., 1., 0., 1., 0., 1., 1., 0., 1., 0., 0.,
                ],
                0.60,
            ),
        },
        PresetSlot {
            name: "Morse Pulse",
            curve: step_gate(
                &[
                    1., 0., 1., 0., 1., 1., 1., 0., 1., 0., 1., 0., 1., 1., 1., 0.,
                ],
                0.62,
            ),
        },
        PresetSlot {
            name: "Neon Trance",
            curve: step_gate(
                &[
                    1., 0., 1., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1.,
                ],
                0.68,
            ),
        },
        PresetSlot {
            name: "Cyber Gate",
            curve: step_gate(
                &[
                    1., 0., 0., 1., 0., 1., 0., 1., 1., 0., 0., 1., 0., 1., 1., 0.,
                ],
                0.55,
            ),
        },
        PresetSlot {
            name: "Crystal Pulse",
            curve: step_gate(
                &[
                    1., 0.5, 0., 1., 0.5, 0., 1., 0.5, 0., 1., 0.5, 0., 1., 0.5, 1., 0.,
                ],
                0.72,
            ),
        },
        PresetSlot {
            name: "Hyper Strobe",
            curve: step_gate(
                &[
                    1., 0., 1., 0., 1., 0., 1., 0., 1., 0., 1., 0., 1., 0., 1., 0.,
                ],
                0.35,
            ),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "Arcade & Trance Gates",
        slots,
    }
}

fn build_vol_bank_chops() -> PresetBank {
    let slots = vec![
        PresetSlot {
            name: "Open (Bypass)",
            curve: Curve::flat(1.0),
        },
        PresetSlot {
            name: "MPC Mute Fill",
            curve: step_gate(
                &[
                    1., 1., 1., 1., 1., 1., 0., 1., 1., 1., 1., 1., 0., 1., 0., 1.,
                ],
                0.90,
            ),
        },
        PresetSlot {
            name: "Beat-4 Drop-Out",
            curve: step_gate(&[1., 1., 1., 0.], 0.96),
        },
        PresetSlot {
            name: "Beat-2&4 Mute",
            curve: step_gate(&[1., 0., 1., 0.], 0.88),
        },
        PresetSlot {
            name: "Sine Tremolo 8th",
            curve: smooth_tremolo(8, 0.85),
        },
        PresetSlot {
            name: "Sine Tremolo 16th",
            curve: smooth_tremolo(16, 0.80),
        },
        PresetSlot {
            name: "Triangle Tremolo",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.125, 0.15),
                lin(0.25, 1.0),
                lin(0.375, 0.15),
                lin(0.5, 1.0),
                lin(0.625, 0.15),
                lin(0.75, 1.0),
                lin(0.875, 0.15),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Saw-Down Chop",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                lin(0.248, 0.05),
                lin(0.25, 1.0),
                lin(0.498, 0.05),
                lin(0.5, 1.0),
                lin(0.748, 0.05),
                lin(0.75, 1.0),
                lin(1.0, 0.05),
            ]),
        },
        PresetSlot {
            name: "Saw-Up Swell",
            curve: Curve::new(vec![
                lin(0.0, 0.05),
                lin(0.248, 1.0),
                lin(0.25, 0.05),
                lin(0.498, 1.0),
                lin(0.5, 0.05),
                lin(0.748, 1.0),
                lin(0.75, 0.05),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "DOOM Sample Chop",
            curve: step_gate(
                &[
                    1., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0.,
                ],
                0.85,
            ),
        },
        PresetSlot {
            name: "Crate Slice A",
            curve: step_gate(&[1., 0.85, 0., 1., 0., 1., 0.8, 0.], 0.82),
        },
        PresetSlot {
            name: "Crate Slice B",
            curve: step_gate(&[1., 0., 1., 0.9, 1., 0., 0.7, 1.], 0.78),
        },
        PresetSlot {
            name: "Breakbeat Slicer",
            curve: step_gate(
                &[
                    1., 0., 1., 0.5, 1., 1., 0., 1., 0.5, 1., 0., 1., 1., 0., 0.8, 0.,
                ],
                0.80,
            ),
        },
        PresetSlot {
            name: "Helicopter 32nd",
            curve: smooth_tremolo(32, 0.95),
        },
        PresetSlot {
            name: "Staccato Hits",
            curve: step_gate(&[1., 1., 1., 1., 1., 1., 1., 1.], 0.30),
        },
        PresetSlot {
            name: "Ghost Chops",
            curve: step_gate(&[1., 0.25, 0.9, 0.25, 1., 0.25, 0.9, 0.25], 0.85),
        },
        PresetSlot {
            name: "Boom Bap Stutter",
            curve: step_gate(
                &[
                    1., 1., 1., 0., 1., 0., 1., 1., 1., 1., 1., 0., 1., 0., 1., 0.,
                ],
                0.78,
            ),
        },
        PresetSlot {
            name: "Trap Hi-Hat Gate",
            curve: step_gate(
                &[
                    1., 0.7, 1., 0.7, 1., 1., 1., 0.5, 1., 0.7, 1., 0.7, 1., 1., 1., 1.,
                ],
                0.55,
            ),
        },
        PresetSlot {
            name: "Vinyl Crack Cut",
            curve: step_gate(
                &[
                    1., 1., 1., 0., 1., 1., 1., 1., 1., 0., 1., 1., 1., 1., 0., 1.,
                ],
                0.92,
            ),
        },
        PresetSlot {
            name: "Switch-Up Mute",
            curve: step_gate(&[1., 1., 0., 0., 1., 1., 1., 0.], 0.92),
        },
        PresetSlot {
            name: "Half-Bar Cut",
            curve: step_gate(&[1., 0.], 0.96),
        },
        PresetSlot {
            name: "Quarter-Bar Cut",
            curve: step_gate(&[1., 1., 0., 1.], 0.94),
        },
        PresetSlot {
            name: "Syncopated Mute",
            curve: step_gate(
                &[
                    1., 1., 0., 1., 1., 1., 0., 1., 0., 1., 1., 0., 1., 1., 1., 0.,
                ],
                0.88,
            ),
        },
        PresetSlot {
            name: "Call & Response",
            curve: step_gate(&[1., 1., 0., 0., 0.7, 0.7, 0., 0.], 0.88),
        },
        PresetSlot {
            name: "Accent Beats 1&3",
            curve: step_gate(&[1., 0.45, 1., 0.45], 0.92),
        },
        PresetSlot {
            name: "Accent Beats 2&4",
            curve: step_gate(&[0.45, 1., 0.45, 1.], 0.92),
        },
        PresetSlot {
            name: "Rolling Swell",
            curve: Curve::new(vec![
                smooth(0.0, 0.1),
                smooth(0.25, 0.5),
                smooth(0.5, 0.25),
                smooth(0.75, 0.85),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Crescendo Chop",
            curve: step_gate(&[0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.88, 1.0], 0.72),
        },
        PresetSlot {
            name: "Decrescendo Chop",
            curve: step_gate(&[1.0, 0.88, 0.75, 0.65, 0.55, 0.45, 0.35, 0.25], 0.72),
        },
        PresetSlot {
            name: "Glitch Dropouts",
            curve: step_gate(
                &[
                    1., 0., 1., 1., 1., 0., 0., 1., 1., 1., 0., 1., 0., 1., 1., 0.,
                ],
                0.75,
            ),
        },
        PresetSlot {
            name: "Frame-Skip Mute",
            curve: step_gate(
                &[
                    1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1., 1., 0., 1., 0., 1.,
                ],
                0.68,
            ),
        },
        PresetSlot {
            name: "CRT Flicker",
            curve: step_gate(
                &[
                    1., 0.7, 1., 0.3, 1., 0.8, 0.4, 1., 1., 0.6, 1., 0.2, 1., 0.85, 0.5, 1.,
                ],
                0.80,
            ),
        },
        PresetSlot {
            name: "Tape Dropout",
            curve: Curve::new(vec![
                lin(0.0, 1.0),
                smooth(0.30, 1.0),
                smooth(0.35, 0.15),
                smooth(0.42, 1.0),
                smooth(0.78, 1.0),
                smooth(0.83, 0.08),
                smooth(0.90, 1.0),
                lin(1.0, 1.0),
            ]),
        },
        PresetSlot {
            name: "Pocket Chop",
            curve: step_gate(&[1., 0., 0.85, 1., 0., 0.9, 1., 0.], 0.75),
        },
        PresetSlot {
            name: "Final Hit Mute",
            curve: step_gate(&[1., 1., 1., 1., 1., 1., 1., 0.], 0.94),
        },
        PresetSlot {
            name: "Fade & Chop",
            curve: step_gate(
                &[
                    1.0, 0.0, 0.85, 0.0, 0.70, 0.0, 0.55, 0.0, 0.40, 0.0, 0.25, 0.0, 0.15, 0.0,
                    0.08, 0.0,
                ],
                0.70,
            ),
        },
    ];
    debug_assert_eq!(slots.len(), NUM_SLOTS);
    PresetBank {
        name: "MPC & Rhythmic Chops",
        slots,
    }
}

pub fn build_all_time_banks() -> Vec<PresetBank> {
    vec![
        build_time_bank_essentials(),
        build_time_bank_combo(),
        build_time_bank_turntable(),
        build_time_bank_boss(),
    ]
}

pub fn build_all_vol_banks() -> Vec<PresetBank> {
    vec![
        build_vol_bank_sidechain(),
        build_vol_bank_gates(),
        build_vol_bank_chops(),
    ]
}
