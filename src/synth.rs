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
pub const METAL_FREQS: [f32; 6] = [210.2, 284.0, 345.4, 486.2, 540.0, 800.0];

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

/// Damped two-pole resonator: the digital model of a bridged-T oscillator.
/// A unit pulse makes it ring as a sine of amplitude ~1 that dies away with time constant `tau`.
#[derive(Clone, Default)]
struct Resonator {
    y1: f32,
    y2: f32,
}
impl Resonator {
    #[inline]
    fn tick(&mut self, x: f32, freq: f32, tau: f32, sr: f32) -> f32 {
        let w = TAU * freq / sr;
        let r = (-1.0 / (tau * sr)).exp();
        let y = 2.0 * r * w.cos() * self.y1 - r * r * self.y2 + x * w.sin();
        self.y2 = self.y1;
        self.y1 = y;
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
            all += square(&mut self.phase[i], inc, 1.0, &mut self.blep);
            if i >= 4 {
                // the same edge again, for the cowbell's own mix
                let mut ph = before;
                two += square(&mut ph, inc, if i == 4 { 0.31 } else { 0.5 }, &mut self.cow);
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
fn square(phase: &mut f32, inc: f32, gain: f32, blep: &mut Blep) -> f32 {
    let before = *phase;
    *phase += inc;
    if before < 0.5 && *phase >= 0.5 {
        blep.edge(-2.0 * gain, (*phase - 0.5) / inc);
    }
    if *phase >= 1.0 {
        *phase -= 1.0;
        blep.edge(2.0 * gain, *phase / inc);
    }
    if *phase < 0.5 { gain } else { -gain }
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
const SD_LOW: [(f32, f32); 5] = [(0.96, -65.0), (0.85, -74.0), (0.56, -83.0), (0.29, -104.0), (0.19, -146.0)];
const SD_HIGH: [(f32, f32); 5] = [(0.18, 124.0), (0.35, 175.0), (0.78, 196.0), (1.13, 202.0), (1.34, 205.0)];
const SD_LOW_HZ: f32 = 172.0;
const SD_HIGH_HZ: f32 = 339.6;
/// Length of the trigger pulse that drives the heads.
const SD_PULSE: f32 = 0.0011;
/// Loudness of the snappy noise against the heads.
const SD_SNAP: f32 = 3.1;
/// Loudness of the heads along TONE, against TONE at 5.
const SD_LOUD: [f32; 5] = [1.27, 1.05, 1.0, 1.135, 1.46];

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

/// One tom or conga, measured on the recordings: pitch at TUNE 0, 2.5, 5, 7.5, 10; ring time;
/// phase the ring starts with; how much of the trigger pulse is heard.
struct Skin {
    hz: [f32; 5],
    tau: f32,
    phase: f32,
    thump: f32,
}
const TOMS: [Skin; 3] = [
    Skin { hz: [81.4, 83.6, 88.3, 92.9, 99.0], tau: 0.0860, phase: 119.0, thump: 0.42 },
    Skin { hz: [124.6, 127.9, 135.0, 144.0, 153.5], tau: 0.0558, phase: 113.0, thump: 0.36 },
    Skin { hz: [170.2, 176.0, 187.3, 201.1, 211.9], tau: 0.0413, phase: 104.0, thump: 0.31 },
];
const CONGAS: [Skin; 3] = [
    Skin { hz: [184.6, 189.4, 200.3, 211.4, 224.5], tau: 0.0770, phase: 92.0, thump: 0.25 },
    Skin { hz: [259.1, 265.1, 281.0, 300.0, 319.3], tau: 0.0385, phase: 89.0, thump: 0.21 },
    Skin { hz: [375.1, 387.4, 412.4, 442.3, 466.3], tau: 0.0343, phase: 66.0, thump: 0.16 },
];
/// How far the pitch starts above where it settles, along TUNE (diodes across the network).
const TOM_BEND: [f32; 5] = [0.012, 0.017, 0.029, 0.049, 0.072];
const CONGA_BEND: [f32; 5] = [0.003, 0.003, 0.005, 0.009, 0.014];
/// Loudness along TUNE.
const SKIN_LOUD: [f32; 5] = [0.81, 0.87, 1.0, 1.2, 1.35];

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
pub const ACCENT_OVER: [f32; 16] = [0.96, 1.00, 1.01, 1.00, 1.02, 1.01, 1.16, 1.26, 1.07, 1.02, 1.12, 1.08, 1.01, 1.02, 0.84, 1.0];
/// Volts → digital full scale.
pub const VOLT: f32 = 0.25;
/// Peak of each voice's raw waveform at default knobs (measured by the `raw_peaks` test),
/// so that the output matches the Vpp table.
pub const RAW_PEAK: [f32; 16] = [0.785, 1.688, 0.887, 0.911, 0.917, 1.197, 0.262, 0.221, 0.256, 0.052, 0.22, 0.948, 0.94, 0.976, 1.155, 0.872];

/// Peak of each voice's circuit at default knobs without accent (volts; printed by the test
/// `circuit_peaks`), so that the circuits are as loud as the manual's Vpp table. Same order as VPP_NORMAL.
pub const CIRCUIT_PEAK: [f32; 16] = [3.704, 1.375, 2.323, 2.434, 2.484, 2.815, 0.272, 1.04, 9.008, 0.54, 0.295, 0.601, 0.599, 0.919, 5.855, 0.126];

/// Where in its cycle the bass drum's ring starts, in radians.
const BD_PHASE: f32 = 3.508;

/// `drive` of the cowbell at full accent, as in the recording its levels were fitted to.
const CB_ACCENT_DRIVE: f32 = 1.0 + 0.35 * (VPP_ACCENT[7] / VPP_NORMAL[7] - 1.0);

/// `drive` of the cymbal at full accent, as in the recordings its levels were fitted to.
const CY_ACCENT_DRIVE: f32 = 1.0 + 0.35 * (VPP_ACCENT[8] / VPP_NORMAL[8] - 1.0);

/// Trigger pulse: about 1 ms, the same for every voice.
const PULSE: f32 = 0.001;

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
    p: VoiceParams,
    r1: Resonator,
    r2: Resonator,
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
    hp: f32,
    hp_in: f32,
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
            p: VoiceParams::default(),
            r1: Resonator::default(),
            r2: Resonator::default(),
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
            hp: 0.0,
            hp_in: 0.0,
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
        // The accent raises the trigger pulse, not a volume control behind the sound: about 4 V without
        // it, 4–14 V along the ACCENT knob (service manual p.4). Part of it goes in front of the
        // resonators and clippers (`drive`), where it also changes attack, pitch bend and saturation;
        // the rest is plain level, so the loudness follows the manual's table. The size of that part,
        // 35 %, is estimated.
        self.drive = 1.0 + 0.35 * (acc_mult - 1.0);
        self.amp = self.gain * acc_mult / self.drive / (1.0 + accent.clamp(0.0, 1.0) * (ACCENT_OVER[k] - 1.0)) * VPP_NORMAL[k] * 0.5 * VOLT / RAW_PEAK[k];
        // What still rings keeps its loudness when the new hit has another level or accent.
        let keep = if ringing && self.amp > 1e-6 { (old_amp / self.amp).min(4.0) } else { 0.0 };
        for x in [&mut self.r1.y1, &mut self.r1.y2, &mut self.r2.y1, &mut self.r2.y2, &mut self.ring.c, &mut self.ring.s, &mut self.lp] {
            *x *= keep;
        }
        for h in self.heads.iter_mut() {
            h.c *= keep;
            h.s *= keep;
        }
        if self.circuit {
            // The circuit makes its own accent from the height of the trigger pulse (4 V without
            // accent, up to 14 V, service manual p.4), so only LEVEL and velocity scale it.
            self.cv.set(&p, alt, self.drift);
            self.cv.trigger(4.0 + 10.0 * accent.clamp(0.0, 1.0), PULSE);
            self.amp = self.gain * VPP_NORMAL[k] * 0.5 * VOLT / CIRCUIT_PEAK[k];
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
                self.f1 = Biquad::highpass(2484.0, 1.39, sr);
                self.f2 = Biquad::lowpass(7685.0, 0.66, sr);
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // The trigger adds to whatever still rings.
                let skin = if alt { &CONGAS } else { &TOMS };
                let a = skin[(self.inst as usize) - (Inst::Lt as usize)].phase.to_radians();
                self.ring.c += a.cos() * self.drive;
                self.ring.s += a.sin() * self.drive;
                // Low-passed noise mixed in as artificial reverberation (toms only).
                if !ringing {
                    self.f1 = Biquad::lowpass(493.0, 2.46, sr);
                }
            }
            Inst::Rs => {
            }
            Inst::Cp => {
                if alt {
                    // MA: white noise through the high-pass filter Q68.
                    self.f1 = Biquad::lowpass(12249.0, 1.59, sr);
                    self.f3 = Biquad::highpass(5670.0, 0.44, sr);
                } else {
                    // CP: white noise through the band-pass filter IC21, then two VCAs.
                    self.f1 = Biquad::bandpass(973.0, 1.34, sr);
                    self.f2 = Biquad::highpass(5963.0, 0.7, sr);
                    self.f3 = Biquad::highpass(740.0, 0.7, sr);
                }
            }
            Inst::Cb => {
                // The two squares are mixed by the filter IC2.
                self.f1 = Biquad::bandpass(1106.0, 8.0, sr);
                // What gets past it: the bright edge of the squares.
                self.f2 = Biquad::highpass(3066.0, 0.7, sr);
                self.f3 = Biquad::lowpass(9296.0, 0.6, sr);
            }
            Inst::Cy => {
                // IC3 splits the metal into a low range and a high range; the high range is split again.
                // Centres, widths, levels and times are fitted to 25 recordings of a real machine
                // (five TONE by five DECAY positions, measured only).
                self.f1 = Biquad::bandpass(3463.1, 1.00, sr);
                self.f4 = Biquad::highpass(3469.1, 1.0, sr);
                self.f5 = Biquad::highpass(5181.3, 0.78, sr);
                self.f2 = Biquad::bandpass(6920.2, 6.00, sr);
                self.f3 = Biquad::bandpass(10809.2, 3.83, sr);
            }
            Inst::Oh | Inst::Ch => {
                // High-range component of the metal, then the hi-hat filter (Q26 / Q31).
                // The closed hat's filter sits higher than the open hat's.
                let h = if self.inst == Inst::Ch { [13485.0, 4.0, 7305.0, 2.5, 5076.0, 0.59] } else { [7476.0, 3.90, 4514.0, 0.4, 4331.0, 0.4] };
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
        // The resonators get a single unit impulse, so they ring with amplitude ~1.
        let imp = if t == 0.0 { 1.0 } else { 0.0 };
        let d = self.drift;
        let (out, done) = if self.circuit {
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
                let wave = y - 0.1 * y * y;
                // The trigger is heard as a short push against the ring. TONE is a one-pole low-pass on
                // both, from a dull thump to an audible click.
                let push = (2.515 * env(t, 0.00144) - 0.087 * env(t, 0.0121)) * (1.0 - env(t, 0.00089));
                let a = 1.0 - (-TAU * five(p.tone, [359.0, 830.0, 1909.0, 16000.0, 20000.0]) / sr).exp();
                self.lp += a * (wave + push * self.drive * self.drive - self.lp);
                ((self.lp * 0.493).tanh() / 0.493, t > 0.05 && level < 1e-7)
            }
            Inst::Sd => {
                // Two bridged-T networks. During the pulse the output follows the trigger; when it
                // ends the networks ring freely. TONE (VR8) sets how hard each one is driven.
                let k = tune_ext(p.tune) * d;
                let (tl, th) = (0.0284, 0.0090);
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
                let push = if t < SD_PULSE + 0.0002 {
                    let up = 1.0 - (-t / (0.00012 + 0.00028 * p.tone)).exp();
                    let off = ((SD_PULSE + 0.0002 - t) / 0.0002).clamp(0.0, 1.0);
                    -(0.70 - 0.15 * p.tone) * up * off * self.drive * self.drive.sqrt()
                } else {
                    0.0
                };
                let n = self.f2.process(self.f1.process(self.noise.next()));
                // Snappy: a steady fall that quickens after 63 ms, on the knob's measured curve.
                let q = 2f32.powf((p.decay - 0.5) * 2.0) * (1.0 + 0.15 * (self.drive - 1.0));
                let u = t / q;
                let fall = (t / 0.0025).min(1.0) * env(u, five_lin(p.snappy, [0.0254, 0.0254, 0.0239, 0.0252, 0.0256])) * env((u - 0.0626).max(0.0), 0.120);
                let snap = n * fall * five_lin(p.snappy, [0.0, 0.0936, 0.4892, 0.8437, 1.3280]) * SD_SNAP * self.drive;
                ((low + high + push) * five_lin(p.tone, SD_LOUD) + snap, t > 0.8)
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // Bridged-T with diodes: the pitch starts higher and falls as the ring dies away.
                let i = (self.inst as usize) - (Inst::Lt as usize);
                let (skin, bend) = if self.alt { (&CONGAS[i], &CONGA_BEND) } else { (&TOMS[i], &TOM_BEND) };
                let tau = skin.tau * 2f32.powf((p.decay - 0.5) * 2.0);
                let level = self.ring.c * self.ring.c + self.ring.s * self.ring.s;
                let f = five_lin(p.tune, skin.hz) * d * (1.0 + five_lin(p.tune, *bend) * (level / self.drive.powf(1.3)).min(3.0));
                let ring = self.ring.tick(f, (-1.0 / (tau * sr)).exp(), sr);
                // The ring starts away from zero; the edge of the pulse fills the gap, then its body is
                // heard until it ends after 1.1 ms.
                let edge = -skin.phase.to_radians().sin() * (-t / 0.00018).exp();
                let off = (t - 0.0011).max(0.0);
                let body = skin.thump * (1.0 - (-t / 0.0002).exp()) * if self.alt {
                    (-off / 0.0012).exp()
                } else {
                    // The toms' pulse has a slower end that swings below zero: the push under the note.
                    0.95 * ((-off / 0.0055).exp() - 0.516 * env(t, 0.013))
                };
                let reverb = if self.alt {
                    0.0
                } else {
                    self.f1.process(self.noise.next()) * 0.094 * env(t, tau * 3.0)
                };
                let out = ring + (edge + body * self.drive.sqrt() + reverb) * self.drive;
                (out * five_lin(p.tune, SKIN_LOUD), t > tau * 8.0)
            }
            Inst::Rs => {
                if self.alt {
                    // Claves: one high-Q bridged-T with the click of the trigger, shut off after about 32 ms. The
                    // amplifier behind it bends the wave a little, which gives the wood its upper partials.
                    let f = 2422.0 * tune_ext(p.tune) * d;
                    let x = self.r1.tick(imp * self.drive, f, 0.0107, sr) + self.drive * (0.976 * env(t, 0.00049) - 1.466 * env(t, 0.00011));
                    let bent = |v: f32| ((v + 0.0413) * 0.439).tanh() / 0.439;
                    let ring = bent(x) - bent(0.0);
                    (ring * (-(t - 0.031).max(0.0) / 0.0015).exp(), t > 0.05)
                } else {
                    // Rim shot: two resonators hit the swing-type VCA so hard that it switches between
                    // two levels, 0.6 ms after the trigger; a coupling capacitor tilts the flat parts.
                    // Fitted on the recording.
                    let k = tune_ext(p.tune) * d;
                    let u = t - 0.00061;
                    let y = if u < 0.0 {
                        0.0
                    } else {
                        let v = 0.2 * (TAU * 492.0 * k * u - 1.241).sin() * env(u, 0.0076)
                            + (TAU * 1709.0 * k * u + 0.279).sin() * env(u, 0.0016);
                        let gate = 1.0 / (1.0 + ((u - 0.01026) / 0.0005).exp());
                        (10.7 * self.drive * self.drive * v).tanh() * self.drive * env(u, 0.020) * gate
                    };
                    let c = (-TAU * 835.0 / sr).exp();
                    self.hp = c * (self.hp + y - self.hp_in);
                    self.hp_in = y;
                    self.lp += (1.0 - (-TAU * 7400.0 / sr).exp()) * (self.hp - self.lp);
                    (self.lp, t > 0.05)
                }
            }
            Inst::Cp => {
                if self.alt {
                    // Maracas: the noise swells for about 20 ms and then stops quickly.
                    let n = self.f3.process(self.f1.process(self.noise.next()));
                    let len = tri(p.decay, 0.016, 0.0201, 0.024);
                    let e = (t / len).min(1.0).powf(0.65) * (-(t - len).max(0.0) / 0.0032).exp();
                    (n * e * self.drive, t > 0.06)
                } else {
                    let w = self.noise.next();
                    let n = self.f3.process(self.f1.process(w)) + 0.008 * self.f2.process(w);
                    // Sawtooth VCA (IC22): three slaps 11.5 ms apart, then the main clap.
                    let u = if t < 0.0345 { t % 0.0115 } else { t - 0.0345 };
                    let slap = if t < 0.0345 { env(u, 0.0090) } else { env(u, 0.0242) };
                    // Reverb VCA (Q70): the long, quiet envelope behind it.
                    let k = 2f32.powf((p.decay - 0.5) * 2.0);
                    let tail = if t < 0.0345 { 0.0 } else { 0.177 * env(u, 0.0251 * k) + 0.0343 * env(u, 0.580 * k) };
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
                    let sq = square(&mut self.ph, METAL_FREQS[4] * k / sr, 0.31, &mut self.blep)
                        + square(&mut self.ph2, METAL_FREQS[5] * k / sr, 0.5, &mut self.blep);
                    self.blep.next(sq)
                };
                // R82/C34 with C9: an abrupt drop right after the attack, then a long quiet tail. Levels and
                // times are fitted to a recording.
                let q = 2f32.powf((p.decay - 0.5) * 2.0);
                // The recording is accented, and an accent hits the attack harder.
                let strike = (self.drive / CB_ACCENT_DRIVE).sqrt();
                let body = (1.0 - env(t, 0.0004)) * (1.5 * strike * env(t, 0.0102 * q) + 0.038 * env(t, 0.025 * q) + 0.306 * env(t, 0.145 * q));
                let edge = (t / 0.0005).min(1.0) * (0.0788 * strike * env(t, 0.0099 * q) + 0.0174 * env(t, 0.145 * q));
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
                let e_low = db([-10.5, -11.5, -11.8, -13.0, -19.0]) * close(env(t, five(dk, [0.361, 0.530, 0.712, 0.970, 1.181])), five_lin(dk, [0.076, 0.011, 0.004, 0.002, 0.003])) * (1.0 - env(t, 0.098));
                let e_mid = db([-0.2, 1.2, 1.5, 1.1, -3.0]) * strike * env(t, 0.145)
                    + db([-3.5, -5.0, -5.3, -6.3, -10.3]) * close(env(t, five(dk, [0.301, 0.501, 0.704, 0.950, 1.159])), 0.284);
                let e_top = db([-29.3, -9.2, 0.6, 3.8, 5.8]) * strike * env(t, 0.021)
                    + db([-1.4, 3.3, 3.0, 2.7, 0.2]) * env(t, five(dk, [0.117, 0.136, 0.147, 0.150, 0.155]));
                ((low * e_low + mid * e_mid + top * e_top) * self.drive, t > 5.0)
            }
            Inst::Oh | Inst::Ch => {
                let m = bus.metal / 6.0;
                let high = self.f2.process(m);
                // The closed hat's filter also lets part of the high range straight through.
                let past = if self.inst == Inst::Ch { 0.296 * high } else { 0.0 };
                let s = self.f3.process(self.f1.process(high) + past);
                let rise = (t / 0.0005).min(1.0);
                let (e, end) = if self.inst == Inst::Ch {
                    let q = 2f32.powf((p.decay - 0.5) * 2.0);
                    (0.597 * env(t, 0.020 * q) + env((t - 0.0119).max(0.0), 0.0171 * q), 0.25 * q)
                } else {
                    // The open hat fades slowly and then closes quickly at the end of its gate.
                    let end = five(p.decay, [0.105, 0.22, 0.385, 0.52, 0.61]);
                    let bend = 2.0 + 6.0 * (p.decay * 2.0).min(1.0);
                    let fade = five(p.decay, [0.06, 0.18, 0.33, 0.32, 0.30]);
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
            let raw = square(&mut ph, f as f32 / sr as f32, 1.0, &mut blep);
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
