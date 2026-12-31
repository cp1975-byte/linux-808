//! The other voices, part by part: snare, toms/congas, rim shot/claves, clap/maracas (service manual
//! p.9) and cowbell, cymbal, hi-hats (voicing board, p.13). Same method as the bass drum: nonlinear
//! parts (pulse shapers with their diodes, bridged-T networks with op-amp clipping and the toms'
//! germanium diodes, swing-type VCAs) are solved node by node with trapezoidal capacitors; purely linear
//! stages use their transfer function computed from the parts, which the trapezoidal rule turns into
//! exactly the same difference equation (bilinear transform).
//!
//! Where a value is not printed or a stage could not be traced on the scan, the number is marked
//! "estimated" or "measured" (taken from the recordings) in the comment next to it.

use super::{BassDrum, OPAMP_SAT, SUPPLY, VBE};
use crate::synth::{tune_ext, Inst, VoiceParams};
use std::f64::consts::TAU;

const BETA: f64 = 150.0;

#[inline]
fn par(a: f64, b: f64) -> f64 {
    a * b / (a + b)
}

// ---------------------------------------------------------------------------------------------
// Linear stages
// ---------------------------------------------------------------------------------------------

/// H(s) = (n0 + n1 s + n2 s²) / (d0 + d1 s + d2 s²), trapezoidal rule at step h.
#[derive(Clone, Debug, Default)]
struct Lin {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Lin {
    fn new(n: [f64; 3], d: [f64; 3], h: f64) -> Self {
        let k = 2.0 / h;
        if n[2] == 0.0 && d[2] == 0.0 {
            let a0 = d[1] * k + d[0];
            return Self { b: [(n[1] * k + n[0]) / a0, (n[0] - n[1] * k) / a0, 0.0], a: [(d[0] - d[1] * k) / a0, 0.0], ..Default::default() };
        }
        let k2 = k * k;
        let a0 = d[2] * k2 + d[1] * k + d[0];
        Self {
            b: [(n[2] * k2 + n[1] * k + n[0]) / a0, (2.0 * n[0] - 2.0 * n[2] * k2) / a0, (n[2] * k2 - n[1] * k + n[0]) / a0],
            a: [(2.0 * d[0] - 2.0 * d[2] * k2) / a0, (d[2] * k2 - d[1] * k + d[0]) / a0],
            ..Default::default()
        }
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
    /// R in series, C to ground.
    fn lp(r: f64, c: f64, h: f64) -> Self {
        Self::new([1.0, 0.0, 0.0], [1.0, r * c, 0.0], h)
    }
    /// C in series, R to ground.
    fn hp(r: f64, c: f64, h: f64) -> Self {
        Self::new([0.0, r * c, 0.0], [1.0, r * c, 0.0], h)
    }
    /// Sallen-Key high-pass with two equal capacitors: `r_fb` to the output, `r_gnd` to ground, gain k.
    fn sk_hp(r_fb: f64, r_gnd: f64, c: f64, k: f64, h: f64) -> Self {
        Self::new([0.0, 0.0, k], [1.0 / (r_fb * r_gnd * c * c), 2.0 / (r_gnd * c) + (1.0 - k) / (r_fb * c), 1.0], h)
    }
    /// Band-pass by centre and Q, unity gain at the centre.
    fn bp(f0: f64, q: f64, h: f64) -> Self {
        let w = TAU * f0;
        Self::new([0.0, w / q, 0.0], [w * w, w / q, 1.0], h)
    }
    /// The clap's noise filter IC21: a multiple-feedback band-pass fed through 27 kΩ and 1.8 nF side by side.
    fn clap_noise(h: f64) -> Self {
        let (c, c7, r, g27, g10) = (6.226e-09, 9e-10, 100e3, 1.0 / 27e3, 1.0 / 10e3);
        Self::new([0.0, c * r * g27, c * r * c7], [g27 + g10, c7 + 2.0 * c, c * c * r], h)
    }
    /// The output mixer of a voice: an inverting stage with 470 kΩ, the LEVEL pot (100 kΩ A) and a
    /// small capacitor in its feedback, so the level also sets a gentle top cut.
    fn mixer(level: f32, c: f64, h: f64) -> Self {
        let vr = 100e3 * (level.clamp(0.0, 1.0) as f64).powi(2) + 1.0;
        Self::lp(par(470e3, vr), c, h)
    }
}

/// IC3 on the voicing board: a bridged-T in the feedback of an inverting op-amp, fed by the metal
/// oscillators through Cin + Rin. H = −Rb·sCin/(1 + sRinCin) · (2sC + 1/Rs)/(Rb C² s² + 2sC + 1/Rs).
#[derive(Clone, Debug, Default)]
struct MetalBand {
    input: Lin,
    tee: Lin,
}

impl MetalBand {
    fn new(cin: f64, rin: f64, c: f64, rs: f64, rb: f64, h: f64) -> Self {
        Self { input: Lin::new([0.0, -rb * cin, 0.0], [1.0, rin * cin, 0.0], h), tee: Lin::new([1.0 / rs, 2.0 * c, 0.0], [1.0 / rs, 2.0 * c, rb * c * c], h) }
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        self.tee.tick(self.input.tick(x)).clamp(-OPAMP_SAT, OPAMP_SAT)
    }
}
// The two IC3 bands. Low: C10 3.3 nF, R52 33 k; C13 = C14 6.8 nF, R56 560 Ω, R57 82 k (3.45 kHz).
// High: C11 1 nF, R55 22 k; C15 = C16 3.3 nF, R58 560 Ω, R59 82 k (7.10 kHz).
fn band_low(h: f64) -> MetalBand {
    MetalBand::new(3.3e-9, 33e3, 6.8e-9, 560.0, 82e3, h)
}
fn band_high(h: f64) -> MetalBand {
    MetalBand::new(1e-9, 22e3, 3.3e-9, 560.0, 82e3, h)
}
/// The six Schmitt oscillators (0–5 V) meet through R35…R50 (120 k each) at R53 (1 k):
/// volts there per unit of the engine's metal sum (six ±1 squares).
const METAL_VOLTS: f64 = 2.5 * (1.0 / 120e3) / (6.0 / 120e3 + 1.0 / 1e3);

// ---------------------------------------------------------------------------------------------
// Nonlinear parts
// ---------------------------------------------------------------------------------------------

/// Trigger pulse shaper: the trigger transistor's output s, C (∥ Rpar) in series to node a,
/// then Rser to the op-amp input b, Rgnd from b to ground, Rextra from a to ground, a diode holding a
/// above `lo`. While the transistor is off, s is held only by `roff`.
#[derive(Clone, Debug)]
struct Shaper {
    c: f64,
    gpar: f64,
    ga: f64,
    k: f64,
    roff: f64,
    lo: f64,
    v: f64,
    i: f64,
}

impl Shaper {
    fn new(c: f64, rpar: f64, rser: f64, rgnd: f64, rextra: f64, lo: f64, roff: f64) -> Self {
        let ra = if rextra.is_finite() { par(rser + rgnd, rextra) } else { rser + rgnd };
        Self { c, gpar: if rpar.is_finite() { 1.0 / rpar } else { 0.0 }, ga: 1.0 / ra, k: rgnd / (rser + rgnd), roff, lo, v: 0.0, i: 0.0 }
    }
    /// Returns (s, b).
    fn step(&mut self, on: bool, vt: f64, h: f64) -> (f64, f64) {
        let g = 2.0 * self.c / h;
        let j = g * self.v + self.i;
        let gp = g + self.gpar;
        let gs = 1.0 / self.roff;
        let (mut s, mut x);
        if on {
            s = vt;
            x = (gp * s - j) / (gp + self.ga);
        } else {
            let det = (gs + gp) * (gp + self.ga) - gp * gp;
            x = -gs * j / det;
            s = (j + gp * x) / (gs + gp);
        }
        if x < self.lo {
            x = self.lo;
            if !on {
                s = (j + gp * x) / (gs + gp);
            }
        }
        self.v = s - x;
        self.i = g * self.v - j;
        (s, x * self.k)
    }
}

/// Antiparallel germanium diodes (1S188FM): current and slope. Is and n·Vt estimated.
#[inline]
fn ge_pair(v: f64) -> (f64, f64) {
    const IS: f64 = 1e-7;
    const NVT: f64 = 0.035;
    let z = (v / NVT).clamp(-40.0, 40.0);
    (2.0 * IS * z.sinh(), 2.0 * IS * z.cosh() / NVT)
}

/// Bridged-T around a non-inverting op-amp (service manual Fig. 11): the pulse on +, C1 from − to the
/// middle, C2 from the middle to the output, Rb from − to the output, and from the middle to ground
/// Rd (optionally with diodes across it) in series with Rvr. Optional feedback −g·out into the
/// middle through Rf (the inverting buffer the toms and claves have).
#[derive(Clone, Debug)]
struct Tee {
    c1: f64,
    c2: f64,
    rb: f64,
    rd: f64,
    rvr: f64,
    ra: f64,
    rf: f64,
    g: f64,
    diodes: bool,
    v1: f64,
    i1: f64,
    v2: f64,
    i2: f64,
    m: f64,
    o: f64,
    vd: f64,
}

impl Tee {
    fn new(c1: f64, c2: f64, rb: f64, rd: f64) -> Self {
        Self { c1, c2, rb, rd, rvr: 0.0, ra: 0.0, rf: f64::INFINITY, g: 0.0, diodes: false, v1: 0.0, i1: 0.0, v2: 0.0, i2: 0.0, m: 0.0, o: 0.0, vd: 0.0 }
    }
    fn step(&mut self, v: f64, h: f64) -> f64 {
        let ga = 2.0 * self.c1 / h;
        let gb = 2.0 * self.c2 / h;
        let j1 = ga * self.v1 + self.i1;
        let j2 = gb * self.v2 + self.i2;
        let gf = if self.rf.is_finite() { 1.0 / self.rf } else { 0.0 };
        let gfb = self.g * gf;
        let rb = self.rb;
        let mut vd = self.vd;
        let (mut m, mut o, mut u) = (self.m, self.o, v);
        let iters = if self.diodes { 3 } else { 1 };
        for _ in 0..iters {
            let (gd, id) = if self.diodes {
                let (i, d) = ge_pair(vd);
                (d, i - d * vd)
            } else {
                (0.0, 0.0)
            };
            // Rd goes to the TUNING pot's wiper, the diodes to its far end (p.9): they always see the
            // whole 500 Ω. `beta` divides at the wiper, `z` is what the diodes' current meets.
            let beta = 1.0 / (1.0 + self.rvr / self.rd);
            let z = self.rvr * beta + self.ra;
            let gx = gd * beta / (1.0 + gd * z);
            let io = id / (1.0 + gd * z);
            let gs = beta * (1.0 / self.rd + gx);
            let is = beta * io;
            let a1 = -rb * ga;
            let a0 = v + rb * (ga * v - j1);
            let cm = ga + gb + gs + gf + (gfb - gb) * a1;
            let cc = -ga * v + j1 + j2 + is + (gfb - gb) * a0;
            m = -cc / cm;
            o = a0 + a1 * m;
            u = v;
            if o.abs() > OPAMP_SAT {
                o = o.clamp(-OPAMP_SAT, OPAMP_SAT);
                let d = ga + 1.0 / rb;
                let c1 = ga / d;
                let c0 = (j1 + o / rb) / d;
                let cm = ga - ga * c1 + gb + gs + gf;
                let cc = -ga * c0 + j1 - gb * o + j2 + is + gfb * o;
                m = -cc / cm;
                u = c0 + c1 * m;
            }
            let new = beta * m - z * (gx * m + io);
            vd += (new - vd).clamp(-0.1, 0.1);
        }
        if !(m.is_finite() && o.is_finite()) {
            *self = Self { v1: 0.0, i1: 0.0, v2: 0.0, i2: 0.0, m: 0.0, o: 0.0, vd: 0.0, ..self.clone() };
            return 0.0;
        }
        self.vd = vd;
        self.m = m;
        self.o = o;
        self.v1 = u - m;
        self.i1 = ga * self.v1 - j1;
        self.v2 = o - m;
        self.i2 = gb * self.v2 - j2;
        o
    }
    fn quiet(&self) -> bool {
        self.o.abs() < 1e-5 && self.m.abs() < 1e-5
    }
}

/// Swing-type VCA (service manual Fig. 12): the signal reaches Q's base through C3, R1 biases it on
/// from the supply; the envelope feeds the collector through R2 and the diode D, with C1 (collector)
/// and C2 (output) to ground. Q pulls the output down on one half of the signal and lets the
/// envelope lift it on the other, so the output swings between the two: an envelope-shaped,
/// harmonics-rich wave.
#[derive(Clone, Debug)]
struct Swing {
    /// Input resistance of the base: the junction, plus β times the emitter resistor if there is one.
    rb: f64,
    r1: f64,
    c3: f64,
    r2: f64,
    c1: f64,
    c2: f64,
    v3: f64,
    i3: f64,
    vc: f64,
    vo: f64,
}

impl Swing {
    fn new(r1: f64, c3: f64, r2: f64, c1: f64, c2: f64) -> Self {
        // Start as the powered-up circuit sits: the coupling capacitor holds the base one junction up.
        let ib = if r1.is_finite() { (SUPPLY - VBE) / (r1 + 1e3) } else { 0.0 };
        Self { rb: 1e3, r1, c3, r2, c1, c2, v3: -(VBE + ib * 1e3), i3: 0.0, vc: 0.0, vo: 0.0 }
    }
    fn with_base(mut self, rb: f64) -> Self {
        self.rb = rb;
        self
    }
    /// Base: returns the collector current the transistor could sink (β·Ib).
    fn base(&mut self, sig: f64, h: f64) -> f64 {
        let g3 = 2.0 * self.c3 / h;
        let j3 = g3 * self.v3 + self.i3;
        let src = g3 * sig - j3 + SUPPLY / self.r1;
        let mut vb = src / (g3 + 1.0 / self.r1);
        let mut ib = 0.0;
        if vb > VBE {
            vb = (src + VBE / self.rb) / (g3 + 1.0 / self.r1 + 1.0 / self.rb);
            ib = (vb - VBE) / self.rb;
        }
        self.v3 = sig - vb;
        self.i3 = g3 * self.v3 - j3;
        BETA * ib
    }
    /// Collector and output (backward Euler: the transistor is much faster than the step).
    fn collector(&mut self, imax: f64, env: f64, h: f64) -> f64 {
        const VSAT: f64 = 0.1;
        let gsat = imax / VSAT;
        let (c1, c2, r2) = (self.c1, self.c2, self.r2);
        // Diode off: the output follows the envelope, the transistor drains the collector.
        let vo = (c2 / h * self.vo + env / r2) / (c2 / h + 1.0 / r2);
        let mut vc = self.vc - h * imax / c1;
        if vc < VSAT {
            vc = c1 / h * self.vc / (c1 / h + gsat);
        }
        if vo - vc > VBE {
            // Diode on: one node.
            let ct = c1 + c2;
            let start = (c2 * self.vo + c1 * (self.vc + VBE)) / ct;
            let mut o = (ct / h * start + env / r2 - imax) / (ct / h + 1.0 / r2);
            if o - VBE < VSAT {
                o = (ct / h * start + env / r2 + VBE * gsat) / (ct / h + 1.0 / r2 + gsat);
            }
            self.vo = o;
            self.vc = o - VBE;
        } else {
            self.vo = vo;
            self.vc = vc.max(0.0);
        }
        self.vo
    }
    fn step(&mut self, sig: f64, env: f64, h: f64) -> f64 {
        let imax = self.base(sig, h);
        self.collector(imax, env, h)
    }
}

/// Envelope capacitor: charged towards `target` through `rc` while `on`, always draining through `rd`.
#[inline]
fn rc_env(v: &mut f64, on: bool, target: f64, rc: f64, rd: f64, c: f64, h: f64) {
    if on && target > *v {
        let th = target * rd / (rc + rd);
        *v += (th - *v) * (1.0 - (-h / (c * par(rc, rd))).exp());
    } else {
        *v *= (-h / (c * rd)).exp();
    }
}

/// CMOS Schmitt-trigger oscillator (one gate of the HD14584): R from the output charges C until the
/// input crosses a threshold. Thresholds at 5 V from the data sheet (typical, estimated): the period
/// is 0.82·RC and the duty 45 %, as read from the harmonics on the recordings. Returns the output averaged over the step (edges inside a step
/// are placed where they fall).
#[derive(Clone, Debug)]
struct Schmitt {
    rc: f64,
    v: f64,
    high: bool,
}

impl Schmitt {
    const VDD: f64 = 5.0;
    const UP: f64 = 2.75;
    const DOWN: f64 = 1.75;
    fn new(freq: f64, c: f64, start: f64) -> Self {
        let r = 1.0 / (0.8198 * freq * c);
        Self { rc: r * c, v: Self::DOWN + start * (Self::UP - Self::DOWN), high: true }
    }
    fn set_freq(&mut self, freq: f64) {
        self.rc = 1.0 / (0.8198 * freq);
    }
    fn step(&mut self, h: f64) -> f64 {
        let target = if self.high { Self::VDD } else { 0.0 };
        let thr = if self.high { Self::UP } else { Self::DOWN };
        let nv = target + (self.v - target) * (-h / self.rc).exp();
        let crossed = if self.high { nv >= thr } else { nv <= thr };
        if !crossed {
            self.v = nv;
            return if self.high { Self::VDD } else { 0.0 };
        }
        // Time to the threshold, then the rest of the step towards the other rail.
        let t = (-self.rc * ((thr - target) / (self.v - target)).ln()).clamp(0.0, h);
        let before = if self.high { Self::VDD } else { 0.0 };
        self.high = !self.high;
        let target2 = if self.high { Self::VDD } else { 0.0 };
        self.v = target2 + (thr - target2) * (-(h - t) / self.rc).exp();
        let after = if self.high { Self::VDD } else { 0.0 };
        (before * t + after * (h - t)) / h
    }
}

/// The noise generator (main board, reference scans TR808_4): the junction noise of Q35 (2SC828)
/// amplified by IC24 a, trimmed with TM4 to 130 mV r.m.s. ("W.N."). From the 6th lot, C202 22 pF
/// across R130 1 M takes the top off above 7.2 kHz. IC24 b makes the "P.N." for the toms: a unity
/// Sallen-Key low-pass, R133 = R132 22 k, C32 39 nF, C33 18 nF (273 Hz, Q 0.74).
#[derive(Clone, Debug)]
struct NoiseGen {
    x: u32,
    scale: f64,
    top: Lin,
    pink: Lin,
}

impl NoiseGen {
    fn new(seed: u32, h: f64) -> Self {
        let fc = 1.0 / (TAU * 1e6 * 22e-12);
        // Uniform −1..1 has an r.m.s. of 1/√3; a one-pole low-pass keeps π·fc/fs of white noise's power.
        let scale = 0.130 * 3f64.sqrt() / (std::f64::consts::PI * fc * h).sqrt();
        let (r, c1, c2) = (22e3, 39e-9, 18e-9);
        Self {
            x: seed.max(1),
            scale,
            top: Lin::lp(1e6, 22e-12, h),
            pink: Lin::new([1.0, 0.0, 0.0], [1.0, c2 * 2.0 * r, r * r * c1 * c2], h),
        }
    }
    /// Next sample: (W.N., P.N.) in volts.
    fn next(&mut self) -> (f64, f64) {
        let mut x = self.x;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.x = x;
        let u = (x as f64 / u32::MAX as f64) * 2.0 - 1.0;
        let wn = self.top.tick(u * self.scale);
        (wn, self.pink.tick(wn))
    }
}

/// Common timing: oversampling and the trigger pulse.
#[derive(Clone, Debug)]
struct Clock {
    h: f64,
    over: usize,
    pulse: f64,
    vt: f64,
    t: f64,
}

impl Clock {
    fn new(sr: f32) -> Self {
        let over = ((192_000.0 / sr.max(1.0)).ceil() as usize).max(1);
        Self { h: 1.0 / (sr as f64 * over as f64), over, pulse: 0.0, vt: 0.0, t: 10.0 }
    }
    fn trigger(&mut self, volts: f32, len: f32) {
        self.vt = volts as f64;
        self.pulse = len as f64;
        self.t = 0.0;
    }
    /// Advance one internal step; is the pulse on?
    #[inline]
    fn on(&mut self) -> bool {
        let on = self.pulse > 0.0;
        self.pulse -= self.h;
        self.t += self.h;
        on
    }
}

/// The trigger transistor's emitter: what holds the pulse line when it is off (estimated 10 k).
const ROFF: f64 = 10.2e3;

// ---------------------------------------------------------------------------------------------
// Snare drum (p.9, with the "portion changed" values: C58 56 nF, C61 15 nF, R191 10 k, R200 0)
// ---------------------------------------------------------------------------------------------

/// Level of the white noise at Q48, against the 130 mV r.m.s. the manual trims it to.
const SD_NOISE: f64 = 2.372;

#[derive(Clone, Debug)]
pub struct Snare {
    k: Clock,
    shape: Shaper,
    low: Tee,
    high: Tee,
    low_cut: Lin,
    tone: f64,
    snap_v: f64,
    snap_c: f64,
    v51: f64,
    v52: f64,
    noise: NoiseGen,
    nf: Lin,
    ncut: Lin,
    soft: Lin,
    vca: Swing,
    mix: Lin,
}

impl Snare {
    fn new(seed: u32, sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        Self {
            // C57 6.8 nF ∥ R189 100 k, R190 680 Ω into IC14 pin 3.
            shape: Shaper::new(6.8e-9, 100e3, 0.0, 680.0, f64::INFINITY, f64::NEG_INFINITY, ROFF),
            // IC14 a: C58 56 nF, C59 27 nF, R197 820 k, R196 680 Ω → 173 Hz, 30 ms.
            low: Tee::new(56e-9, 27e-9, 830000.0, 680.0),
            // IC14 b: C60 6.8 nF, C61 15 nF, R198 1 M, R195 2.2 k → 336 Hz, 9.4 ms.
            high: Tee::new(6.8e-9, 15e-9, 988700.0, 2.2e3),
            // C63 47 nF into the TONE pot.
            low_cut: Lin::hp(100e3, 47e-9, h),
            tone: 0.5,
            snap_v: 0.0,
            snap_c: 0.47e-6,
            v51: 0.0,
            v52: 0.0,
            noise: NoiseGen::new(seed, h),
            // Q48 is a swing-type VCA too: C56 22 nF, R194 2.2 M, R185 15 k, D54, C54 2.7 nF, C53 1 nF,
            // R188 100 Ω at its emitter.
            vca: Swing::new(2.2e6, 22e-9, 15e3, 3.472e-09, 3.509e-10).with_base(2331.0),
            // Q49: C66 = C67 1.8 nF, R201 22 k to its emitter, R202 47 k (2.75 kHz), then C69 10 nF, R205 27 k.
            nf: Lin::sk_hp(22e3, 47e3, 1.948e-09, 1.0, h),
            ncut: Lin::hp(27e3, 10e-9, h),
            soft: Lin::lp(1.0 / (TAU * 10940.0), 1.0, h),
            mix: Lin::mixer(0.75, 220e-12, h),
            k,
        }
    }
    fn set(&mut self, p: &VoiceParams, detune: f64) {
        let h = self.k.h;
        let cs = 1.0 / (tune_ext(p.tune) as f64 * detune);
        self.low.c1 = 56e-9 * cs;
        self.low.c2 = 27e-9 * cs;
        self.high.c1 = 6.8e-9 * cs;
        self.high.c2 = 15e-9 * cs;
        self.tone = p.tone.clamp(0.0, 1.0) as f64;
        // SNAPPY VR9 (10 k B) over R199 (1 k): the share of the trigger that reaches Q47.
        self.snap_v = (704.1 + 10e3 * p.snappy.clamp(0.0, 1.0) as f64) / 11e3;
        // DECAY (the plug-in's extra): C51 scaled.
        self.snap_c = 5.048e-07 * 2f64.powf((p.decay as f64 - 0.5) * 2.0);
        self.mix = Lin::mixer(p.level, 220e-12, h);
    }
    fn step(&mut self) -> f64 {
        let h = self.k.h;
        let on = self.k.on();
        let (s, b) = self.shape.step(on, self.k.vt, h);
        let lo = self.low.step(b, h);
        // R191 10 k / R192 220 Ω from the pulse line into IC14 pin 5.
        let hi = 1.097 * self.high.step(s * 220.0 / 10.22e3, h);
        let low = self.low_cut.tick(lo);
        // Neither end of the pot's track cuts the other head off completely.
        let t = 0.08088 + 0.7923 * self.tone;
        let heads = (low + t * (hi - low)) / (1.0 + t * (1.0 - t));
        // Snappy: Q47 follows the pot into C51; R184 15 k to C52 0.1 µF; R185 15 k into Q48's base.
        if on {
            let e = (self.k.vt * self.snap_v - 0.6676).max(0.0);
            if e > self.v51 {
                self.v51 += (e - self.v51) * (1.0 - (-h / (300.0 * self.snap_c)).exp());
            }
        }
        let i184 = (self.v51 - self.v52) / 15e3;
        let i185 = (self.v52 - self.vca.vo) / 15e3;
        self.v51 -= h * i184 / self.snap_c;
        self.v52 += h * (i184 - i185) / 0.1e-6;
        let n = self.vca.step(self.noise.next().0 * 2.13, self.v52, h);
        let snap = self.soft.tick(self.ncut.tick(self.nf.tick(n)));
        // IC13: heads through R204 100 k, snappy through R205 27 k.
        self.mix.tick(heads + 0.5413 * snap * 100.0 / 27.0)
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.05 && self.low.quiet() && self.high.quiet() && self.v52 < VBE + 1e-3
    }
}

// ---------------------------------------------------------------------------------------------
// Toms and congas (p.9)
// ---------------------------------------------------------------------------------------------

struct TomParts {
    c_in: f64,
    r_gnd: f64,
    r_conga: f64,
    c1: f64,
    c1_tom: f64,
    c2: f64,
    c2_tom: f64,
    c_env: f64,
    c_ncut: f64,
    c_nlp: f64,
    c_out: f64,
}
/// LT/LC: C73, R225, R224; C76, C78 (+C77 for the tom); C72, C74, C75; C81.
/// MT/MC: C86, R254, R253; C90 (+C89), C92 (+C91); C85, C87, C88; C96.
/// HT/HC: C99, R281, R280; C103, C105 (+C104); C100, C101, C102; C108.
/// All three: R226/R255/R282 22 k in, R228/R257/R284 820 k across, R231/R260/R287 1 k with two
/// 1S188FM diodes and the 500 Ω TUNING pot to ground, the inverting buffer back through 820 k.
const TOM_PARTS: [TomParts; 3] = [
    TomParts { c_in: 6.8e-9, r_gnd: 4.7e3, r_conga: 1.5e3, c1: 56e-9, c1_tom: 0.0, c2: 12e-9, c2_tom: 47e-9, c_env: 0.039e-6, c_ncut: 0.047e-6, c_nlp: 18e-9, c_out: 0.047e-6 },
    TomParts { c_in: 2.7e-9, r_gnd: 6.8e3, r_conga: 2.2e3, c1: 27e-9, c1_tom: 8.2e-9, c2: 12e-9, c2_tom: 27e-9, c_env: 0.033e-6, c_ncut: 0.033e-6, c_nlp: 15e-9, c_out: 0.039e-6 },
    TomParts { c_in: 2.7e-9, r_gnd: 5.6e3, r_conga: 1.5e3, c1: 27e-9, c1_tom: 0.0, c2: 5.6e-9, c2_tom: 22e-9, c_env: 0.033e-6, c_ncut: 0.027e-6, c_nlp: 10e-9, c_out: 0.033e-6 },
];
/// Gain of Q52 from the P.N. to the mix, per volt of envelope (not on the schematic: set so the tail
/// sits under the ring as on the recordings).
const TOM_NOISE: f64 = 1.1;

#[derive(Clone, Debug)]
pub struct Tom {
    which: usize,
    conga: bool,
    k: Clock,
    shape: Shaper,
    tee: Tee,
    out_cut: Lin,
    env: f64,
    noise: NoiseGen,
    ncut: Lin,
    nlp: Lin,
    mix: Lin,
}

impl Tom {
    fn new(which: usize, seed: u32, sr: f32) -> Self {
        let k = Clock::new(sr);
        let mut t = Self {
            which,
            conga: false,
            shape: Shaper::new(1e-9, f64::INFINITY, 22e3, 4.7e3, f64::INFINITY, -VBE, ROFF),
            tee: Tee::new(1e-9, 1e-9, 820e3, 1e3),
            out_cut: Lin::default(),
            env: 0.0,
            noise: NoiseGen::new(seed, k.h),
            ncut: Lin::default(),
            nlp: Lin::default(),
            mix: Lin::default(),
            k,
        };
        t.set(&VoiceParams::default(), false, 1.0);
        t
    }
    fn set(&mut self, p: &VoiceParams, conga: bool, detune: f64) {
        let h = self.k.h;
        let q = &TOM_PARTS[self.which];
        if conga != self.conga || self.out_cut.b[0] == 0.0 {
            // The LT/LC switch changes the network: start from rest.
            let rx = if conga { q.r_conga } else { f64::INFINITY };
            self.shape = Shaper::new(q.c_in, f64::INFINITY, 22e3, q.r_gnd, rx, -VBE, ROFF);
            self.tee = Tee::new(1e-9, 1e-9, 820e3, 1e3);
            self.tee.diodes = true;
            self.tee.rf = 820e3;
            self.out_cut = Lin::hp(100e3, q.c_out, h);
            self.ncut = Lin::hp(22e3, q.c_ncut, h);
            self.nlp = Lin::lp(22e3, q.c_nlp, h);
        }
        self.conga = conga;
        // The congas of the recorded machine ring a little higher and shorter than the printed values give.
        let (up, damp) = if conga { [(1.055, 1.38), (1.025, 1.20), (1.04, 1.45)][self.which] } else { [(1.0, 1.07), (1.0, 1.02), (0.99, 1.10)][self.which] };
        let cs = 1.0 / (detune * up);
        let (c1, c2) = if conga { (q.c1, q.c2) } else { (q.c1 + q.c1_tom, q.c2 + q.c2_tom) };
        self.tee.c1 = c1 * cs;
        self.tee.c2 = c2 * cs;
        // TUNING: the 500 Ω pot, less resistance = higher.
        self.tee.rvr = 500.0 * (1.0 - p.tune.clamp(0.0, 1.0) as f64);
        self.tee.ra = 500.0 - self.tee.rvr;
        // DECAY (the plug-in's extra): the buffer's gain, which sets the damping
        // (C1 + C2 − g·C1·Rb/Rf) / (2·C1·C2·Rb); at g = 1 the machine's own.
        let kd = damp * 2f64.powf(-(p.decay as f64 - 0.5) * 2.0);
        self.tee.g = 1.0 - (kd - 1.0) * c2 / c1;
        self.mix = Lin::mixer(p.level, 1e-9, h);
    }
    fn step(&mut self) -> f64 {
        let h = self.k.h;
        let q = &TOM_PARTS[self.which];
        let on = self.k.on();
        let (_, b) = self.shape.step(on, self.k.vt, h);
        let o = self.tee.step(b, h);
        let ring = self.out_cut.tick(o);
        let noise = if self.conga {
            0.0
        } else {
            // Q52: pink noise times the envelope on C72 (D55 + R219 4.7 k in, R218 2.2 M out).
            rc_env(&mut self.env, on, self.k.vt - VBE, 4.7e3, 2.2e6, q.c_env, h);
            let n = self.noise.next().1 * self.env * TOM_NOISE;
            self.nlp.tick(self.ncut.tick(n))
        };
        // IC13/16: ring through R233 100 k, noise through R232 100 k.
        self.mix.tick(ring + noise)
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.05 && self.tee.quiet() && self.env < 0.01
    }
}

/// Q62 and Q63 of the rim shot (p.9): the envelope on C24 lifts Q62's collector through R108 10 k and D63,
/// the two networks' mix on its base pulls it down again; C121, C122 4.7 nF, R322 10 k and R325 330 k
/// around the follower Q63 make a resonant high-pass (589 Hz, Q 2.9) that also loads that collector.
#[derive(Clone, Debug)]
struct RimGate {
    base: Swing,
    env: f64,
    v1: f64,
    i1: f64,
    v2: f64,
    i2: f64,
}

impl RimGate {
    const C: f64 = 4.7e-9;
    fn new() -> Self {
        Self { base: Swing::new(668400.0, 2.024e-05, 10e3, 1e-9, 1e-9), env: 0.0, v1: 0.0, i1: 0.0, v2: 0.0, i2: 0.0 }
    }
    fn step(&mut self, sig: f64, on: bool, vt: f64, h: f64) -> f64 {
        const VSAT: f64 = 0.1;
        let imax = 1.016 * self.base.base(sig, h);
        // D61, R107 1 k into C24 0.47 µF; it empties through R108 while Q62 conducts.
        rc_env(&mut self.env, on, vt - VBE, 1e3, 1e9, 0.47e-6, h);
        let g = 2.0 * Self::C / h;
        let j1 = g * self.v1 + self.i1;
        let j2 = g * self.v2 + self.i2;
        let (g322, g325) = (1.0 / 18630.0, 1.0 / 270800.0);
        // b = b1·x + b0, then x = x1·v + x0, then the current C121 takes from the collector = a·v + b
        let (b1, b0) = (g / (g + g325), -j2 / (g + g325));
        let d = g + (g + g322) * (1.0 - b1);
        let (x1, x0) = (g / d, ((g + g322) * b0 + j2 - j1) / d);
        let (ca, cb) = (g * (1.0 - x1), -g * x0 - j1);
        let g108 = 1.0 / 4059.0;
        let gsat = imax / VSAT + 1e-7;
        // Try the transistor out of saturation, then in it; the diode D63 conducts only forwards.
        let solve = |gq: f64, iq: f64| {
            let v = ((self.env - VBE) * g108 - cb - iq) / (g108 + ca + gq);
            if v < self.env - VBE { v } else { (-cb - iq) / (ca + gq) }
        };
        let mut v = solve(1e-7, imax);
        if v < VSAT {
            v = solve(gsat, 0.0);
        }
        // Below ground the collector junction conducts.
        if v < -0.1 {
            let gj = 0.0006057;
            v = solve(gsat + gj, 0.1 * gj);
        }
        let x = x1 * v + x0;
        let b = b1 * x + b0;
        let used = ((self.env - VBE - v) * g108).max(0.0);
        self.env = (self.env - used * h / 0.47e-6).max(0.0);
        self.v1 = v - x;
        self.i1 = g * self.v1 - j1;
        self.v2 = x - b;
        self.i2 = g * self.v2 - j2;
        b
    }
}

// ---------------------------------------------------------------------------------------------
// Rim shot and claves (p.9)
// ---------------------------------------------------------------------------------------------

/// Rim shot and claves mute (Q61, Q74): how long they stay open (measured on the recordings;
/// the timing network was not traced).
const RS_GATE: f64 = 0.0113;
const CL_GATE: f64 = 0.031;

#[derive(Clone, Debug)]
pub struct RimClave {
    claves: bool,
    k: Clock,
    sh21: Shaper,
    t21: Tee,
    sh20: Shaper,
    t20: Tee,
    q62: RimGate,
    out_cut: Lin,
    soft: Lin,
    mix: Lin,
    gate: f64,
}

impl RimClave {
    fn new(sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        let mut r = Self {
            claves: false,
            // C111 10 nF, D62, R301 47 k, R302 10 k, R307 100 k into IC21 pin 3.
            sh21: Shaper::new(5.073e-09, f64::INFINITY, 47e3, 10e3, 100e3, 0.0, ROFF),
            // IC21: C115 = C116 4.7 nF, R316 1 M, R315 5.6 k → 452 Hz.
            t21: Tee::new(4.7e-9, 4.7e-9, 1e6, 5.6e3),
            // C114 1 nF, D64, R310 33 k, R311 10 k, R306 22 k into IC20 pin 3.
            sh20: Shaper::new(1e-9, f64::INFINITY, 33e3, 10e3, 22e3, 0.0, ROFF),
            // IC20: C119, C117 2.2 nF (+C118 for the rim shot), R308 820 k, R312 1 k.
            t20: Tee::new(2.2e-9, 4.4e-9, 838300.0, 1e3),
            q62: RimGate::new(),
            // R324 (its value isn't readable; 47 k fits) and R326 10 k with C125 10 nF, then the output stage's top.
            out_cut: Lin::hp(39060.0, 10e-9, h),
            soft: Lin::lp(1.0 / (TAU * 7816.0), 1.0, h),
            mix: Lin::mixer(0.75, 22e-12, h),
            gate: 0.0,
            k,
        };
        r.t20.rf = 390e3;
        r
    }
    fn set(&mut self, p: &VoiceParams, claves: bool, detune: f64) {
        let cs = 1.0 / (tune_ext(p.tune) as f64 * detune);
        self.claves = claves;
        self.t21.c1 = 4.7e-9 * cs;
        self.t21.c2 = 4.7e-9 * cs;
        self.t20.c1 = 2.2e-9 * cs;
        self.t20.c2 = if claves { 2.2e-9 } else { 4.4e-9 } * cs;
        self.mix = Lin::mixer(p.level, 22e-12, self.k.h);
    }
    fn step(&mut self) -> f64 {
        let h = self.k.h;
        let on = self.k.on();
        let t = self.k.t;
        if self.claves {
            // R313 390 k feeds IC20 b's inverted output back, so the network rings on until Q61 opens
            // it. Its weight (0.78) is estimated: at the full 1 the network would build up and clip,
            // which the recordings don't show.
            self.t20.g = if t < CL_GATE { 0.78 } else { 0.0 };
            let (_, b) = self.sh20.step(on, self.k.vt, h);
            let o = self.t20.step(b, h);
            return self.mix.tick(-o);
        }
        self.t20.g = 0.0;
        let (_, b21) = self.sh21.step(on, self.k.vt, h);
        let (_, b20) = self.sh20.step(on, self.k.vt, h);
        let o21 = self.t21.step(b21, h);
        let o20 = -self.t20.step(b20, h);
        let x = (0.4764 * o21 / 220e3 + 0.1674 * o20 / 22e3) / (1.0 / 220e3 + 1.0 / 22e3 + 1.0 / 10e3);
        let y = self.q62.step(x, on, self.k.vt, h);
        // Q61 holds the mute (Q74) open for about 11 ms.
        self.gate = if t < RS_GATE { 1.0 } else { self.gate * (-h / 0.0009).exp() };
        let y = self.soft.tick(self.out_cut.tick(y));
        // IC19 inverts.
        self.mix.tick(-y * self.gate)
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.06 && self.t21.quiet() && self.t20.quiet()
    }
}

// ---------------------------------------------------------------------------------------------
// Hand clap and maracas (p.9)
// ---------------------------------------------------------------------------------------------

/// Time between the slaps, s.
const CP_GAP: f64 = 0.0115;
/// The C.P. OFFSET trimmer (TM3) and the junctions' mismatch, volts at Q71's base.
const CP_OFFSET: f64 = 0.46;
/// Current gain of Q70.
const CP_BETA: f64 = 200.0;

#[derive(Clone, Debug)]
pub struct ClapMaracas {
    maracas: bool,
    k: Clock,
    noise: NoiseGen,
    bpf: Lin,
    in_cut: Lin,
    out_cut: Lin,
    rev_lp: Lin,
    rev_hp: Lin,
    v139: f64,
    v138: f64,
    v143: f64,
    ma_hp: Lin,
    ma_cut: Lin,
    ma_top: Lin,
    v135: f64,
    v134: f64,
    tail: f64,
    len: f64,
    mix: Lin,
}

impl ClapMaracas {
    fn new(seed: u32, sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        Self {
            maracas: false,
            noise: NoiseGen::new(seed, h),
            // IC21: the noise through R332 27 k beside C127 1.8 nF, R333 10 k to ground, C128 = C129 4.7 nF,
            // R334 100 k (as printed; `clap_noise` holds the fitted 6.2 nF and 0.9 nF).
            bpf: Lin::clap_noise(h),
            // C136 22 nF into R372 39 k + R382 1 k.
            in_cut: Lin::hp(40e3, 22e-9, h),
            // C150 1 nF into R378 100 k after the VCA.
            out_cut: Lin::hp(100e3, 1e-9, h),
            // Q70: R342 15 k, R346 680 Ω and C137 33 nF to its base; R363 10 k and C146 18 nF at its collector,
            // then C152 4.7 nF and R376 47 k.
            rev_lp: Lin::lp(10e3, 18e-9, h),
            rev_hp: Lin::hp(47e3, 4.7e-9, h),
            v139: 0.0,
            v138: 0.0,
            v143: 0.0,
            // Q68: C132 = C133 1 nF, R339 3.3 k, R340 68 k → 10.6 kHz, Q 2.3. Then C151 10 nF, R377 100 k.
            ma_hp: Lin::sk_hp(11480.0, 68e3, 6e-10, 1.0, h),
            ma_cut: Lin::hp(100e3, 10e-9, h),
            ma_top: Lin::lp(1.0 / (TAU * 30000.0), 1.0, h),
            v135: 0.0,
            v134: 0.0,
            tail: 1.0,
            len: 1.0,
            mix: Lin::mixer(0.75, 220e-12, h),
            k,
        }
    }
    fn set(&mut self, p: &VoiceParams, maracas: bool) {
        self.maracas = maracas;
        self.tail = 2f64.powf((p.decay as f64 - 0.5) * 2.0);
        self.len = 0.8 + 0.4 * p.decay.clamp(0.0, 1.0) as f64;
        self.mix = Lin::mixer(p.level, 220e-12, self.k.h);
    }
    fn step(&mut self) -> f64 {
        let h = self.k.h;
        let on = self.k.on();
        let t = self.k.t;
        let w = self.noise.next().0;
        if self.maracas {
            // C135 0.1 µF (through D67) holds Q67 on; while it is, R341 470 k fills C134 33 nF;
            // when it lets go, Q66 empties C134 (slower on the recordings than R337's 10 k would).
            // Its length hardly follows the accent on the recordings, so it starts from the same voltage.
            rc_env(&mut self.v135, on, 4.0 - VBE, 100.0, 124400.0 * self.len, 0.1e-6, h);
            if self.v135 > VBE + 0.05 {
                self.v134 += (SUPPLY - self.v134) * (1.0 - (-h / (415100.0 * 33e-9)).exp());
            } else {
                self.v134 *= (-h / (69180.0 * 33e-9)).exp();
            }
            let n = self.ma_top.tick(self.ma_hp.tick(w) + 0.02 * w) * self.v134 / SUPPLY * (self.k.vt / 4.0);
            return self.mix.tick(self.ma_cut.tick(n));
        }
        let src = 1.733 * self.bpf.tick(w);
        // The sawtooth on C144: Q73 pulls it to the negative rail at every slap, and it climbs back through R368
        // and R356 (0.15 s). Three slaps 11.5 ms apart, then the clap (timing from the recordings).
        let u = if t < 3.0 * CP_GAP { t % CP_GAP } else { t - 3.0 * CP_GAP };
        let saw = SUPPLY * (-u / (0.2835 * self.tail)).exp();
        // C143 1 µF (through Q69 and D68) empties through R362 330 k and adds to the C.P. OFFSET.
        rc_env(&mut self.v143, on, self.k.vt - 2.0 * VBE, 100.0, 830000.0 * self.tail, 1e-6, h);
        // Q71 and Q72 share R366's 0.95 mA by the difference of their bases: C144 over R368 470 k / R371 15 k
        // against C143 over R362 / R364 2.2 k and the trimmer.
        let vd = saw * 15.0 / 485.0 + self.v143 * 1.059 / 332.0 - 0.4604;
        let iabc = 0.95e-3 / (1.0 + (-vd / 0.0259).exp());
        // OTA: R372 39 k / R382 1 k divider into a tanh input stage, R383 82 k load.
        let vin = self.in_cut.tick(src) / 40.0;
        let slap = self.out_cut.tick((iabc * (vin / 0.052).tanh() * 82e3).clamp(-SUPPLY, SUPPLY));
        // The reverb: C139 18 nF (through D69) feeds C138 47 nF through R348 1 M, and that Q70's base through
        // R349 1 M; the noise comes in over R342 / R346.
        rc_env(&mut self.v139, on, self.k.vt - 2.0 * VBE, 100.0, 1e12, 18e-9, h);
        let i348 = (self.v139 - self.v138) / 1e6;
        let ib = ((self.v138 - VBE) / 1e6).max(0.0);
        self.v139 -= h * i348 / 18e-9;
        self.v138 += h * (i348 - ib) / (6.749e-08 * self.tail);
        let ic = 261.1 * ib;
        let base = src * 0.68 / 15.68 * 0.3351;
        // small signal while it is weak; it can't turn off further than off
        let i70 = (base * ic / (0.0259 + 330.0 * ic)).max(-ic);
        let rev = self.rev_hp.tick(self.rev_lp.tick(i70 * 10e3)) * 100.0 / 47.0;
        self.mix.tick(slap * 0.2691 + rev)
    }
    fn quiet(&self) -> bool {
        if self.maracas { self.k.t > 0.01 && self.v134 < 1e-3 && self.v135 < 0.2 } else { self.k.t > 1.5 }
    }
}

// ---------------------------------------------------------------------------------------------
// Cowbell (p.13)
// ---------------------------------------------------------------------------------------------

/// The manual trims them to 540 and 800 Hz (p.14); the recorded machine sits a little higher.
const COW_HZ: [f64; 2] = [550.4, 824.9];

#[derive(Clone, Debug)]
pub struct Cowbell {
    k: Clock,
    osc: [Schmitt; 2],
    vca: [Swing; 2],
    va: f64,
    cs: f64,
    bpf: Lin,
    past: [Lin; 2],
    out_cut: Lin,
    mix: Lin,
}

impl Cowbell {
    fn new(seed: u32, sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        let s = (seed % 1000) as f64 / 1000.0;
        Self {
            // TM1 with C6 22 nF, trimmed to 1.85 ms (540 Hz); TM2 with C5 18 nF, 1.25 ms (800 Hz).
            osc: [Schmitt::new(COW_HZ[0], 22e-9, s), Schmitt::new(COW_HZ[1], 18e-9, 1.0 - s)],
            // Q15 / Q14: R62/R63 33 k / 2.2 k into C32/C33 10 µF, R30/R32 470 k bias, R29/R28 100 k
            // from the envelope. The collector capacitances are not on the schematic (1 nF, estimated).
            vca: [Swing::new(470e3, 10e-6, 100e3, 1e-9, 1e-9), Swing::new(470e3, 10e-6, 100e3, 1e-9, 1e-9)],
            va: 0.0,
            cs: 1.0,
            // IC2: centre from R24 2.2 k, R25 470 k, C28 10 nF, C29 3.3 nF (862 Hz); its Q measured.
            bpf: Lin::bp(1.0 / (TAU * (2.2e3 * 470e3 * 10e-9 * 3.3e-9f64).sqrt()) * 1.228, 7.25, h),
            // What gets past it: the bright edge of the squares.
            past: [Lin::hp(1.0 / (TAU * 3149.0), 1.0, h), Lin::lp(1.0 / (TAU * 3059.0), 1.0, h)],
            // C75 1 µF into VR5 (5 k).
            out_cut: Lin::hp(5e3, 1e-6, h),
            mix: Lin::mixer(0.75, 220e-12, h),
            k,
        }
    }
    fn set(&mut self, p: &VoiceParams, detune: f64) {
        let f = tune_ext(p.tune) as f64 * detune;
        self.osc[0].set_freq(COW_HZ[0] * f);
        self.osc[1].set_freq(COW_HZ[1] * f);
        self.cs = 2f64.powf((p.decay as f64 - 0.5) * 2.0);
        self.mix = Lin::mixer(p.level, 220e-12, self.k.h);
    }
    fn step(&mut self) -> f64 {
        let h = self.k.h;
        self.k.on();
        // Envelope at R28/R29: Q1/Q2 with C9 0.47 µF, R82 33 k and C34 1 µF. That network was not
        // traced, so its shape is the one measured on the recordings (a fast fall, 14 ms, then a
        // tail, 95 ms), on top of the diode-plus-transistor drop the VCAs need before they pass anything.
        let t = self.k.t;
        let fall = 4.186 * (-t / (0.01483 * self.cs)).exp() + 0.8904 * (-t / (0.1496 * self.cs)).exp();
        let rise = (t / 0.001107).min(1.0);
        self.va = (VBE + 0.1) + (self.k.vt - VBE - (VBE + 0.1)).max(0.0) * fall * rise;
        let mut sum = 0.0;
        for i in 0..2 {
            let sq = (self.osc[i].step(h) - 2.5) * 2.2e3 / 35.2e3;
            // The 540 Hz half is the quieter one on the recordings.
            sum += self.vca[i].step(sq, self.va, h) * if i == 0 { 0.4461 } else { 1.0 };
        }
        let past = self.past[0].tick(sum);
        let past = self.past[1].tick(past);
        let y = self.bpf.tick(sum) + 0.1857 * past;
        self.mix.tick(self.out_cut.tick(y))
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.05 && self.va < VBE + 0.11
    }
}

// ---------------------------------------------------------------------------------------------
// Cymbal (p.13)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Cymbal {
    k: Clock,
    low: MetalBand,
    high: MetalBand,
    q16: Swing,
    q17: Swing,
    q18: Swing,
    ea: f64,
    ed: f64,
    ec: f64,
    tau_d: f64,
    up: Lin,
    lo: Lin,
    low_cut: Lin,
    low_lp: Lin,
    tone: f64,
    mix: Lin,
}

impl Cymbal {
    fn new(sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        Self {
            low: band_low(h),
            high: band_high(h),
            // Q16, Q17 on the high band, Q18 on the low band: C42/C44/C46 22 nF, two 1 M each for the
            // bias, R94 39 k / R88 33 k / R104 22 k from their envelopes, 1.5 nF at collector and output.
            q16: Swing::new(2e6, 22e-9, 39e3, 7.885e-10, 1.925e-09).with_base(1462.0),
            q17: Swing::new(2e6, 22e-9, 33e3, 1.213e-09, 5.293e-10).with_base(3709.0),
            q18: Swing::new(2e6, 22e-9, 22e3, 1.086e-09, 1.23e-09).with_base(510.8),
            ea: 0.0,
            ed: 0.0,
            ec: 0.0,
            tau_d: 1.0,
            // IC5: C53 = C54 1 nF, R109 18 k, R106 6.8 k, gain 1 + R110/R111 (39 k / 22 k).
            up: Lin::sk_hp(18e3, 6.8e3, 1e-9, 1.0 + 39.0 / 22.0, h),
            // IC5: C51 = C52 1 nF, R107 18 k, R113 18 k, gain 1 + R114/R115 (39 k / 39 k).
            lo: Lin::sk_hp(18e3, 18e3, 1e-9, 2.0, h),
            // Q25: C58 10 nF, then R121 10 k with C57 3.3 nF. With R123 100 k alone too much below 2 kHz
            // comes through, so the high-pass is fitted to the recordings (second order at 3 kHz).
            low_cut: Lin::sk_hp(5.36e3, 5.36e3, 1.038e-08, 1.77, h),
            low_lp: Lin::lp(10e3, 3.3e-9, h),
            tone: 0.5,
            mix: Lin::mixer(0.75, 220e-12, h),
            k,
        }
    }
    fn set(&mut self, p: &VoiceParams) {
        // CY DECAY: VR2 (2 M B) with R93 470 k on C41 1 µF. The load on Q20's base side isn't printed;
        // 2.4 M gives the recordings' times.
        self.tau_d = 1e-6 * par(470e3 + 2e6 * p.decay.clamp(0.0, 1.0) as f64, 2.01e+06);
        self.tone = p.tone.clamp(0.0, 1.0) as f64;
        self.mix = Lin::mixer(p.level, 220e-12, self.k.h);
    }
    fn step(&mut self, metal: f64) -> f64 {
        let h = self.k.h;
        let on = self.k.on();
        let e = self.k.vt - VBE;
        // Strike: C38 1 µF through R94 39 k; the recordings fall 3.2 times slower than that pair alone.
        // Ring: C41 with the DECAY pot, for Q17 directly and for Q18 through R105 33 k into C45 2.2 µF.
        rc_env(&mut self.ea, on, e, 100.0, 2.477 * 39e3, 1e-6, h);
        rc_env(&mut self.ed, on, e, 100.0, self.tau_d / 1e-6, 1e-6, h);
        self.ec += (self.ed - self.ec) * (1.0 - (-h / (33e3 * 2.2e-6)).exp());
        let hi = self.high.tick(metal);
        let lo = self.low.tick(metal);
        let a = self.q16.step(hi, self.ea, h);
        let b = self.q17.step(hi, self.ed, h);
        let c = self.q18.step(lo, self.ec, h);
        // CY TONE (VR4, 20 k B) brings the strike forward, takes a little off the ring and loads the low
        // band. How the pot joins the two IC5 filters isn't clear from the drawing: these amounts are
        // fitted to 25 recordings of a real machine (five TONE by five DECAY positions).
        let x = self.tone;
        let up = self.up.tick(a);
        let dn = self.lo.tick(a * (5.43 + 12.29 * x) + b * (1.0 - 0.4589 * x));
        let low = 1.043 * (1.0 - 0.5792 * x * x) * self.low_lp.tick(self.low_cut.tick(c));
        let bright = dn - 22.36 * x * up;
        self.mix.tick(bright + low)
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.1 && self.ed < VBE && self.ea < VBE
    }
}

// ---------------------------------------------------------------------------------------------
// Open and closed hi-hat (p.13)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Hat {
    closed: bool,
    k: Clock,
    band: MetalBand,
    vca: Swing,
    env: f64,
    rd: f64,
    choked: bool,
    filt: Lin,
    cut: Lin,
    soft: Lin,
    low_cut: Lin,
    past: f64,
    sill: f64,
    mix: Lin,
}

impl Hat {
    fn new(closed: bool, sr: f32) -> Self {
        let k = Clock::new(sr);
        let h = k.h;
        Self {
            closed,
            band: band_high(h),
            // Q27 / Q30: C67 / C71 22 nF, R148+R149 / R150+R151 (1 M each), R144 / R142 33 k,
            // C65+C64 / C70+C69 1.5 nF.
            vca: Swing::new(1.48e+06, 22e-9, 33e3, if closed { 4.5e-09 } else { 1.5e-9 }, 1.5e-9).with_base(if closed { 2000.0 } else { 1e3 }),
            env: 0.0,
            rd: 1.0,
            choked: false,
            // OH: C66 = C68 1.5 nF, R147 2.7 k, R146 68 k (7.8 kHz, Q 2.5); C80 470 pF into R160 39 k.
            // CH: C72 = C73 1 nF, R153 2.7 k, R155 68 k (11.7 kHz); C74 470 pF into R162 33 k.
            filt: if closed { Lin::sk_hp(2.7e3, 68e3, 9.297e-10, 1.0, h) } else { Lin::sk_hp(2.7e3, 68e3, 1.5e-9, 1.0, h) },
            cut: if closed { Lin::hp(33e3, 470e-12, h) } else { Lin::hp(39e3, 470e-12, h) },
            // Fitted to the recordings: a softer top, and a little of the band past the filter.
            soft: Lin::lp(1.0 / (TAU * (if closed { 3442.0 } else { 11090.0 })), 1.0, h),
            past: (if closed { 0.003752 } else { 0.1916 }),
            sill: if closed { 0.0 } else { 0.4233 },
            low_cut: Lin::sk_hp(1.0 / (TAU * 2500.0), 1.0 / (TAU * 2500.0), 1.0, 1.4, h),
            mix: Lin::mixer(0.75, 220e-12, h),
            k,
        }
    }
    fn set(&mut self, p: &VoiceParams) {
        let d = p.decay.clamp(0.0, 1.0) as f64;
        // OH DECAY: VR3 (2 M B) + R134 100 k, with R139 1 M across, on C62 0.47 µF.
        // CH: C63 0.47 µF through R141 + R142 (33 k each; path estimated; the manual's 50 ms). DECAY is
        // the plug-in's extra: scaled.
        self.rd = if self.closed { 0.7935 * 66e3 * 2f64.powf((d - 0.5) * 2.0) } else { 2.521 * par(100e3 + 2e6 * d, 1e6) };
        self.choked = false;
        self.mix = Lin::mixer(p.level, 220e-12, self.k.h);
    }
    fn step(&mut self, metal: f64) -> f64 {
        let h = self.k.h;
        let on = self.k.on();
        // The closed hat empties C62 through Q22/Q23 and R133 10 k.
        let rd = if self.choked { 10e3 } else { self.rd };
        rc_env(&mut self.env, on, self.k.vt - VBE, 100.0, rd, 0.47e-6, h);
        let s = self.band.tick(metal);
        // The VCA lets go before the envelope is out, so the sound closes sooner than it fades.
        let y = self.vca.step(s, (self.env - self.sill * (self.k.vt - VBE)).max(0.0), h);
        let y = self.cut.tick(self.filt.tick(y) + self.past * self.low_cut.tick(y));
        self.mix.tick(self.soft.tick(y))
    }
    fn quiet(&self) -> bool {
        self.k.t > 0.02 && self.env < VBE + self.sill * (self.k.vt - VBE)
    }
}

// ---------------------------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------------------------

/// One instrument's circuit.
#[derive(Clone, Debug)]
pub enum Circuit {
    Bd(BassDrum),
    Sd(Snare),
    Tom(Tom),
    Rs(RimClave),
    Cp(ClapMaracas),
    Cb(Cowbell),
    Cy(Cymbal),
    Hat(Hat),
}

impl Circuit {
    pub fn new(inst: Inst, seed: u32, sr: f32) -> Self {
        match inst {
            Inst::Bd => Circuit::Bd(BassDrum::new(sr)),
            Inst::Sd => Circuit::Sd(Snare::new(seed, sr)),
            Inst::Lt => Circuit::Tom(Tom::new(0, seed, sr)),
            Inst::Mt => Circuit::Tom(Tom::new(1, seed, sr)),
            Inst::Ht => Circuit::Tom(Tom::new(2, seed, sr)),
            Inst::Rs => Circuit::Rs(RimClave::new(sr)),
            Inst::Cp => Circuit::Cp(ClapMaracas::new(seed, sr)),
            Inst::Cb => Circuit::Cb(Cowbell::new(seed, sr)),
            Inst::Cy => Circuit::Cy(Cymbal::new(sr)),
            Inst::Oh => Circuit::Hat(Hat::new(false, sr)),
            Inst::Ch => Circuit::Hat(Hat::new(true, sr)),
        }
    }

    /// Knobs (and the alternate sound) before a hit; `detune` > 1 raises the pitch (worn parts).
    pub fn set(&mut self, p: &VoiceParams, alt: bool, detune: f32) {
        let d = detune as f64;
        match self {
            Circuit::Bd(c) => c.set_knobs(p.decay, p.tone, tune_ext(p.tune) * detune),
            Circuit::Sd(c) => c.set(p, d),
            Circuit::Tom(c) => c.set(p, alt, d),
            Circuit::Rs(c) => c.set(p, alt, d),
            Circuit::Cp(c) => c.set(p, alt),
            Circuit::Cb(c) => c.set(p, d),
            Circuit::Cy(c) => c.set(p),
            Circuit::Hat(c) => c.set(p),
        }
    }

    /// The trigger pulse: `volts` from the accent bus (4 V, up to 14 V), `len` seconds.
    pub fn trigger(&mut self, volts: f32, len: f32) {
        match self {
            Circuit::Bd(c) => c.trigger(volts, len),
            Circuit::Sd(c) => c.k.trigger(volts, len),
            Circuit::Tom(c) => c.k.trigger(volts, len),
            Circuit::Rs(c) => c.k.trigger(volts, len),
            Circuit::Cp(c) => c.k.trigger(volts, len),
            Circuit::Cb(c) => c.k.trigger(volts, len),
            Circuit::Cy(c) => c.k.trigger(volts, len),
            Circuit::Hat(c) => c.k.trigger(volts, len),
        }
    }

    /// The closed hat cuts the open one.
    pub fn choke(&mut self) {
        if let Circuit::Hat(c) = self {
            c.choked = true;
        }
    }

    /// One output sample; `metal` is the shared oscillators' sum for this sample.
    pub fn tick(&mut self, metal: f32) -> f32 {
        let m = metal as f64 * METAL_VOLTS;
        macro_rules! run {
            ($c:expr, $s:expr) => {{
                let n = $c.k.over;
                let mut acc = 0.0;
                for _ in 0..n {
                    acc += $s;
                }
                (acc / n as f64) as f32
            }};
        }
        match self {
            Circuit::Bd(c) => c.tick(),
            Circuit::Sd(c) => run!(c, c.step()),
            Circuit::Tom(c) => run!(c, c.step()),
            Circuit::Rs(c) => run!(c, c.step()),
            Circuit::Cp(c) => run!(c, c.step()),
            Circuit::Cb(c) => run!(c, c.step()),
            Circuit::Cy(c) => run!(c, c.step(m)),
            Circuit::Hat(c) => run!(c, c.step(m)),
        }
    }

    pub fn is_quiet(&self) -> bool {
        match self {
            Circuit::Bd(c) => c.is_quiet(),
            Circuit::Sd(c) => c.quiet(),
            Circuit::Tom(c) => c.quiet(),
            Circuit::Rs(c) => c.quiet(),
            Circuit::Cp(c) => c.quiet(),
            Circuit::Cb(c) => c.quiet(),
            Circuit::Cy(c) => c.quiet(),
            Circuit::Hat(c) => c.quiet(),
        }
    }
}

