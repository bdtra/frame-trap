//! Lock-free / Zero-Allocation Shared Curve & Bank State for Frame Trap
//!
//! Stores fixed-capacity `EvalCurve` arrays so the audio thread can snapshot
//! active curves via stack `Copy` with zero heap allocations.

use crate::curve::{mutate_time_curve, mutate_volume_curve, Breakpoint, Curve, CurveMode};
use crate::presets::{
    build_all_time_banks, build_all_vol_banks, PresetBank, NUM_SLOTS, NUM_TIME_BANKS, NUM_VOL_BANKS,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

pub const MAX_POINTS: usize = 64;

/// Fixed-capacity stack-copyable curve for zero-allocation audio-thread evaluation.
#[derive(Clone, Copy, Debug)]
pub struct EvalCurve {
    pub points: [Breakpoint; MAX_POINTS],
    pub len: usize,
}

impl Default for EvalCurve {
    fn default() -> Self {
        Self::from_curve(&Curve::flat(1.0))
    }
}

impl EvalCurve {
    pub fn from_curve(curve: &Curve) -> Self {
        let mut points = [Breakpoint::new(1.0, 1.0, CurveMode::Linear); MAX_POINTS];
        let len = curve.points.len().min(MAX_POINTS);
        for (i, p) in curve.points.iter().take(len).enumerate() {
            points[i] = *p;
        }
        Self { points, len }
    }

    pub fn to_curve(&self) -> Curve {
        Curve::new(self.points[..self.len].to_vec())
    }

    #[inline]
    pub fn evaluate(&self, phase: f32) -> f32 {
        let n = self.len;
        if n == 0 {
            return 1.0;
        }
        if n == 1 {
            return self.points[0].y;
        }
        let p = phase.clamp(0.0, 1.0);
        let mut idx = 0usize;
        for i in 0..(n - 1) {
            if self.points[i + 1].x > p {
                idx = i;
                break;
            }
            idx = i;
        }
        let a = self.points[idx];
        let b = self.points[(idx + 1).min(n - 1)];
        let dx = b.x - a.x;
        if dx <= 1e-6 {
            return b.y;
        }
        let t = ((p - a.x) / dx).clamp(0.0, 1.0);
        let shaped = match a.mode {
            CurveMode::Linear => t,
            CurveMode::Hold => 0.0,
            CurveMode::Smooth => 0.5 - 0.5 * (t * std::f32::consts::PI).cos(),
            CurveMode::Tension(k) => {
                let k = k.clamp(-1.0, 1.0);
                if k.abs() < 1e-4 {
                    t
                } else {
                    let exp = (2.0f32).powf(-k * 3.0);
                    t.powf(exp)
                }
            }
        };
        (a.y + (b.y - a.y) * shaped).clamp(0.0, 1.0)
    }
}

pub struct BankCurvesInner {
    pub time_banks: Vec<PresetBank>,
    pub vol_banks: Vec<PresetBank>,
    pub current_time_bank: usize,
    pub current_vol_bank: usize,
    /// Editable working copies for the active 36 Time and 36 Volume slots
    pub time_slots: [EvalCurve; NUM_SLOTS],
    pub vol_slots: [EvalCurve; NUM_SLOTS],
    pub time_names: [&'static str; NUM_SLOTS],
    pub vol_names: [&'static str; NUM_SLOTS],
    pub mutate_counter: u64,
}

pub struct SharedCurves {
    inner: RwLock<BankCurvesInner>,
    revision: AtomicU64,
}

impl Default for SharedCurves {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedCurves {
    pub fn new() -> Self {
        let time_banks = build_all_time_banks();
        let vol_banks = build_all_vol_banks();
        let mut time_slots = [EvalCurve::default(); NUM_SLOTS];
        let mut vol_slots = [EvalCurve::default(); NUM_SLOTS];
        let mut time_names = [""; NUM_SLOTS];
        let mut vol_names = [""; NUM_SLOTS];

        for i in 0..NUM_SLOTS {
            time_slots[i] = EvalCurve::from_curve(&time_banks[0].slots[i].curve);
            time_names[i] = time_banks[0].slots[i].name;
            vol_slots[i] = EvalCurve::from_curve(&vol_banks[0].slots[i].curve);
            vol_names[i] = vol_banks[0].slots[i].name;
        }

        Self {
            inner: RwLock::new(BankCurvesInner {
                time_banks,
                vol_banks,
                current_time_bank: 0,
                current_vol_bank: 0,
                time_slots,
                vol_slots,
                time_names,
                vol_names,
                mutate_counter: 1,
            }),
            revision: AtomicU64::new(1),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    fn bump(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    /// Audio-thread safe non-blocking snapshot of active curves.
    pub fn try_snapshot(
        &self,
        time_slot: usize,
        vol_slot: usize,
    ) -> Option<(EvalCurve, EvalCurve)> {
        let guard = self.inner.try_read().ok()?;
        let ts = time_slot.min(NUM_SLOTS - 1);
        let vs = vol_slot.min(NUM_SLOTS - 1);
        Some((guard.time_slots[ts], guard.vol_slots[vs]))
    }

    pub fn load_time_bank(&self, bank_idx: usize) {
        let idx = bank_idx.min(NUM_TIME_BANKS - 1);
        if let Ok(mut g) = self.inner.write() {
            if g.current_time_bank == idx {
                return;
            }
            g.current_time_bank = idx;
            for i in 0..NUM_SLOTS {
                g.time_slots[i] = EvalCurve::from_curve(&g.time_banks[idx].slots[i].curve);
                g.time_names[i] = g.time_banks[idx].slots[i].name;
            }
            self.bump();
        }
    }

    pub fn load_vol_bank(&self, bank_idx: usize) {
        let idx = bank_idx.min(NUM_VOL_BANKS - 1);
        if let Ok(mut g) = self.inner.write() {
            if g.current_vol_bank == idx {
                return;
            }
            g.current_vol_bank = idx;
            for i in 0..NUM_SLOTS {
                g.vol_slots[i] = EvalCurve::from_curve(&g.vol_banks[idx].slots[i].curve);
                g.vol_names[i] = g.vol_banks[idx].slots[i].name;
            }
            self.bump();
        }
    }

    pub fn notify_bank_change(&self) {
        self.bump();
    }

    pub fn get_time_curve(&self, slot: usize) -> Curve {
        let s = slot.min(NUM_SLOTS - 1);
        self.inner
            .read()
            .map(|g| g.time_slots[s].to_curve())
            .unwrap_or_else(|_| Curve::flat(1.0))
    }

    pub fn get_vol_curve(&self, slot: usize) -> Curve {
        let s = slot.min(NUM_SLOTS - 1);
        self.inner
            .read()
            .map(|g| g.vol_slots[s].to_curve())
            .unwrap_or_else(|_| Curve::flat(1.0))
    }

    pub fn set_time_curve(&self, slot: usize, curve: &Curve) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            g.time_slots[s] = EvalCurve::from_curve(curve);
        }
        self.bump();
    }

    pub fn set_vol_curve(&self, slot: usize, curve: &Curve) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            g.vol_slots[s] = EvalCurve::from_curve(curve);
        }
        self.bump();
    }

    pub fn reset_time_slot(&self, slot: usize) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            let b = g.current_time_bank;
            g.time_slots[s] = EvalCurve::from_curve(&g.time_banks[b].slots[s].curve);
        }
        self.bump();
    }

    pub fn reset_vol_slot(&self, slot: usize) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            let b = g.current_vol_bank;
            g.vol_slots[s] = EvalCurve::from_curve(&g.vol_banks[b].slots[s].curve);
        }
        self.bump();
    }

    pub fn mutate_time_slot(&self, slot: usize) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            g.mutate_counter = g.mutate_counter.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let seed = g.mutate_counter ^ ((s as u64 + 1) * 0xBF58_476D_1CE4_E5B9);
            let c = mutate_time_curve(seed);
            g.time_slots[s] = EvalCurve::from_curve(&c);
        }
        self.bump();
    }

    pub fn mutate_vol_slot(&self, slot: usize) {
        let s = slot.min(NUM_SLOTS - 1);
        if let Ok(mut g) = self.inner.write() {
            g.mutate_counter = g.mutate_counter.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let seed = g.mutate_counter ^ ((s as u64 + 37) * 0x94D0_49BB_1331_11EB);
            let c = mutate_volume_curve(seed);
            g.vol_slots[s] = EvalCurve::from_curve(&c);
        }
        self.bump();
    }

    pub fn time_slot_name(&self, slot: usize) -> &'static str {
        let s = slot.min(NUM_SLOTS - 1);
        self.inner.read().map(|g| g.time_names[s]).unwrap_or("Slot")
    }

    pub fn vol_slot_name(&self, slot: usize) -> &'static str {
        let s = slot.min(NUM_SLOTS - 1);
        self.inner.read().map(|g| g.vol_names[s]).unwrap_or("Slot")
    }

    pub fn time_bank_names(&self) -> [&'static str; NUM_TIME_BANKS] {
        [
            "CH-03 Essentials",
            "Combo & Glitch",
            "Turntable & Crate",
            "Boss Phase & Chaos",
        ]
    }

    pub fn vol_bank_names(&self) -> [&'static str; NUM_VOL_BANKS] {
        [
            "Sidechain & Pump",
            "Arcade & Trance Gates",
            "MPC & Rhythmic Chops",
        ]
    }
}
