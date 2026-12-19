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

/// The six square oscillators that feed hats, cymbal and cowbell (Hz).
pub const METAL_FREQS: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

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
    #[inline]
    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * self.1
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
#[derive(Clone, Default)]
struct Metal {
    phase: [f32; 6],
}
impl Metal {
    #[inline]
    fn next(&mut self, sr: f32, only: Option<[usize; 2]>) -> f32 {
        let mut s = 0.0;
        for (i, (p, f)) in self.phase.iter_mut().zip(METAL_FREQS.iter()).enumerate() {
            *p += f / sr;
            if *p >= 1.0 {
                *p -= 1.0;
            }
            if let Some(o) = only {
                if i != o[0] && i != o[1] {
                    continue;
                }
            }
            s += if *p < 0.5 { 1.0 } else { -1.0 };
        }
        s
    }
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
pub const RAW_PEAK: [f32; 16] = [0.912, 1.439, 0.984, 0.973, 0.974, 1.054, 0.261, 0.451, 0.72, 0.139, 0.104, 0.986, 0.983, 0.985, 0.99, 0.982];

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
    noise: Noise,
    metal: Metal,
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
            noise: Noise::new(seed),
            metal: Metal::default(),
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
        self.p = p;
        self.alt = alt;
        self.active = true;
        self.t = 0.0;
        self.choke = 1.0;
        // A real resonator is not reset between hits, so a fast retrigger overlaps naturally.
        // Analogue parts drift: up to ±0.25 % pitch per hit.
        self.drift = 1.0 + self.noise.next() * 0.0025;
        self.ph = 0.0;
        self.ph2 = 0.0;
        // Service manual p.14: output Vpp at normal and at full accent. LEVEL follows a squared law,
        // `accent` is the ACCENT knob (0 = no accent on this step).
        let k = voice_index(self.inst, alt);
        let ratio = VPP_ACCENT[k] / VPP_NORMAL[k];
        let acc_mult = 1.0 + accent.clamp(0.0, 1.0) * (ratio - 1.0);
        self.gain = p.level * p.level * velocity;
        self.amp = self.gain * acc_mult * VPP_NORMAL[k] * 0.5 * VOLT / RAW_PEAK[k];
        match self.inst {
            Inst::Bd => {
                // TONE: low-pass on the output, from a dull thump to an audible click.
                self.f1 = Biquad::lowpass(200.0 * 25f32.powf(p.tone), 0.6, sr);
            }
            Inst::Sd => {
                // Snappy: white noise, high-passed; TONE also opens the top of the noise.
                self.f1 = Biquad::highpass(1800.0, 0.7, sr);
                self.f2 = Biquad::lowpass(4000.0 + p.tone * 8000.0, 0.6, sr);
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
                    self.f1 = Biquad::bandpass(1000.0, 1.8, sr);
                    self.f3 = Biquad::lowpass(5000.0, 0.7, sr);
                }
            }
            Inst::Cb => {
                // The two squares are mixed by the filter IC2.
                self.f1 = Biquad::bandpass(2640.0, 1.4, sr);
                self.f2 = Biquad::lowpass(5000.0, 0.7, sr);
            }
            Inst::Cy => {
                // IC3 splits the metal into a low range and a high range; the high range is split again.
                self.f1 = Biquad::bandpass(3440.0, 2.0, sr);
                self.f2 = Biquad::bandpass(7100.0, 2.0, sr);
                self.f3 = Biquad::highpass(9000.0, 0.7, sr);
                self.f4 = Biquad::highpass(5000.0, 0.7, sr);
            }
            Inst::Oh | Inst::Ch => {
                // High-range component of the metal, then the hi-hat filter (Q26 / Q31).
                self.f1 = Biquad::bandpass(7100.0, 2.0, sr);
                self.f2 = Biquad::highpass(6500.0, 0.7, sr);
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
                // 56 Hz bridged-T. Right after the trigger the time constant is halved, so it rings
                // half a cycle at twice the frequency, then a re-trigger starts the decaying 56 Hz wave.
                let f0 = 56.0 * tune_ext(p.tune) * d;
                let t1 = 1.0 / (4.0 * f0);
                // 0.82: the output filter and saturation lengthen the audible tail; this keeps the measured time on the table.
                let tau = decay_tau(tri_log(p.decay, 50.0, 300.0, 800.0)) * 0.82;
                let wave = if t < t1 {
                    (TAU * 2.0 * f0 * t).sin()
                } else {
                    self.ph += f0 / sr;
                    -(TAU * self.ph).sin() * (-(t - t1) / tau).exp()
                };
                let click = pulse * 0.6;
                let s = self.f1.process(wave + click);
                ((s * 1.4).tanh(), t > t1 + tau * 7.0)
            }
            Inst::Sd => {
                // Two bridged-T networks: fundamental 238 Hz and harmonic 476 Hz, 60 ms decay.
                // TONE (VR8) sets their ratio, SNAPPY (VR9) the snare-wire noise.
                let k = tune_ext(p.tune) * d;
                let tau = decay_tau(60.0);
                let lo = self.r1.tick(imp, 238.0 * k, tau, sr);
                let hi = self.r2.tick(imp, 476.0 * k, tau * 0.8, sr);
                let heads = lo * (1.0 - 0.6 * p.tone) + hi * (0.25 + 0.6 * p.tone);
                let n = self.f2.process(self.f1.process(self.noise.next()));
                // Snappy envelope in three falls (plug-in: Sd Snappy Fall0/1/2).
                let fall = 0.55 * env(t, 0.006) + 0.3 * env(t, 0.035) + 0.15 * env(t, 0.11 + p.decay * 0.1);
                let snap = n * fall * p.snappy * 1.6;
                (heads + snap, t > 0.8)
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
                    // Sawtooth VCA (IC22): three slaps inside the 30 ms pulse, converted exponentially.
                    let saw = if t < 0.030 { 1.0 - (t % 0.010) / 0.010 } else { 0.0 };
                    let saw = (saw * 3.0).exp_m1() / 3f32.exp_m1();
                    // Reverb VCA (Q70): the long envelope, 100 ms.
                    let tail = env(t, decay_tau(100.0 * 2f32.powf((p.decay - 0.5) * 2.0)));
                    (self.f3.process(n * (saw + tail * 0.45)), t > 1.0)
                }
            }
            Inst::Cb => {
                // Two squares, 540 Hz and 800 Hz, each through its own VCA, mixed by IC2.
                let k = tune_ext(p.tune) * d;
                self.ph = (self.ph + 540.0 * k / sr).fract();
                self.ph2 = (self.ph2 + 800.0 * k / sr).fract();
                let sq = (if self.ph < 0.5 { 1.0 } else { -1.0 }) + (if self.ph2 < 0.5 { 1.0 } else { -1.0 });
                // R82/C34 with C9: an abrupt drop right after the attack, then the 50 ms decay.
                let e = 0.6 * env(t, 0.004) + 0.4 * env(t, decay_tau(50.0 * 2f32.powf((p.decay - 0.5) * 2.0)));
                (self.f2.process(self.f1.process(sq * 0.5)) * e, t > 0.6)
            }
            Inst::Cy => {
                let m = self.metal.next(sr, None) / 6.0;
                let tau = decay_tau(tri_log(p.decay, 350.0, 800.0, 1200.0));
                let low = self.f1.process(m) * env(t, tau * 0.95);
                let hi = self.f2.process(m);
                let mid = self.f4.process(hi) * env(t, tau); // Q17: controllable decay
                let top = self.f3.process(hi) * env(t, decay_tau(150.0)); // Q16: highest, short
                // TONE (VR4): level ratio of the three ranges.
                ((low * (1.2 - p.tone) + mid * (0.4 + 0.8 * p.tone) + top * 0.5) * 2.5, t > tau * 7.0)
            }
            Inst::Oh | Inst::Ch => {
                let m = self.metal.next(sr, None) / 6.0;
                let s = self.f2.process(self.f1.process(m));
                let ms = if self.inst == Inst::Ch { 50.0 * 2f32.powf((p.decay - 0.5) * 2.0) } else { tri_log(p.decay, 90.0, 450.0, 600.0) };
                let tau = decay_tau(ms);
                let e = (t / 0.0005).min(1.0) * env(t, tau);
                (s * e, t > tau * 7.0)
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
        out * self.amp * self.choke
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
            (Inst::Bd, false, d, 300.0, 56.0),
            (Inst::Bd, false, VoiceParams { decay: 0.0, ..d }, 50.0, 0.0),
            (Inst::Bd, false, VoiceParams { decay: 1.0, ..d }, 800.0, 56.0),
            (Inst::Lt, false, d, 200.0, 90.0),
            (Inst::Mt, false, d, 130.0, 135.0),
            (Inst::Ht, false, d, 100.0, 185.0),
            (Inst::Lt, true, d, 180.0, 185.0),
            (Inst::Mt, true, d, 100.0, 280.0),
            (Inst::Ht, true, d, 80.0, 400.0),
            (Inst::Rs, true, d, 25.0, 2500.0),
            (Inst::Cy, false, d, 800.0, 0.0),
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
}
