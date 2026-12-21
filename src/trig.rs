//! ACCENT trigger out, heard as a sound.
//!
//! The machine has trigger sockets for other gear; the accent one gives a pulse on every accented step.
//! Patched into a mixing desk it became a percussion sound on 1980s electro records.
//! The pulse itself is modelled (20 ms, AC-coupled as by a desk input) and is the default: by ear it is
//! the "Egypt, Egypt" sound. The "zap" end of the TONE knob is an extra, not measured on a machine.

use crate::synth::{square_pulse_edge, Blep};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Settings, saved with the project.
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct TrigOptions {
    pub on: bool,
    /// 0..1, squared like the other LEVEL knobs.
    pub level: f32,
    /// 0 = the bare pulse (two clicks), 1 = "zap".
    pub tone: f32,
    /// Play from Sub 12 instead of the main output.
    pub sub: bool,
    /// Also send a MIDI note on every accent, to play other instruments.
    pub midi: bool,
    pub note: u8,
}

impl Default for TrigOptions {
    fn default() -> Self {
        // Note 60 is not used by the plug-in's own note map, so a MIDI loop cannot play a drum.
        Self { on: false, level: 0.7, tone: 0.0, sub: false, midi: false, note: 60 }
    }
}

/// Pulse length in seconds.
pub const WIDTH: f32 = 0.020;
/// Peak at LEVEL 1.
const PEAK: f32 = 0.45;

pub struct Trig {
    sr: f32,
    t: f32,
    active: bool,
    high: bool,
    blep: Blep,
    /// Input coupling capacitor (one-pole high-pass).
    hp_x: f32,
    hp_y: f32,
    phase: f32,
}

impl Trig {
    pub fn new(sr: f32) -> Self {
        Self { sr, t: 0.0, active: false, high: false, blep: Blep::new(), hp_x: 0.0, hp_y: 0.0, phase: 0.0 }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        *self = Self::new(sr);
    }

    pub fn fire(&mut self) {
        self.active = true;
        self.t = 0.0;
        self.phase = 0.0;
        if !self.high {
            self.high = true;
            square_pulse_edge(&mut self.blep, 1.0);
        }
    }

    #[inline]
    pub fn next(&mut self, o: &TrigOptions) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t = self.t;
        self.t += 1.0 / self.sr;
        if self.high && t >= WIDTH {
            self.high = false;
            square_pulse_edge(&mut self.blep, -1.0);
        }
        let x = self.blep.next(if self.high { 1.0 } else { 0.0 });
        let k = (-TAU * 250.0 / self.sr).exp();
        self.hp_y = k * (self.hp_y + x - self.hp_x);
        self.hp_x = x;
        // Zap: a sine that drops from about 7 kHz to 700 Hz within a few milliseconds.
        let f = 700.0 + 6300.0 * (-t / 0.0045).exp();
        self.phase = (self.phase + f / self.sr).fract();
        let zap = (TAU * self.phase).sin() * (-t / 0.016).exp();
        if t > 0.25 {
            self.active = false;
        }
        let tone = o.tone.clamp(0.0, 1.0);
        (self.hp_y * (1.0 - tone) + zap * tone) * o.level * o.level * PEAK
    }
}
