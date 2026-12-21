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

/// Six square-wave oscillators summed (the "metal" source).
#[derive(Clone)]
struct Metal {
    phase: [f32; 6],
    blep: Blep,
}
impl Metal {
    fn new() -> Self {
        Self { phase: [0.0; 6], blep: Blep::new() }
    }
    /// The oscillators never stop in the machine, so a hit finds them at any point of their cycle.
    fn scatter(&mut self, noise: &mut Noise) {
        for p in self.phase.iter_mut() {
            *p = (noise.unit() * 0.5 + 0.5).clamp(0.0, 0.999);
        }
    }
    #[inline]
    fn next(&mut self, sr: f32) -> f32 {
        let mut s = 0.0;
        for (p, f) in self.phase.iter_mut().zip(METAL_FREQS.iter()) {
            s += square(p, f / sr, 1.0, &mut self.blep);
        }
        self.blep.next(s)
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
/// Volts → digital full scale.
pub const VOLT: f32 = 0.25;
/// Peak of each voice's raw waveform at default knobs (measured by the `raw_peaks` test),
/// so that the output matches the Vpp table.
pub const RAW_PEAK: [f32; 16] = [0.954, 1.425, 0.984, 0.98, 0.967, 1.054, 0.313, 0.733, 0.421, 0.122, 0.139, 0.985, 0.982, 0.984, 0.99, 0.995];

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
    /// One-pole low-pass state (bass drum TONE).
    lp: f32,
    /// Last output, and the small gap a new hit has to close without a click (bass drum).
    last: f32,
    gap: f32,
    choke: f32,
    ph: f32,
    ph2: f32,
    /// Output scale for this hit: level, accent and the service-manual voltage of the voice.
    amp: f32,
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
            lp: 0.0,
            last: 0.0,
            gap: 0.0,
            choke: 1.0,
            ph: 0.0,
            ph2: 0.0,
            amp: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.active = false;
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
        self.drift = 1.0 + self.noise.unit() * 0.0025;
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
        self.amp = self.gain * acc_mult * VPP_NORMAL[k] * 0.5 * VOLT / RAW_PEAK[k];
        // What still rings keeps its loudness when the new hit has another level or accent.
        let keep = if ringing && self.amp > 1e-6 { (old_amp / self.amp).min(4.0) } else { 0.0 };
        for x in [&mut self.r1.y1, &mut self.r1.y2, &mut self.r2.y1, &mut self.r2.y2, &mut self.ring.c, &mut self.ring.s, &mut self.lp] {
            *x *= keep;
        }
        for h in self.heads.iter_mut() {
            h.c *= keep;
            h.s *= keep;
        }
        match self.inst {
            Inst::Bd => {
                // The trigger adds to the resonator; it is not reset, so fast hits interact.
                self.ring.c += 0.9;
                self.gap = if ringing { f32::NAN } else { 0.0 };
            }
            Inst::Sd => {
                // Snappy: white noise, high-passed. The heads are struck in `next`, when the pulse ends.
                self.struck = false;
                self.f1 = Biquad::highpass(2000.0, 0.8, sr);
                self.f2 = Biquad::lowpass(8500.0, 0.5, sr);
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // Pink-ish noise (low-passed white) mixed in as artificial reverberation.
                self.f1 = Biquad::lowpass(1500.0, 0.6, sr);
            }
            Inst::Rs => {
                self.f1 = Biquad::highpass(200.0, 0.7, sr);
            }
            Inst::Cp => {
                if alt {
                    // MA: white noise through the high-pass filter Q68.
                    self.f1 = Biquad::highpass(5000.0, 0.9, sr);
                } else {
                    // CP: white noise through the band-pass filter IC21, then two VCAs.
                    self.f1 = Biquad::bandpass(1150.0, 1.35, sr);
                    self.f3 = Biquad::lowpass(16000.0, 0.6, sr);
                }
            }
            Inst::Cb => {
                // The two squares are mixed by the filter IC2.
                self.f1 = Biquad::bandpass(880.0, 1.9, sr);
            }
            Inst::Cy => {
                // IC3 splits the metal into a low range and a high range; the high range is split again.
                self.f1 = Biquad::bandpass(3100.0, 2.0, sr);
                self.f2 = Biquad::bandpass(7100.0, 2.0, sr);
                self.f3 = Biquad::bandpass(11500.0, 1.8, sr);
                self.f5 = Biquad::highpass(4500.0, 0.8, sr);
                self.f4 = Biquad::highpass(2500.0, 1.0, sr);
            }
            Inst::Oh | Inst::Ch => {
                // High-range component of the metal, then the hi-hat filter (Q26 / Q31).
                // The closed hat's filter sits higher than the open hat's.
                let (centre, q, low) = if self.inst == Inst::Ch { (10500.0, 1.0, 8000.0) } else { (7300.0, 2.0, 6500.0) };
                self.f1 = Biquad::bandpass(centre, q, sr);
                self.f2 = Biquad::highpass(low, 0.7, sr);
            }
        }
    }

    /// Closing the hi-hat cuts the open hi-hat short.
    pub fn choke(&mut self) {
        if self.active {
            self.choke = self.choke.min(0.999);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let sr = self.sr;
        let t = self.t;
        let p = self.p;
        let pulse = if t < PULSE { 1.0 } else { 0.0 };
        // The resonators get a single unit impulse, so they ring with amplitude ~1.
        let imp = if t == 0.0 { 1.0 } else { 0.0 };
        let d = self.drift;
        let (out, done) = match self.inst {
            Inst::Bd => {
                // Bridged-T. While the trigger pulse is on (6 ms) it rings about three times higher.
                // Then the pitch falls from 63 Hz to 50 Hz as the ring gets quieter; the
                // service manual's 56 Hz is what the first cycles show.
                let k = tune_ext(p.tune) * d;
                let tau = five(p.decay, [0.012, 0.050, 0.155, 0.270, 0.430]);
                let level = (self.ring.c * self.ring.c + self.ring.s * self.ring.s) / 0.81;
                let f = if t < 0.006 { 166.0 } else { 50.0 * (1.0 + 0.29 * level.min(1.5) * env(t, 0.085)) };
                let decay = if t < 0.012 { 1.0 } else { (-1.0 / (tau * sr)).exp() };
                let y = self.ring.tick(f * k, decay, sr);
                // The transistor stage is not symmetrical: the lower half swings further.
                let wave = y - 0.1 * y * y;
                // TONE: a one-pole low-pass, from a dull thump to an audible click.
                let a = 1.0 - (-TAU * five(p.tone, [480.0, 560.0, 950.0, 2000.0, 7000.0]) / sr).exp();
                self.lp += a * (wave + pulse * 0.45 - self.lp);
                ((self.lp * 0.6).tanh() / 0.6, t > 0.05 && level < 1e-7)
            }
            Inst::Sd => {
                // Two bridged-T networks. During the pulse the output follows the trigger; when it
                // ends the networks ring freely. TONE (VR8) sets how hard each one is driven.
                let k = tune_ext(p.tune) * d;
                let (tl, th) = (0.0284, 0.0090);
                if !self.struck && t >= SD_PULSE {
                    self.struck = true;
                    let (c, s) = sd_kick(p.tone, &SD_LOW, SD_LOW_HZ, tl);
                    self.heads[0].c += c;
                    self.heads[0].s += s;
                    let (c, s) = sd_kick(p.tone, &SD_HIGH, SD_HIGH_HZ, th);
                    self.heads[1].c += c;
                    self.heads[1].s += s;
                }
                let low = self.heads[0].tick(SD_LOW_HZ * k, (-1.0 / (tl * sr)).exp(), sr);
                let high = self.heads[1].tick(SD_HIGH_HZ * k, (-1.0 / (th * sr)).exp(), sr);
                let push = if t < SD_PULSE + 0.0002 {
                    let up = 1.0 - (-t / (0.00012 + 0.00028 * p.tone)).exp();
                    let off = ((SD_PULSE + 0.0002 - t) / 0.0002).clamp(0.0, 1.0);
                    -(0.92 - 0.2 * p.tone) * up * off
                } else {
                    0.0
                };
                let n = self.f2.process(self.f1.process(self.noise.next()));
                // Snappy: a steady fall that quickens after 75 ms, on the knob's measured curve.
                let q = 2f32.powf((p.decay - 0.5) * 2.0);
                let u = t / q;
                let fall = (t / 0.0025).min(1.0) * env(u, five_lin(p.snappy, [0.028, 0.028, 0.030, 0.035, 0.041])) * env((u - 0.075).max(0.0), 0.060);
                let snap = n * fall * five_lin(p.snappy, [0.0, 0.045, 0.37, 0.69, 1.0]) * SD_SNAP;
                ((low + high + push) * five_lin(p.tone, SD_LOUD) + snap, t > 0.8)
            }
            Inst::Lt | Inst::Mt | Inst::Ht => {
                // Bridged-T with diodes: the pitch starts higher and falls as the ring dies away.
                let (lo, mid, hi, ms) = match (self.inst, self.alt) {
                    (Inst::Lt, false) => (80.0, 90.0, 100.0, 200.0),
                    (Inst::Mt, false) => (120.0, 135.0, 160.0, 130.0),
                    (_, false) => (165.0, 185.0, 220.0, 100.0),
                    (Inst::Lt, true) => (165.0, 185.0, 220.0, 180.0),
                    (Inst::Mt, true) => (250.0, 280.0, 310.0, 100.0),
                    (_, true) => (370.0, 400.0, 455.0, 80.0),
                };
                let tau = decay_tau(ms * 2f32.powf((p.decay - 0.5) * 2.0));
                let amp = env(t, tau);
                let f = tri(p.tune, lo, mid, hi) * d * (1.0 + 0.08 * amp);
                let ring = self.r1.tick(imp, f, tau, sr);
                let skin = if self.alt {
                    0.0
                } else {
                    // pink noise with a slightly longer decay = artificial reverberation
                    self.f1.process(self.noise.next()) * 0.06 * env(t, tau * 1.3)
                };
                (ring + skin, t > tau * 7.0)
            }
            Inst::Rs => {
                if self.alt {
                    // Claves: one high-Q bridged-T at 2.5 kHz, 25 ms.
                    let f = 2500.0 * tune_ext(p.tune) * d;
                    (self.r1.tick(imp, f, decay_tau(25.0), sr), t > 0.25)
                } else {
                    // Rim shot: 455 Hz + 1667 Hz through the swing-type VCA (R107/C24, 10 ms).
                    let k = tune_ext(p.tune) * d;
                    let a = self.r1.tick(imp, 455.0 * k, 0.04, sr);
                    let b = self.r2.tick(imp, 1667.0 * k, 0.03, sr);
                    let v = a * 0.7 + b;
                    let v = if v > 0.0 { v } else { v * 0.2 }; // one-sided: many high harmonics
                    (self.f1.process(v * env(t, decay_tau(10.0))), t > 0.1)
                }
            }
            Inst::Cp => {
                if self.alt {
                    // Maracas: gated white noise, 25–35 ms.
                    let n = self.f1.process(self.noise.next());
                    let e = (t / 0.002).min(1.0) * env(t, decay_tau(tri(p.decay, 25.0, 30.0, 35.0)));
                    (n * e, t > 0.2)
                } else {
                    let n = self.f1.process(self.noise.next());
                    // Sawtooth VCA (IC22): three slaps 11.5 ms apart, then the main clap.
                    let u = if t < 0.0345 { t % 0.0115 } else { t - 0.0345 };
                    let slap = if t < 0.0345 { env(u, 0.0045) } else { env(u, 0.013) };
                    // Reverb VCA (Q70): the long, quiet envelope behind it.
                    let k = 2f32.powf((p.decay - 0.5) * 2.0);
                    let tail = if t < 0.0345 { 0.0 } else { 0.22 * env(u, 0.040 * k) + 0.03 * env(u, 0.2 * k) };
                    (self.f3.process(n * (slap + tail)), t > 1.5)
                }
            }
            Inst::Cb => {
                // Two squares, 540 Hz and 800 Hz, each through its own VCA, mixed by IC2.
                let k = tune_ext(p.tune) * d;
                let sq = square(&mut self.ph, METAL_FREQS[4] * k / sr, 0.31, &mut self.blep)
                    + square(&mut self.ph2, METAL_FREQS[5] * k / sr, 0.5, &mut self.blep);
                let sq = self.blep.next(sq);
                // R82/C34 with C9: an abrupt drop right after the attack, then a long quiet tail.
                let q = 2f32.powf((p.decay - 0.5) * 2.0);
                let e = (t / 0.001).min(1.0) * (0.81 * env(t, 0.014 * q) + 0.19 * env(t, 0.095 * q));
                (self.f1.process(sq) * e, t > 1.5)
            }
            Inst::Cy => {
                // Three bands, each a quick strike plus a ring whose length follows DECAY.
                let m = self.metal.next(sr) / 6.0;
                let dk = p.decay;
                let low = self.f4.process(self.f1.process(m));
                let high = self.f5.process(m);
                let mid = self.f2.process(high);
                let top = self.f3.process(high);
                let strike = env(t, 0.035);
                let db = |v: f32| 10f32.powf(v / 20.0);
                let e_low = db(-14.0 * p.tone) * env(t, five(dk, [0.42, 0.65, 0.95, 1.15, 1.35]));
                let e_mid = db(-12.0 + 11.0 * p.tone) * strike + db(2.0 - 8.0 * p.tone) * env(t, five(dk, [0.13, 0.22, 0.33, 0.40, 0.47]) * (1.5 - 0.6 * p.tone));
                let e_top = db(-6.0 + 7.0 * p.tone) * strike + db(-3.0 - 8.0 * p.tone) * env(t, five(dk, [0.12, 0.19, 0.27, 0.32, 0.37]));
                ((low * e_low * 0.27 + mid * e_mid + top * e_top * 1.1) * 1.5, t > 5.0)
            }
            Inst::Oh | Inst::Ch => {
                let m = self.metal.next(sr) / 6.0;
                let s = self.f2.process(self.f1.process(m));
                let rise = (t / 0.0005).min(1.0);
                let (e, end) = if self.inst == Inst::Ch {
                    let q = 2f32.powf((p.decay - 0.5) * 2.0);
                    (env((t - 0.005).max(0.0), 0.0165 * q), 0.12 * q)
                } else {
                    // The open hat fades slowly and then closes quickly at the end of its gate.
                    let end = five(p.decay, [0.105, 0.22, 0.385, 0.52, 0.61]);
                    let bend = 2.0 + 6.0 * (p.decay * 2.0).min(1.0);
                    let fade = five(p.decay, [0.06, 0.18, 0.33, 0.32, 0.30]);
                    (env(t, fade) * (1.0 - (t / end).min(1.0).powf(bend)), end)
                };
                (s * rise * e, t > end)
            }
        };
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
        // (voice, alt, knobs, decay ms, frequency Hz or 0)
        let cases: Vec<(Inst, bool, VoiceParams, f32, f32)> = vec![
            (Inst::Bd, false, d, 300.0, 0.0),
            (Inst::Bd, false, VoiceParams { decay: 0.0, ..d }, 50.0, 0.0),
            (Inst::Bd, false, VoiceParams { decay: 1.0, ..d }, 800.0, 0.0),
            (Inst::Lt, false, d, 200.0, 90.0),
            (Inst::Mt, false, d, 130.0, 135.0),
            (Inst::Ht, false, d, 100.0, 185.0),
            (Inst::Lt, true, d, 180.0, 185.0),
            (Inst::Mt, true, d, 100.0, 280.0),
            (Inst::Ht, true, d, 80.0, 400.0),
            (Inst::Rs, true, d, 25.0, 2500.0),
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

    /// The bass drum falls to 50 Hz; its first cycles after the strike average the manual's 56 Hz.
    #[test]
    fn bass_drum_pitch_falls() {
        let x = render(Inst::Bd, false, VoiceParams { decay: 1.0, ..VoiceParams::default() });
        let up: Vec<usize> = (240..x.len()).filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0).collect();
        let hz = |a: usize, b: usize| 48_000.0 * (b - a) as f32 / (up[b] - up[a]) as f32;
        let (first, early, late) = (hz(0, 1), hz(0, 5), hz(20, 30));
        println!("bass drum: first cycle {first:.1} Hz, first five {early:.1} Hz, settled {late:.1} Hz");
        assert!((early / 56.0 - 1.0).abs() < 0.08);
        assert!((late / 50.0 - 1.0).abs() < 0.03);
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
}
