//! ACCENT trigger out, heard as a sound.
//!
//! The machine has trigger sockets for other gear; the accent one gives a pulse on every accented step.
//! Patched into a mixing desk it became a percussion sound on 1980s electro records.
//! The bare pulse is the default. Its length and the shape of its two clicks were measured on a 1984
//! electro record, where it is heard alone; the formula below is a fit, not a recording. The "zap" end of
//! the TONE knob is an extra, not measured on a machine.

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

/// Pulse length in seconds: one click when it rises, one when it falls. (The service notes give the
/// socket as about 20 ms; 15.3 ms is what the record shows.)
pub const WIDTH: f32 = 0.01528;
/// The falling click against the rising one.
const FALL: f32 = -0.93;
/// Peak at LEVEL 1.
const PEAK: f32 = 0.45;

/// One edge of the pulse after the input of a mixing desk, `t` seconds after it: a sharp start, a swing to
/// the other side after 0.6 ms and back to rest within 4 ms.
#[inline]
fn click(t: f32) -> f32 {
    let start = 1.355 * (-t / 0.00144).exp();
    let swing = -2.455 * (-t / 0.00133).exp() * (TAU * 130.3 * t + 0.1455).sin();
    start + swing
}

pub struct Trig {
    sr: f32,
    t: f32,
    active: bool,
    high: bool,
    blep: Blep,
    /// The wave before band-limiting, to know how far an edge has to jump.
    now: f32,
    phase: f32,
}

impl Trig {
    pub fn new(sr: f32) -> Self {
        Self { sr, t: 0.0, active: false, high: false, blep: Blep::new(), now: 0.0, phase: 0.0 }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        *self = Self::new(sr);
    }

    pub fn fire(&mut self) {
        self.active = true;
        self.t = 0.0;
        self.phase = 0.0;
        self.high = true;
        square_pulse_edge(&mut self.blep, click(0.0) - self.now);
    }

    #[inline]
    pub fn next(&mut self, o: &TrigOptions) -> f32 {
        if !self.active {
            return 0.0;
        }
        let t = self.t;
        self.t += 1.0 / self.sr;
        let mut wave = click(t);
        if t >= WIDTH {
            wave += FALL * click(t - WIDTH);
            if self.high {
                self.high = false;
                square_pulse_edge(&mut self.blep, wave - self.now);
            }
        }
        self.now = wave;
        let pulse = self.blep.next(wave);
        // Zap: a sine that drops from about 7 kHz to 700 Hz within a few milliseconds.
        let f = 700.0 + 6300.0 * (-t / 0.0045).exp();
        self.phase = (self.phase + f / self.sr).fract();
        let zap = (TAU * self.phase).sin() * (-t / 0.016).exp();
        if t > 0.25 {
            self.active = false;
            self.now = 0.0;
        }
        let tone = o.tone.clamp(0.0, 1.0);
        (pulse * (1.0 - tone) + zap * tone) * o.level * o.level * PEAK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two clicks of opposite sign, 15.3 ms apart, then silence.
    #[test]
    fn pulse_has_two_clicks() {
        let sr = 48_000.0;
        let mut t = Trig::new(sr);
        let o = TrigOptions { on: true, level: 1.0, tone: 0.0, ..TrigOptions::default() };
        t.fire();
        let x: Vec<f32> = (0..14_400).map(|_| t.next(&o)).collect();
        let at = |a: usize, b: usize| (a..b).max_by(|i, j| x[*i].abs().total_cmp(&x[*j].abs())).unwrap();
        let (up, down) = (at(0, 400), at(400, 2000));
        println!("click {:.3} and {:.3}, {:.2} ms apart", x[up], x[down], (down - up) as f32 / 48.0);
        assert!(x[up] > 0.3 && x[down] < -0.3);
        assert!(((down - up) as f32 / sr - WIDTH).abs() < 0.0002);
        assert!(x[2000..].iter().all(|v| v.abs() < 0.001));
    }

    /// A second accent during the pulse must not leave the wave stuck or jump out of range.
    #[test]
    fn fast_accents_stay_in_range() {
        let mut t = Trig::new(48_000.0);
        let o = TrigOptions { on: true, level: 1.0, tone: 0.0, ..TrigOptions::default() };
        let mut peak = 0.0f32;
        for i in 0..48_000 {
            if i % 311 == 0 && i < 24_000 {
                t.fire();
            }
            let v = t.next(&o);
            peak = peak.max(v.abs());
            assert!(i < 40_000 || v == 0.0);
        }
        assert!(peak < 0.8, "{peak}");
    }
}
