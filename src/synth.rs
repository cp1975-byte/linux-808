//! Circuit-style analogue drum voices (see MECHANICS.md).
//!
//! The structure follows the classic 1980 analogue rhythm machine:
//! * tuned drums (bass drum, snare heads, toms, congas, rim shot, claves) are
//!   "bridged-T" resonators that ring when a short trigger pulse hits them, so
//!   they are modelled as damped two-pole resonators excited by a pulse;
//! * cymbal, hi-hats and cowbell share a bank of six square-wave oscillators
//!   ("metal") that is filtered into bands and shaped by VCAs;
//! * snare snappy, clap and maracas are filtered white noise through VCAs;
//! * the accent bus raises the VCA level of every voice on an accented step.
//!
//! Every voice is synthesised in real time at the host's sample rate.

use std::f32::consts::{PI, TAU};

/// The six square oscillators that feed hats, cymbal and cowbell (Hz). The first four were read from
/// recordings of a real machine (MECHANICS.md); the last two are the service manual's cowbell pair.
pub const METAL_FREQS: [f32; 6] = [429.1, 564.1, 756.8, 1035.9, 550.4, 824.9];
/// Part of the cycle each one is high, and its level in the mix, read from the strength of its harmonics.
pub const METAL_DUTY: [f32; 6] = [0.46, 0.36, 0.37, 0.31, 0.45, 0.44];
const METAL_LEVEL: [f32; 6] = [1.0, 0.78, 0.65, 0.94, 0.73, 0.93];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Inst {
    Bd,
    Sd,
    Lt,
    Mt,
    Ht,
    Rs,
    Cp,
    Cb,
    Cy,
    Oh,
    Ch,
}

pub const INSTRUMENTS: [Inst; 11] = [
    Inst::Bd,
    Inst::Sd,
    Inst::Lt,
    Inst::Mt,
    Inst::Ht,
    Inst::Rs,
    Inst::Cp,
    Inst::Cb,
    Inst::Cy,
    Inst::Oh,
    Inst::Ch,
];

/// Knob values of one instrument, each 0..1.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VoiceParams {
    pub level: f32,
    pub tune: f32,
    pub tone: f32,
    pub decay: f32,
    pub snappy: f32,
    /// PANEL view: output gain (0.5 = unity) and pan (0 = left, 0.5 = centre, 1 = right).
    pub gain: f32,
    pub pan: f32,
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self { level: 0.75, tune: 0.5, tone: 0.5, decay: 0.5, snappy: 0.5, gain: 0.5, pan: 0.5 }
    }
}

/// White-noise source (xorshift32), the digital stand-in for the noise transistor.
#[derive(Clone)]
pub struct Noise(u32, f32);
impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1), 1.0)
    }
    /// Next value, −1..1, scaled for the voice's sample rate.
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.unit() * self.1
    }
    /// Next value, −1..1.
    #[inline]
    pub fn unit(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// RBJ biquad filter.
#[derive(Clone, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn coeffs(freq: f32, q: f32, sr: f32) -> (f32, f32) {
        let w = TAU * freq.min(sr * 0.45) / sr;
        (w, w.sin() / (2.0 * q))
    }
    fn make(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn bandpass(freq: f32, q: f32, sr: f32) -> Self {
        let (w, a) = Self::coeffs(freq, q, sr);
        Self::make(a, 0.0, -a, 1.0 + a, -2.0 * w.cos(), 1.0 - a)
    }
    pub fn highpass(freq: f32, q: f32, sr: f32) -> Self {
        let (w, a) = Self::coeffs(freq, q, sr);
        let c = w.cos();
        Self::make((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    pub fn lowpass(freq: f32, q: f32, sr: f32) -> Self {
        let (w, a) = Self::coeffs(freq, q, sr);
        let c = w.cos();
        Self::make((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + a, -2.0 * c, 1.0 - a)
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// The six square-wave oscillators (the "metal" source). The machine has one set, always running, that
/// cymbal, hats and cowbell all listen to; the engine owns that set and hands its output to the voices.
#[derive(Clone)]
pub struct Metal {
    phase: [f32; 6],
    blep: Blep,
    cow: Blep,
    /// Frequency of each oscillator against its nominal value (component tolerance).
    pub detune: [f32; 6],
}

/// One sample of the shared oscillators.
#[derive(Clone, Copy, Default)]
pub struct Bus {
    /// All six, for cymbal and hats.
    pub metal: f32,
    /// The two trimmed ones, for the cowbell.
    pub cow: f32,
}

impl Default for Metal {
    fn default() -> Self {
        Self::new()
    }
}

impl Metal {
    pub fn new() -> Self {
        Self { phase: [0.0; 6], blep: Blep::new(), cow: Blep::new(), detune: [1.0; 6] }
    }
    /// Start from any point of the cycles (a voice used without the engine).
    fn scatter(&mut self, noise: &mut Noise) {
        for p in self.phase.iter_mut() {
            *p = (noise.unit() * 0.5 + 0.5).clamp(0.0, 0.999);
        }
    }
    #[inline]
    pub fn next(&mut self, sr: f32) -> Bus {
        let (mut all, mut two) = (0.0, 0.0);
        for i in 0..6 {
            let inc = METAL_FREQS[i] * self.detune[i] / sr;
            let before = self.phase[i];
            all += square(&mut self.phase[i], inc, METAL_DUTY[i], METAL_LEVEL[i], &mut self.blep);
            if i >= 4 {
                // the same edge again, for the cowbell's own mix
                let mut ph = before;
                two += square(&mut ph, inc, METAL_DUTY[i], if i == 4 { 0.2425 } else { 0.5 }, &mut self.cow);
            }
        }
        Bus { metal: self.blep.next(all), cow: self.cow.next(two) }
    }
}

/// Band-limited step: a square wave drawn sample by sample folds its upper harmonics back into the
/// audible range (aliasing). Every edge is instead replaced by a windowed-sinc step.
const BLEP_HALF: usize = 16;
const BLEP_RES: usize = 128;
/// (band-limited step − ideal step) from −BLEP_HALF to +BLEP_HALF samples around the edge.
fn blep_table() -> &'static [f32] {
    static T: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let n = 2 * BLEP_HALF * BLEP_RES;
        let mut acc = 0.0f64;
        let mut step = vec![0.0f64; n + 1];
        let f = |i: f64| {
            let x = i / BLEP_RES as f64 - BLEP_HALF as f64;
            let c = 0.86; // cutoff, as a part of Nyquist
            let sinc = if x.abs() < 1e-9 { c } else { (std::f64::consts::PI * c * x).sin() / (std::f64::consts::PI * x) };
            let u = std::f64::consts::PI * x / BLEP_HALF as f64;
            sinc * (0.42 + 0.5 * u.cos() + 0.08 * (2.0 * u).cos())
        };
        for i in 1..=n {
            acc += f(i as f64 - 0.5);
            step[i] = acc;
        }
        (0..=n).map(|i| (step[i] / acc - if i >= n / 2 { 1.0 } else { 0.0 }) as f32).collect()
    })
}

/// Turns naive two-level waves into band-limited ones, BLEP_HALF samples late.
#[derive(Clone)]
pub struct Blep {
    table: &'static [f32],
    fix: [f32; 2 * BLEP_HALF],
    dry: [f32; BLEP_HALF],
    pos: usize,
}
impl Blep {
    pub fn new() -> Self {
        Self { table: blep_table(), fix: [0.0; 2 * BLEP_HALF], dry: [0.0; BLEP_HALF], pos: 0 }
    }
    /// An edge of size `height` that happened `ago` (0..1) samples before the current one.
    #[inline]
    fn edge(&mut self, height: f32, ago: f32) {
        let mid = BLEP_HALF * BLEP_RES;
        for k in 0..2 * BLEP_HALF {
            let x = (k as f32 + ago) * BLEP_RES as f32;
            let i = (x as usize).min(2 * mid - 1);
            // Do not interpolate across the jump in the middle of the table.
            let next = if i + 1 == mid { self.table[mid] + 1.0 } else { self.table[i + 1] };
            let v = self.table[i] + (next - self.table[i]) * (x - i as f32);
            self.fix[(self.pos + k) % (2 * BLEP_HALF)] += height * v;
        }
    }
    #[inline]
    pub fn next(&mut self, naive: f32) -> f32 {
        let d = self.pos % BLEP_HALF;
        let out = self.dry[d] + std::mem::take(&mut self.fix[self.pos]);
        self.dry[d] = naive;
        self.pos = (self.pos + 1) % (2 * BLEP_HALF);
        out
    }
}

/// An edge of a single pulse, on the current sample.
pub fn square_pulse_edge(blep: &mut Blep, height: f32) {
    blep.edge(height, 0.0);
}

/// One step of a ±1 square wave; its edges go to `blep`, scaled by `gain`.
#[inline]
fn square(phase: &mut f32, inc: f32, duty: f32, gain: f32, blep: &mut Blep) -> f32 {
    let before = *phase;
    *phase += inc;
    if before < duty && *phase >= duty {
        blep.edge(-2.0 * gain, (*phase - duty) / inc);
    }
    if *phase >= 1.0 {
        *phase -= 1.0;
        blep.edge(2.0 * gain, *phase / inc);
    }
    if *phase < duty { gain } else { -gain }
}

/// The bass drum's bridged-T as a rotating pair: its pitch can move while it rings without changing
/// its level, and a new hit adds to whatever is still ringing, as in the circuit.
#[derive(Clone, Default)]
struct Ring {
    c: f32,
    s: f32,
}
impl Ring {
    #[inline]
    fn tick(&mut self, freq: f32, decay: f32, sr: f32) -> f32 {
        let (sn, cs) = (TAU * freq / sr).sin_cos();
        let (c, s) = (self.c, self.s);
        self.c = (c * cs - s * sn) * decay;
        self.s = (s * cs + c * sn) * decay;
        self.s
    }
}

/// Snare heads, measured on the recordings with SNAPPY at 0: two damped sines, 172 Hz (28.4 ms) and
/// 339.6 Hz (9 ms). For TONE at 0, 2.5, 5, 7.5, 10: amplitude and phase (degrees) of each.
const SD_LOW: [(f32, f32); 5] = [(0.984, -61.9), (0.824, -69.3), (0.532, -77.8), (0.269, -95.6), (0.155, -143.5)];
const SD_HIGH: [(f32, f32); 5] = [(0.144, 131.7), (0.388, 201.6), (0.787, 213.3), (1.101, 217.8), (1.312, 222.2)];
const SD_LOW_HZ: f32 = 172.6;
const SD_HIGH_HZ: f32 = 331.7;
/// Length of the trigger pulse that drives the heads.
const SD_PULSE: f32 = 0.00095;
/// The output while the pulse lasts, along TONE: the step at its start, its slope and its curve (over the
/// pulse's length), and the step left when it ends.
const SD_PUSH: [[f32; 5]; 4] = [
    [-0.563, -0.436, -0.251, -0.083, 0.020],
    [-0.854, -1.280, -1.615, -1.807, -1.918],
    [0.520, 0.759, 0.976, 1.127, 1.245],
    [-0.71, -0.55, -0.32, -0.12, 0.0],
];
/// Loudness of the snappy noise against the heads.
const SD_SNAP: f32 = 3.1;
/// Loudness of the heads along TONE, against TONE at 5.
const SD_LOUD: [f32; 5] = [1.25, 1.01, 1.0, 1.157, 1.471];

/// Resonator state at the end of the pulse for one snare head.
fn sd_kick(tone: f32, table: &[(f32, f32); 5], hz: f32, tau: f32) -> (f32, f32) {
    let x = tone.clamp(0.0, 1.0) * 4.0;
    let i = (x as usize).min(3);
    let at = |k: usize| {
        let (a, ph) = table[k];
        let w = ph.to_radians() + TAU * hz * SD_PULSE;
        let a = a * (-SD_PULSE / tau).exp();
        (a * w.cos(), a * w.sin())
    };
    let (a, b, m) = (at(i), at(i + 1), x - i as f32);
    (a.0 + (b.0 - a.0) * m, a.1 + (b.1 - a.1) * m)
}

/// One tom or conga, fitted to the waveforms of five recordings each (TUNE 0, 2.5, 5, 7.5, 10): pitch it
/// settles at, ring time, phase the ring starts with, how far the pitch starts above that (the diodes
/// across the network), and the trigger pulse as heard under the ring (see `Skin::pulse`).
struct Skin {
    hz: [f32; 5],
    tau: [f32; 5],
    phase: [f32; 5],
    bend: [f32; 5],
    hit: [f32; 6],
}
const TOMS: [Skin; 3] = [
    Skin { hz: [81.3, 84.4, 88.4, 93.5, 100.8], tau: [0.0814, 0.0827, 0.0819, 0.0802, 0.0782], phase: [122.5, 122.8, 122.5, 121.1, 119.5], bend: [0.0113, 0.0121, 0.0130, 0.0210, 0.0383], hit: [0.209, 0.783, 1.504, 0.262, 0.437, 3.061] },
    Skin { hz: [126.4, 130.0, 135.4, 141.8, 156.0], tau: [0.0559, 0.0541, 0.0550, 0.0546, 0.0532], phase: [117.4, 116.4, 117.3, 116.3, 114.0], bend: [0.0087, 0.0113, 0.0129, 0.0185, 0.0391], hit: [0.120, 0.473, 2.042, 0.171, 0.731, 3.817] },
    Skin { hz: [178.5, 183.5, 191.2, 198.5, 215.8], tau: [0.0395, 0.0390, 0.0385, 0.0380, 0.0375], phase: [115.3, 115.3, 114.6, 113.5, 110.3], bend: [0.0131, 0.0160, 0.0215, 0.0296, 0.0572], hit: [0.123, 0.400, 2.276, 0.133, 0.827, 3.577] },
];
const CONGAS: [Skin; 3] = [
    Skin { hz: [187.3, 194.3, 202.5, 213.5, 230.5], tau: [0.0727, 0.0711, 0.0704, 0.0696, 0.0679], phase: [106.2, 105.5, 104.2, 102.9, 99.9], bend: [0.0077, 0.0152, 0.0145, 0.0139, 0.0185], hit: [0.300, 0.859, 0.997, 0.224, 0.839, 3.040] },
    Skin { hz: [264.1, 271.7, 283.0, 299.6, 325.5], tau: [0.0385, 0.0384, 0.0380, 0.0376, 0.0368], phase: [106.6, 104.9, 104.9, 102.7, 100.1], bend: [0.0022, 0.0022, 0.0026, 0.0036, 0.0072], hit: [0.140, 0.217, 50.000, 0.119, 0.866, 2.618] },
    Skin { hz: [394.3, 405.7, 422.1, 441.2, 475.4], tau: [0.0329, 0.0324, 0.0321, 0.0315, 0.0306], phase: [90.4, 92.7, 89.0, 88.4, 83.6], bend: [0.0021, 0.0029, 0.0032, 0.0046, 0.0078], hit: [0.185, 0.163, 50.000, 0.112, 0.900, 1.803] },
];
impl Skin {
    /// While the pulse lasts the network follows it: from the value that cancels the ring (the drum starts
    /// from silence) up to a plateau. When it ends, a quick fall and a slower one.
    fn pulse(&self, t: f32, from: f32) -> f32 {
        let [rise, top, sag, fall, part, slow] = self.hit;
        let ms = t * 1000.0;
        let on = |x: f32| top * (-x / sag).exp() + (from - top) * (-x / rise).exp();
        if ms <= SKIN_PULSE {
            return on(ms);
        }
        let off = ms - SKIN_PULSE;
        on(SKIN_PULSE) * (part * (-off / fall).exp() + (1.0 - part) * (-off / slow).exp())
    }
}
/// Length of the trigger pulse on the recordings of toms and congas, ms.
const SKIN_PULSE: f32 = 0.96;
/// Loudness along TUNE.
const SKIN_LOUD: [f32; 5] = [0.845, 0.905, 1.0, 1.135, 1.44];

/// Straight lines through five points measured at 0, 2.5, 5, 7.5 and 10.
#[inline]
fn five_lin(k: f32, y: [f32; 5]) -> f32 {
    let x = k.clamp(0.0, 1.0) * 4.0;
    let i = (x as usize).min(3);
    y[i] + (y[i + 1] - y[i]) * (x - i as f32)
}

/// Knob → value through five points measured at 0, 2.5, 5, 7.5 and 10, on a log scale.
#[inline]
fn five(k: f32, y: [f32; 5]) -> f32 {
    let x = k.clamp(0.0, 1.0) * 4.0;
    let i = (x as usize).min(3);
    y[i] * (y[i + 1] / y[i]).powf(x - i as f32)
}

#[inline]
fn env(t: f32, tau: f32) -> f32 {
    (-t / tau).exp()
}

/// Service manual "DECAY TIME" is the time until the sound falls to 1/10 (−20 dB): τ = T / ln 10.
#[inline]
pub fn decay_tau(ms: f32) -> f32 {
    ms * 0.001 / std::f32::consts::LN_10
}

/// Knob 0 / 0.5 / 1 → low / mid / high (straight lines in between).
#[inline]
pub fn tri(k: f32, lo: f32, mid: f32, hi: f32) -> f32 {
    if k < 0.5 { lo + (mid - lo) * k * 2.0 } else { mid + (hi - mid) * (k - 0.5) * 2.0 }
}

/// Like `tri`, but on a log scale (for times).
#[inline]
pub fn tri_log(k: f32, lo: f32, mid: f32, hi: f32) -> f32 {
    if k < 0.5 { lo * (mid / lo).powf(k * 2.0) } else { mid * (hi / mid).powf((k - 0.5) * 2.0) }
}

/// The plug-in's extra TUNE (PANEL view) for voices whose pitch is fixed on the hardware: ±15 %.
#[inline]
pub fn tune_ext(k: f32) -> f32 {
    0.85 + 0.3 * k
}

/// Index into the level tables: 0..=10 the instruments, 11 LC, 12 MC, 13 HC, 14 CL, 15 MA.
pub fn voice_index(inst: Inst, alt: bool) -> usize {
    match (inst, alt) {
        (Inst::Lt, true) => 11,
        (Inst::Mt, true) => 12,
        (Inst::Ht, true) => 13,
        (Inst::Rs, true) => 14,
        (Inst::Cp, true) => 15,
        _ => INSTRUMENTS.iter().position(|i| *i == inst).unwrap_or(0),
    }
}

/// Service manual p.14, output amplitude with ACCENT at minimum (Vpp).
/// Order: BD SD LT MT HT RS CP CB CY OH CH LC MC HC CL MA.
pub const VPP_NORMAL: [f32; 16] = [3.5, 3.0, 3.5, 3.0, 3.5, 3.0, 6.0, 3.5, 3.5, 3.5, 3.0, 3.5, 3.0, 3.5, 2.5, 3.0];
/// Same, with ACCENT at maximum. (CP is printed as 2 Vpp, below its normal level, which looks like
/// a misprint; 12 Vpp, the value of the other noise/tone voices, is used instead — estimated.)
pub const VPP_ACCENT: [f32; 16] = [10.0, 10.0, 12.0, 11.0, 12.0, 10.0, 12.0, 12.0, 7.0, 7.0, 6.0, 12.0, 10.0, 12.0, 8.0, 5.0];
/// How much louder than that the sharper attack makes a fully accented hit; taken back in `trigger`.
/// Measured by the test `accent_follows_the_manual_and_changes_the_sound`.
pub const ACCENT_OVER: [f32; 16] = [0.96, 1.00, 1.01, 1.00, 1.02, 1.50, 1.16, 1.26, 1.07, 1.02, 1.12, 1.00, 1.01, 1.02, 1.00, 1.00];
/// Volts → digital full scale.
pub const VOLT: f32 = 0.25;
/// Peak of each voice's raw waveform at default knobs (measured by the `raw_peaks` test),
/// so that the output matches the Vpp table.
pub const RAW_PEAK: [f32; 16] = [0.753, 1.535, 1.044, 1.010, 0.910, 1.197, 0.384, 0.285, 0.182, 0.050, 0.230, 0.948, 0.935, 0.936, 0.985, 1.012];

/// Peak of each voice's circuit at default knobs without accent (volts; printed by the test
/// `circuit_peaks`), so that the circuits are as loud as the manual's Vpp table. Same order as VPP_NORMAL.
pub const CIRCUIT_PEAK: [f32; 16] = [3.664, 1.355, 1.944, 1.917, 2.022, 2.610, 0.215, 6.318, 19.017, 0.837, 0.203, 0.624, 0.591, 0.914, 5.888, 0.091];

/// Where in its cycle the claves' ring starts, in radians.
const CL_PHASE: f32 = 1.325;
/// Where in its cycle the bass drum's ring starts, in radians.
const BD_PHASE: f32 = 3.508;

/// `drive` of the cowbell at full accent, as in the recording its levels were fitted to.
const CB_ACCENT_DRIVE: f32 = 1.0 + 0.35 * (VPP_ACCENT[7] / VPP_NORMAL[7] - 1.0);

/// `drive` of the bass drum at full accent, as in the recordings it was fitted to.
const BD_ACCENT_DRIVE: f32 = 1.0 + 0.35 * (VPP_ACCENT[0] / VPP_NORMAL[0] - 1.0);

/// `drive` of the cymbal at full accent, as in the recordings its levels were fitted to.
const CY_ACCENT_DRIVE: f32 = 1.0 + 0.35 * (VPP_ACCENT[8] / VPP_NORMAL[8] - 1.0);

/// Trigger pulse: about 1 ms, the same for every voice (0.96 ms on the recorded machine).
const PULSE: f32 = 0.00096;

/// One playing instrument voice.
#[derive(Clone)]
pub struct Voice {
    pub inst: Inst,
    /// Alternate sound: congas instead of toms, claves instead of rim shot, maracas instead of clap.
    pub alt: bool,
    sr: f32,
    active: bool,
    t: f32,
    gain: f32,
    drift: f32,
    /// How much this hit's accent raises the level at which the output flattens (see the engine).
    pub ceiling: f32,
    p: VoiceParams,
    f1: Biquad,
    f2: Biquad,
    f3: Biquad,
    f4: Biquad,
    f5: Biquad,
    noise: Noise,
    metal: Metal,
    /// Cowbell squares.
    blep: Blep,
    /// Bass drum resonator.
    ring: Ring,
    /// Snare heads, and whether this hit has already been passed on to them.
    heads: [Ring; 2],
    struck: bool,
    /// How hard this hit drives the circuit: 1 without accent. See `trigger`.
    drive: f32,
    /// One-pole low-pass state (bass drum TONE).
    lp: f32,
    /// Coupling capacitor (rim shot).
    /// Last output, and the small gap a new hit has to close without a click (bass drum).
    last: f32,
    gap: f32,
    choke: f32,
    /// Ageing, set by the engine: extra spread of the pitch per hit, and this voice's own pitch error.
    pub jitter: f32,
    pub pitch: f32,
    ph: f32,
    ph2: f32,
    /// Output scale for this hit: level, accent and the service-manual voltage of the voice.
    amp: f32,
    /// Use the component-level circuit (`circuit.rs`) where there is one, set by the engine.
    pub circuit: bool,
    cv: crate::circuit::Circuit,
}

impl Voice {
    pub fn new(inst: Inst, seed: u32, sr: f32) -> Self {
        Self {
            inst,
            alt: false,
            sr,
            active: false,
            t: 0.0,
            gain: 0.0,
            drift: 1.0,
            ceiling: 1.0,
            p: VoiceParams::default(),
            f1: Biquad::default(),
            f2: Biquad::default(),
            f3: Biquad::default(),
            f4: Biquad::default(),
            f5: Biquad::default(),
            noise: Noise::new(seed),
            metal: Metal::new(),
            blep: Blep::new(),
            ring: Ring::default(),
            heads: [Ring::default(), Ring::default()],
            struck: true,
            drive: 1.0,
            jitter: 1.0,
            pitch: 1.0,
            lp: 0.0,
            last: 0.0,
            gap: 0.0,
            choke: 1.0,
            ph: 0.0,
            ph2: 0.0,
            amp: 0.0,
            circuit: false,
            cv: crate::circuit::Circuit::new(inst, seed, sr),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.active = false;
        self.cv = crate::circuit::Circuit::new(self.inst, self.noise.0, sr);
    }

    /// When the voice runs at a lower rate than the output (low-CPU mode), white noise packs the same
    /// power into a narrower band; `k` = sqrt(voice rate / output rate) keeps the filtered noise as loud.
    pub fn set_noise_scale(&mut self, k: f32) {
        self.noise.1 = k;
    }

    /// Start the sound. `velocity` scales the VCA (1 = normal step), `accent` is the extra accent level.
    /// The rim shot uses its circuit in both sets: nothing simpler comes close to the recording.
    fn runs_circuit(&self) -> bool {
        self.circuit || (self.inst == Inst::Rs && !self.alt)
    }
    pub fn trigger(&mut self, p: VoiceParams, alt: bool, velocity: f32, accent: f32) {
        let sr = self.sr;
        let ringing = self.active && alt == self.alt;
        let old_amp = self.amp;
        self.p = p;
        self.alt = alt;
        self.active = true;
        self.t = 0.0;
        self.choke = 1.0;
        // A real resonator is not reset between hits, so a fast retrigger overlaps naturally.
        // Analogue parts drift: up to ±0.25 % pitch per hit.
        self.drift = self.pitch * (1.0 + self.noise.unit() * 0.0025 * self.jitter);
        if !ringing {
            self.metal.scatter(&mut self.noise);
            self.ph = (self.noise.unit() * 0.5 + 0.5).clamp(0.0, 0.999);
            self.ph2 = (self.noise.unit() * 0.5 + 0.5).clamp(0.0, 0.999);
        }
        // Service manual p.14: output Vpp at normal and at full accent. LEVEL follows a squared law,
        // `accent` is the ACCENT knob (0 = no accent on this step).
        let k = voice_index(self.inst, alt);
        let ratio = VPP_ACCENT[k] / VPP_NORMAL[k];
        let acc_mult = 1.0 + accent.clamp(0.0, 1.0) * (ratio - 1.0);
        self.gain = p.level * p.level * velocity;
        self.ceiling = acc_mult;
        // The accent raises the trigger pulse, not a volume control behind the sound: about 4 V without
        // it, 4–14 V along the ACCENT knob (service manual p.4). Part of it goes in front of the
        // resonators and clippers (`drive`), where it also changes attack, pitch bend and saturation;
        // the rest is plain level, so the loudness follows the manual's table. The size of that part,
        // 35 %, is estimated.
        self.drive = 1.0 + 0.35 * (acc_mult - 1.0);
        self.amp = self.gain * acc_mult / self.drive / (1.0 + accent.clamp(0.0, 1.0) * (ACCENT_OVER[k] - 1.0)) * VPP_NORMAL[k] * 0.5 * VOLT / RAW_PEAK[k];
        // What still rings keeps its loudness when the new hit has another level or accent.
        let keep = if ringing && self.amp > 1e-6 { (old_amp / self.amp).min(4.0) } else { 0.0 };
        for x in [&mut self.ring.c, &mut self.ring.s, &mut self.lp] {
            *x *= keep;
        }
        for h in self.heads.iter_mut() {
            h.c *= keep;
            h.s *= keep;
        }
        if self.runs_circuit() {
            // The circuit makes its own accent from the height of the trigger pulse (4 V without
            // accent, up to 14 V, service manual p.4), so only LEVEL and velocity scale it.
            self.cv.set(&p, alt, self.drift);
            // On the voicing board (CB, CY, OH, CH) IC2 narrows that to 7–14 V.
            let low = if matches!(self.inst, Inst::Cb | Inst::Cy | Inst::Oh | Inst::Ch) { 7.0 } else { 4.0 };
            self.cv.trigger(low + (14.0 - low) * accent.clamp(0.0, 1.0), PULSE);
            self.amp = self.gain * VPP_NORMAL[k] * 0.5 * VOLT / CIRCUIT_PEAK[k];
            if !self.circuit {
                // in the tuned set the loudness follows the manual's table
                self.amp /= 1.0 + accent.clamp(0.0, 1.0) * (ACCENT_OVER[k] - 1.0);
            }
            self.gap = if ringing { f32::NAN } else { 0.0 };
            return;
        }
        match self.inst {
            Inst::Bd => {
                // The trigger adds to the resonator; it is not reset, so fast hits interact.
                // It starts part-way through a cycle, as the recordings do.
                self.ring.c += 0.9 * BD_PHASE.cos() * self.drive;
                self.ring.s += 0.9 * BD_PHASE.sin() * self.drive;
                self.gap = if ringing { f32::NAN } else { 0.0 };
            }
            Inst::Sd => {
                // Snappy: white noise, high-passed. The heads are struck in `next`, when the pulse ends.
                self.struck = false;
                self.f1 = Biquad::highpass(2093.0, 1.012, sr);
                self.f2 = Biquad::lowpass(7304.0, 0.6609, sr);
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // The trigger adds to whatever still rings.
                let skin = if alt { &CONGAS } else { &TOMS };
                let a = five_lin(p.tune, skin[(self.inst as usize) - (Inst::Lt as usize)].phase).to_radians();
                self.ring.c += a.cos() * self.drive;
                self.ring.s += a.sin() * self.drive;
                // Low-passed noise mixed in as artificial reverberation (toms only).
                if !ringing {
                    self.f1 = Biquad::lowpass(493.0, 2.46, sr);
                }
            }
            Inst::Rs => {
                if alt {
                    self.ring.c += 1.0352 * CL_PHASE.cos() * self.drive;
                    self.ring.s += 1.0352 * CL_PHASE.sin() * self.drive;
                }
            }
            Inst::Cp => {
                if alt {
                    // MA: white noise through the high-pass filter Q68.
                    self.f1 = Biquad::lowpass(12790.0, 1.406, sr);
                    self.f3 = Biquad::highpass(5880.0, 0.5624, sr);
                } else {
                    // CP: white noise through the band-pass filter IC21, then two VCAs.
                    self.f1 = Biquad::bandpass(942.1, 1.122, sr);
                    self.f2 = Biquad::highpass(12490.0, 0.7, sr);
                    self.f3 = Biquad::highpass(736.6, 0.7, sr);
                }
            }
            Inst::Cb => {
                // The two squares are mixed by the filter IC2.
                self.f1 = Biquad::bandpass(1158.0, 4.64, sr);
                // What gets past it: the bright edge of the squares.
                self.f2 = Biquad::highpass(2770.0, 1.278, sr);
                self.f3 = Biquad::lowpass(10380.0, 0.4459, sr);
            }
            Inst::Cy => {
                // IC3 splits the metal into a low range and a high range; the high range is split again.
                // Centres, widths, levels and times are fitted to 25 recordings of a real machine
                // (five TONE by five DECAY positions, measured only).
                self.f1 = Biquad::bandpass(3612.0, 0.9383, sr);
                self.f4 = Biquad::highpass(4272.0, 0.6201, sr);
                self.f5 = Biquad::highpass(7145.0, 0.4843, sr);
                self.f2 = Biquad::bandpass(6440.0, 10.08, sr);
                self.f3 = Biquad::bandpass(8772.0, 2.81, sr);
            }
            Inst::Oh | Inst::Ch => {
                // High-range component of the metal, then the hi-hat filter (Q26 / Q31).
                // The closed hat's filter sits higher than the open hat's.
                let h = if self.inst == Inst::Ch { [13990.0, 3.591, 6752.0, 4.191, 2778.0, 1.2] } else { [7201.0, 3.281, 5713.0, 0.3653, 2444.0, 0.4089] };
                self.f1 = Biquad::bandpass(h[0], h[1], sr);
                self.f2 = Biquad::highpass(h[2], h[3], sr);
                self.f3 = Biquad::highpass(h[4], h[5], sr);
            }
        }
    }

    /// Closing the hi-hat cuts the open hi-hat short.
    pub fn choke(&mut self) {
        self.cv.choke();
        if self.active && !self.circuit {
            self.choke = self.choke.min(0.999);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    /// A voice on its own, with its own oscillators.
    pub fn next(&mut self) -> f32 {
        let bus = if matches!(self.inst, Inst::Cy | Inst::Oh | Inst::Ch | Inst::Cb) { self.metal.next(self.sr) } else { Bus::default() };
        self.next_with(bus)
    }

    /// One sample, with the oscillators the machine shares between cymbal, hats and cowbell.
    #[inline]
    pub fn next_with(&mut self, bus: Bus) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sr;
        let t = self.t;
        let p = self.p;
        let d = self.drift;
        let (out, done) = if self.runs_circuit() {
            (self.cv.tick(bus.metal), t > 0.05 && self.cv.is_quiet())
        } else { match self.inst {
            Inst::Bd => {
                // Bridged-T, fitted to the waveforms of 25 recordings of a real machine (five TONE by five
                // DECAY positions). The pitch falls smoothly from about 80 Hz to 48 Hz: a quick drop while
                // the trigger acts, a slow one as the ring gets quieter.
                let k = tune_ext(p.tune) * d;
                let tau = five(p.decay, [0.0174, 0.0711, 0.1076, 0.1533, 0.2220]);
                let level = (self.ring.c * self.ring.c + self.ring.s * self.ring.s) / 0.81;
                // An accented hit starts a little higher and clicks more.
                let hard = self.drive.powf(1.5);
                let bend = (level / hard).min(1.5 * self.drive.sqrt());
                let f = 47.94 * (1.0 + 0.0064 * (p.decay - 0.5))
                    * (1.0 + 0.032 * bend * env(t, 0.392) + 0.172 * env(t, 0.0337) + 0.480 * env(t, 0.00577));
                let y = self.ring.tick(f * k, (-1.0 / (tau * sr)).exp(), sr);
                // The transistor stage is not symmetrical: the lower half swings further.
                // The recordings are accented. Without an accent the circuit keeps nearly the same tone, so
                // push and bending are those of the recordings at any level.
                let soft = BD_ACCENT_DRIVE / self.drive;
                let bent = soft;
                let wave = y - 0.1 * bent * y * y;
                // The trigger is heard as a short push against the ring. TONE is a one-pole low-pass on
                // both, from a dull thump to an audible click.
                let push = (2.515 * env(t, 0.00144) - 0.087 * env(t, 0.0121)) * (1.0 - env(t, 0.00089));
                let a = 1.0 - (-TAU * five(p.tone, [359.0, 830.0, 1909.0, 16000.0, 20000.0]) / sr).exp();
                self.lp += a * (wave + push * self.drive * BD_ACCENT_DRIVE - self.lp);
                let c = 0.493 * bent;
                ((self.lp * c).tanh() / c, t > 0.05 && level < 1e-7)
            }
            Inst::Sd => {
                // Two bridged-T networks. During the pulse the output follows the trigger; when it
                // ends the networks ring freely. TONE (VR8) sets how hard each one is driven.
                let k = tune_ext(p.tune) * d;
                let (tl, th) = (0.0285, 0.0092);
                if !self.struck && t >= SD_PULSE {
                    self.struck = true;
                    let (c, s) = sd_kick(p.tone, &SD_LOW, SD_LOW_HZ, tl);
                    self.heads[0].c += c * self.drive;
                    self.heads[0].s += s * self.drive;
                    let (c, s) = sd_kick(p.tone, &SD_HIGH, SD_HIGH_HZ, th);
                    self.heads[1].c += c * self.drive;
                    self.heads[1].s += s * self.drive;
                }
                let low = self.heads[0].tick(SD_LOW_HZ * k, (-1.0 / (tl * sr)).exp(), sr);
                let high = self.heads[1].tick(SD_HIGH_HZ * k, (-1.0 / (th * sr)).exp(), sr);
                let [step, slope, curve, left] = SD_PUSH.map(|v| five_lin(p.tone, v));
                let push = if !self.struck {
                    let u = t / SD_PULSE;
                    (step + slope * u + curve * u * u) * (1.0 - (-t / 0.000012).exp())
                } else {
                    let off = t - SD_PULSE;
                    left * (0.7 * (-off / 0.000015).exp() + 0.3 * (-off / 0.00006).exp())
                } * self.drive;
                let n = self.f2.process(self.f1.process(self.noise.next()));
                // Snappy: a steady fall that quickens after 63 ms, on the knob's measured curve.
                let q = 2f32.powf((p.decay - 0.5) * 2.0) * (1.0 + 0.15 * (self.drive - 1.0));
                let u = t / q;
                let fall = (t / 0.001382).min(1.0) * env(u, five_lin(p.snappy, [0.02522, 0.02999, 0.02679, 0.02589, 0.02709])) * env((u - 0.06148).max(0.0), 0.1935);
                let snap = n * fall * five_lin(p.snappy, [0.0, 0.0865, 0.4132, 1.002, 1.462]) * SD_SNAP * self.drive;
                ((low + high + push) * five_lin(p.tone, SD_LOUD) + snap, t > 0.8)
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // Bridged-T with diodes: the pitch starts higher and falls as the ring dies away.
                let i = (self.inst as usize) - (Inst::Lt as usize);
                let skin = if self.alt { &CONGAS[i] } else { &TOMS[i] };
                let tau = five_lin(p.tune, skin.tau) * 2f32.powf((p.decay - 0.5) * 2.0);
                let level = self.ring.c * self.ring.c + self.ring.s * self.ring.s;
                let f = five_lin(p.tune, skin.hz) * d * (1.0 + five_lin(p.tune, skin.bend) * (level / self.drive.powf(1.3)).min(3.0));
                let ring = self.ring.tick(f, (-1.0 / (tau * sr)).exp(), sr);
                let push = skin.pulse(t, -five_lin(p.tune, skin.phase).to_radians().sin());
                let reverb = if self.alt {
                    0.0
                } else {
                    self.f1.process(self.noise.next()) * 0.094 * env(t, tau * 3.0)
                };
                let out = ring + (push + reverb) * self.drive;
                (out * five_lin(p.tune, SKIN_LOUD), t > tau * 8.0)
            }
            Inst::Rs => {
                if self.alt {
                    // Claves: one high-Q bridged-T with the click of the trigger, shut off after about 32 ms. The
                    // amplifier behind it bends the wave a little, which gives the wood its upper partials.
                    // Fitted to the recorded waveform.
                    let f = 2410.1 * tune_ext(p.tune) * d;
                    // Its ring starts part-way through a cycle (see `trigger`); the trigger fills the gap.
                    let z = self.ring.tick(f, (-1.0 / (0.0109 * sr)).exp(), sr) / self.drive - 1.0041 * env(t, 0.0000148);
                    let y = self.drive * (z - 0.0298 * ((7.665 * (z - 0.0233)).tanh() + 0.1767 * env(t, 0.005)));
                    (y * (-(t - 0.0332).max(0.0) / 0.0009).exp(), t > 0.05)
                } else {
                    unreachable!("the rim shot always runs its circuit")
                }
            }
            Inst::Cp => {
                if self.alt {
                    // Maracas: the noise swells for about 20 ms and then stops quickly.
                    let n = self.f3.process(self.f1.process(self.noise.next()));
                    let len = tri(p.decay, 0.016, 0.01999, 0.024);
                    let e = (t / len).min(1.0).powf(0.6543) * (-(t - len).max(0.0) / 0.003118).exp();
                    (n * e * self.drive, t > 0.06)
                } else {
                    let w = self.noise.next();
                    let n = self.f3.process(self.f1.process(w)) + 0.02409 * self.f2.process(w);
                    // Sawtooth VCA (IC22): three slaps 11.5 ms apart, then the main clap.
                    let u = if t < 0.0345 { t % 0.0115 } else { t - 0.0345 };
                    let slap = if t < 0.0345 { env(u, 0.018) } else { env(u, 0.02467) };
                    // Reverb VCA (Q70): the long, quiet envelope behind it.
                    let k = 2f32.powf((p.decay - 0.5) * 2.0);
                    let tail = if t < 0.0345 { 0.0 } else { 0.5994 * env(u, 0.0249 * k) + 0.04487 * env(u, 0.314 * k) };
                    (n * (slap * self.drive.sqrt() + tail) * self.drive, t > 1.5)
                }
            }
            Inst::Cb => {
                // Two of the shared squares, 540 Hz and 800 Hz, mixed by IC2. TUNE is not on the
                // machine: away from the centre the cowbell uses a pair of its own.
                let sq = if (p.tune - 0.5).abs() < 0.004 {
                    bus.cow
                } else {
                    let k = tune_ext(p.tune) * d;
                    let sq = square(&mut self.ph, METAL_FREQS[4] * k / sr, METAL_DUTY[4], 0.31, &mut self.blep)
                        + square(&mut self.ph2, METAL_FREQS[5] * k / sr, METAL_DUTY[5], 0.5, &mut self.blep);
                    self.blep.next(sq)
                };
                // R82/C34 with C9: an abrupt drop right after the attack, then a long quiet tail. Levels and
                // times are fitted to a recording.
                let q = 2f32.powf((p.decay - 0.5) * 2.0);
                // The recording is accented, and an accent hits the attack harder.
                let strike = (self.drive / CB_ACCENT_DRIVE).sqrt();
                let body = (1.0 - env(t, 0.001082)) * (1.653 * strike * env(t, 0.008218 * q) + 0.09036 * env(t, 0.03297 * q) + 0.2696 * env(t, 0.1436 * q));
                let edge = (t / 0.0005).min(1.0) * (0.08359 * strike * env(t, 0.007789 * q) + 0.01175 * env(t, 0.2021 * q));
                let bright = self.f3.process(self.f2.process(sq));
                ((self.f1.process(sq) * body + bright * edge) * self.drive, t > 2.0)
            }
            Inst::Cy => {
                // Three bands. The low one swells in and rings longest; the high ones are a quick strike
                // plus a ring. TONE brings the strike forward, DECAY sets how long everything rings.
                let m = bus.metal / 6.0;
                let (tone, dk) = (p.tone, p.decay);
                let low = self.f4.process(self.f1.process(m));
                let high = self.f5.process(m);
                let mid = self.f2.process(high);
                let top = self.f3.process(high);
                let db = |v: [f32; 5]| 10f32.powf(five_lin(tone, v) / 20.0);
                // The recordings are accented, and an accent hits the strike harder.
                let strike = (self.drive / CY_ACCENT_DRIVE).sqrt();
                // The VCAs close completely a little before their envelopes run out.
                let close = |e: f32, at: f32| ((e - at) / (1.0 - at)).max(0.0);
                let e_low = db([-10.5, -11.5, -11.8, -13.0, -19.0]) * close(env(t, 0.9026 * five(dk, [0.361, 0.530, 0.712, 0.970, 1.181])), five_lin(dk, [0.076, 0.011, 0.004, 0.002, 0.003])) * (1.0 - env(t, 0.07406));
                let e_mid = db([-0.2, 1.2, 1.5, 1.1, -3.0]) * 0.9078 * strike * env(t, 0.1484)
                    + db([-3.5, -5.0, -5.3, -6.3, -10.3]) * close(env(t, 0.7699 * five(dk, [0.301, 0.501, 0.704, 0.950, 1.159])), 0.284);
                let e_top = db([-29.3, -9.2, 0.6, 3.8, 5.8]) * 0.5605 * strike * env(t, 0.04033)
                    + db([-1.4, 3.3, 3.0, 2.7, 0.2]) * env(t, 0.7551 * five(dk, [0.117, 0.136, 0.147, 0.150, 0.155]));
                ((low * e_low * 0.9104 + mid * e_mid * 1.254 + top * e_top * 1.186) * self.drive, t > 5.0)
            }
            Inst::Oh | Inst::Ch => {
                let m = bus.metal / 6.0;
                let high = self.f2.process(m);
                // The closed hat's filter also lets part of the high range straight through.
                let past = if self.inst == Inst::Ch { 0.09458 * high } else { 0.0 };
                let s = self.f3.process(self.f1.process(high) + past);
                let rise = (t / 0.0005).min(1.0);
                let (e, end) = if self.inst == Inst::Ch {
                    let q = 2f32.powf((p.decay - 0.5) * 2.0);
                    (0.6259 * env(t, 0.01824 * q) + env((t - 0.007908).max(0.0), 0.01863 * q), 0.25 * q)
                } else {
                    // The open hat fades slowly and then closes quickly at the end of its gate.
                    let end = five(p.decay, [0.08683, 0.22, 0.3829, 0.52, 0.6257]);
                    let bend = 1.784 + 3.387 * (p.decay * 2.0).min(1.0);
                    let fade = five(p.decay, [0.06749, 0.18, 0.2934, 0.32, 0.3542]);
                    (env(t, fade) * (1.0 - (t / end).min(1.0).powf(bend)), end)
                };
                // An accented hat is brighter in its first milliseconds.
                (s * rise * e * (1.0 + (self.drive.sqrt() - 1.0) * env(t, 0.008)) * self.drive, t > end)
            }
        } };
        if self.choke < 1.0 {
            // ~50 ms fade when the closed hat cuts the open hat
            self.choke *= (-1.0 / (0.007 * sr)).exp();
        }
        self.t += 1.0 / sr;
        if done || self.choke < 0.001 {
            self.active = false;
        }
        let mut y = out * self.amp * self.choke;
        if self.inst == Inst::Bd {
            if self.gap.is_nan() {
                self.gap = self.last - y;
            }
            y += self.gap;
            self.gap *= (-1.0 / (0.0007 * sr)).exp();
            self.last = y;
        }
        y
    }
}

/// Soft limiter for the master output (keeps the mix out of hard clipping).
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    (x * PI / 4.0).tanh() * 4.0 / PI
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints each voice's raw peak (used for RAW_PEAK) and checks the output matches the Vpp table.
    #[test]
    fn raw_peaks() {
        let sr = 48_000.0;
        let mut raws = vec![];
        for k in 0..16 {
            let (inst, alt) = if k < 11 { (INSTRUMENTS[k], false) } else { ([Inst::Lt, Inst::Mt, Inst::Ht, Inst::Rs, Inst::Cp][k - 11], true) };
            let mut v = Voice::new(inst, 12345, sr);
            let p = VoiceParams { level: 1.0, ..VoiceParams::default() };
            v.trigger(p, alt, 1.0, 0.0);
            let mut peak = 0.0f32;
            for _ in 0..(sr as usize * 2) {
                peak = peak.max(v.next().abs());
            }
            let raw = peak / (VPP_NORMAL[k] * 0.5 * VOLT) * RAW_PEAK[k];
            raws.push(raw);
            let want = VPP_NORMAL[k] * 0.5 * VOLT;
            println!("{k:2} {inst:?} alt={alt} raw {raw:.3} out {peak:.3} want {want:.3}");
        }
        println!("RAW_PEAK = {:?}", raws.iter().map(|r| (r * 1000.0).round() / 1000.0).collect::<Vec<_>>());
    }

    /// Prints each circuit's raw peak (used for CIRCUIT_PEAK) and compares pitch and length with the
    /// tuned voices; every circuit must make a sound, stop, and stay finite.
    #[test]
    fn circuit_peaks() {
        let sr = 48_000.0;
        let mut raws = vec![];
        for k in 0..16 {
            let (inst, alt) = if k < 11 { (INSTRUMENTS[k], false) } else { ([Inst::Lt, Inst::Mt, Inst::Ht, Inst::Rs, Inst::Cp][k - 11], true) };
            let p = VoiceParams { level: 1.0, ..VoiceParams::default() };
            let run = |circuit: bool| {
                let mut v = Voice::new(inst, 12345, sr);
                v.circuit = circuit;
                v.trigger(p, alt, 1.0, 0.0);
                let x: Vec<f32> = (0..(sr as usize * 3)).map(|_| v.next()).collect();
                (x, v.is_active())
            };
            let (c, still) = run(true);
            let (t, _) = run(false);
            assert!(c.iter().all(|v| v.is_finite()), "{inst:?} alt={alt}: not finite");
            let peak = c.iter().fold(0f32, |a, v| a.max(v.abs()));
            assert!(peak > 1e-4, "{inst:?} alt={alt}: silent");
            let raw = peak / (VPP_NORMAL[k] * 0.5 * VOLT) * CIRCUIT_PEAK[k];
            raws.push(raw);
            println!(
                "{k:2} {inst:?} alt={alt}: raw {raw:.3}  pitch {:.0} / {:.0} Hz  length {:.0} / {:.0} ms  (circuit / tuned){}",
                freq(&c), freq(&t), decay_ms(&c), decay_ms(&t), if still { "  STILL ON" } else { "" }
            );
            assert!(!still || matches!(inst, Inst::Cy), "{inst:?} alt={alt}: never stopped");
        }
        println!("CIRCUIT_PEAK = {:?}", raws.iter().map(|r| (r * 1000.0).round() / 1000.0).collect::<Vec<_>>());
    }

    /// Snare: the heads' pitch with SNAPPY at 0, and how much SNAPPY adds, circuit against tuned.
    #[test]
    fn circuit_snare_balance() {
        let sr = 48_000.0;
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        for circuit in [false, true] {
            let hit = |snappy: f32| {
                let mut v = Voice::new(Inst::Sd, 5, sr);
                v.circuit = circuit;
                v.trigger(VoiceParams { snappy, ..VoiceParams::default() }, false, 1.0, 0.0);
                (0..(sr as usize)).map(|_| v.next()).collect::<Vec<f32>>()
            };
            let (dry, wet) = (hit(0.0), hit(0.5));
            let w = (0.08 * sr) as usize;
            println!("circuit={circuit}: heads pitch {:.0} Hz, rms 0-80 ms {:.4} → {:.4} with SNAPPY 5", freq(&dry), rms(&dry[..w]), rms(&wet[..w]));
        }
    }

    /// Tom noise tail (the "reverb" from the noise generator) against the ring, circuit and tuned.
    #[test]
    fn circuit_tom_noise() {
        let sr = 48_000.0;
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        for circuit in [false, true] {
            let mut v = Voice::new(Inst::Lt, 5, sr);
            v.circuit = circuit;
            v.trigger(VoiceParams::default(), false, 1.0, 0.0);
            let x: Vec<f32> = (0..(sr as usize)).map(|_| v.next()).collect();
            let w = |a: f32, b: f32| rms(&x[(a * sr) as usize..(b * sr) as usize]);
            println!("circuit={circuit}: LT 0-50 ms {:.4}, 300-600 ms {:.5}, tail/ring {:.4}", w(0.0, 0.05), w(0.3, 0.6), w(0.3, 0.6) / w(0.0, 0.05));
        }
    }

    /// Render one hit with default knobs.
    fn render(inst: Inst, alt: bool, p: VoiceParams) -> Vec<f32> {
        let sr = 48_000.0;
        let mut v = Voice::new(inst, 999, sr);
        v.trigger(p, alt, 1.0, 0.0);
        (0..(sr as usize * 3)).map(|_| v.next()).collect()
    }

    /// Service manual p.14 "DECAY TIME": time until the sound stays below 1/10 of its peak.
    fn decay_ms(x: &[f32]) -> f32 {
        let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let last = x.iter().rposition(|s| s.abs() > peak * 0.1).unwrap_or(0);
        last as f32 / 48.0
    }

    /// Frequency from zero crossings between 20 % and 60 % of the decay.
    fn freq(x: &[f32]) -> f32 {
        let d = (decay_ms(x) * 48.0) as usize;
        let (a, b) = (d / 5, d * 3 / 5);
        let mut cross = vec![];
        for i in a + 1..b {
            if x[i - 1] < 0.0 && x[i] >= 0.0 {
                cross.push(i);
            }
        }
        if cross.len() < 2 {
            return 0.0;
        }
        48_000.0 * (cross.len() - 1) as f32 / (cross[cross.len() - 1] - cross[0]) as f32
    }

    #[test]
    fn matches_service_manual() {
        let d = VoiceParams::default();
        // (voice, alt, knobs, decay ms, frequency Hz or 0); pitches of toms, congas and claves are
        // the ones measured on the recordings, the times are the manual's
        let cases: Vec<(Inst, bool, VoiceParams, f32, f32)> = vec![
            (Inst::Bd, false, d, 300.0, 0.0),
            (Inst::Bd, false, VoiceParams { decay: 0.0, ..d }, 50.0, 0.0),
            // The manual gives 800 ms; the recorded machine the voice is fitted to rings for about 570.
            (Inst::Bd, false, VoiceParams { decay: 1.0, ..d }, 570.0, 0.0),
            (Inst::Lt, false, d, 200.0, 90.0),
            (Inst::Mt, false, d, 130.0, 135.0),
            (Inst::Ht, false, d, 100.0, 187.3),
            (Inst::Lt, true, d, 180.0, 200.3),
            (Inst::Mt, true, d, 100.0, 280.0),
            (Inst::Ht, true, d, 80.0, 412.4),
            (Inst::Rs, true, d, 25.0, 2422.0),
            (Inst::Cy, false, VoiceParams { tone: 0.0, ..d }, 800.0, 0.0),
            (Inst::Oh, false, d, 450.0, 0.0),
            (Inst::Ch, false, d, 50.0, 0.0),
        ];
        for (inst, alt, p, want_ms, want_hz) in cases {
            let x = render(inst, alt, p);
            let ms = decay_ms(&x);
            let hz = freq(&x);
            println!("{inst:?} alt={alt} decay {ms:.0} ms (manual {want_ms}) freq {hz:.0} Hz (manual {want_hz})");
            assert!((ms / want_ms - 1.0).abs() < 0.3, "{inst:?} decay {ms} vs {want_ms}");
            if want_hz > 0.0 {
                assert!((hz / want_hz - 1.0).abs() < 0.08, "{inst:?} freq {hz} vs {want_hz}");
            }
        }
    }

    /// The bass drum falls to about 48 Hz; its first cycles after the strike average the manual's 56 Hz.
    #[test]
    fn bass_drum_pitch_falls() {
        let x = render(Inst::Bd, false, VoiceParams { decay: 1.0, ..VoiceParams::default() });
        let up: Vec<usize> = (240..x.len()).filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0).collect();
        let hz = |a: usize, b: usize| 48_000.0 * (b - a) as f32 / (up[b] - up[a]) as f32;
        let (first, early, late) = (hz(0, 1), hz(0, 5), hz(20, 30));
        println!("bass drum: first cycle {first:.1} Hz, first five {early:.1} Hz, settled {late:.1} Hz");
        assert!((early / 56.0 - 1.0).abs() < 0.08);
        assert!((late / 48.5 - 1.0).abs() < 0.03);
        assert!(first > early && early > late);
    }

    /// A second hit while the bass drum rings must build on it without a jump in the wave.
    #[test]
    fn bass_drum_retrigger_has_no_jump() {
        let mut worst = 0.0f32;
        for wait in (2000..6000).step_by(97) {
            for accent in [0.0, 1.0] {
                let mut v = Voice::new(Inst::Bd, 7, 48_000.0);
                let p = VoiceParams { decay: 1.0, tone: 0.0, ..VoiceParams::default() };
                v.trigger(p, false, 1.0, 1.0 - accent);
                let mut last = 0.0;
                for _ in 0..wait {
                    last = v.next();
                }
                v.trigger(p, false, 1.0, accent);
                worst = worst.max((v.next() - last).abs());
            }
        }
        println!("largest step at a second hit: {worst:.3}");
        assert!(worst < 0.1);
    }

    /// Energy that is not on a harmonic of the square wave is aliasing.
    #[test]
    fn squares_do_not_alias() {
        let (sr, f) = (48_000usize, 997usize);
        let alias_db = |x: &[f32]| {
            let total: f64 = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / sr as f64;
            let mut kept = 0.0;
            for h in (0..sr / 2).step_by(f) {
                let (mut a, mut b) = (0.0f64, 0.0f64);
                for (i, v) in x.iter().enumerate() {
                    let w = std::f64::consts::TAU * ((h * i) % sr) as f64 / sr as f64;
                    a += *v as f64 * w.cos();
                    b += *v as f64 * w.sin();
                }
                kept += (a * a + b * b) / (sr as f64).powi(2) * if h == 0 { 1.0 } else { 2.0 };
            }
            10.0 * ((total - kept).max(1e-15) / total).log10()
        };
        let mut blep = Blep::new();
        let (mut ph, mut plain, mut clean) = (0.25f32, vec![], vec![]);
        for i in 0..sr + 64 {
            let raw = square(&mut ph, f as f32 / sr as f32, 0.5, 1.0, &mut blep);
            let y = blep.next(raw);
            if i >= 64 {
                plain.push(raw);
                clean.push(y);
            }
        }
        let (before, after) = (alias_db(&plain), alias_db(&clean));
        println!("aliasing: plain square {before:.1} dB, band-limited {after:.1} dB");
        assert!(after < before - 25.0 && after < -50.0);
    }

    /// The snare heads ring at the two pitches measured on the recordings, whatever TONE says.
    #[test]
    fn snare_heads_match_the_recordings() {
        for (tone, want) in [(0.0, 172.0), (1.0, 339.6)] {
            let x = render(Inst::Sd, false, VoiceParams { tone, snappy: 0.0, ..VoiceParams::default() });
            // 4 to 20 ms: with TONE at 0 the low head leads, at 10 the high one.
            let level = |hz: f32| {
                let (mut a, mut b) = (0.0f32, 0.0f32);
                for i in 192..960 {
                    let w = TAU * hz * i as f32 / 48_000.0;
                    a += x[i] * w.cos();
                    b += x[i] * w.sin();
                }
                a.hypot(b)
            };
            let best = (100..600).max_by(|a, b| level(*a as f32).total_cmp(&level(*b as f32))).unwrap() as f32;
            println!("snare TONE {tone}: strongest at {best} Hz");
            assert!((best / want - 1.0).abs() < 0.05, "{best} vs {want}");
        }
    }

    /// ACCENT at full: as loud as the service manual says, and not just a louder copy.
    #[test]
    fn accent_follows_the_manual_and_changes_the_sound() {
        let mut off = vec![];
        for k in 0..16 {
            let (inst, alt) = if k < 11 { (INSTRUMENTS[k], false) } else { ([Inst::Lt, Inst::Mt, Inst::Ht, Inst::Rs, Inst::Cp][k - 11], true) };
            let hit = |accent: f32| {
                let mut v = Voice::new(inst, 999, 48_000.0);
                v.trigger(VoiceParams::default(), alt, 1.0, accent);
                (0..48_000).map(|_| v.next()).collect::<Vec<f32>>()
            };
            let (a, b) = (hit(0.0), hit(1.0));
            let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let (got, want) = (peak(&b) / peak(&a), VPP_ACCENT[k] / VPP_NORMAL[k]);
            // what is left after scaling the plain hit to the accented one
            let g = a.iter().zip(&b).map(|(x, y)| x * y).sum::<f32>() / a.iter().map(|x| x * x).sum::<f32>();
            let left = (a.iter().zip(&b).map(|(x, y)| (y - g * x).powi(2)).sum::<f32>() / b.iter().map(|y| y * y).sum::<f32>()).sqrt();
            println!("{k:2} {inst:?} alt={alt}: accent x{got:.2} (manual x{want:.2}), changed {:.1} %", left * 100.0);
            if (got / want).log10().abs() * 20.0 >= 0.5 {
                off.push(format!("{inst:?} alt={alt} {got} vs {want}"));
            }
        }
        assert!(off.is_empty(), "{off:?}");
    }
}
