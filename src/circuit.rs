//! Component-level circuit models ("Circuit" sound engine).
//!
//! Instead of reproducing the measured sound, these voices solve the machine's circuit: every
//! resistor, capacitor, diode and transistor of a voice on the schematic (service manual p.9),
//! with the op-amps' output limits, sample by sample. The knobs move the real parts
//! (DECAY is VR6, TONE is VR5), and the pitch glide, click, accent and retrigger behaviour come out
//! of the circuit instead of being written in.
//!
//! Solved with nodal analysis; capacitors use the trapezoidal rule, the transistor Q43 is
//! linearised and iterated (Newton) every step. Runs at four times 48 kHz inside.
//! The bass drum is here; the other voices are in `voices.rs`.

pub mod voices;
pub use voices::Circuit;

/// Supply rails of the voice board (B2 = +15 V, −B2 = −15 V) and where the 4558 op-amps saturate.
const SUPPLY: f64 = 15.0;
const OPAMP_SAT: f64 = 13.5;
/// A silicon junction.
const VBE: f64 = 0.6;
/// Inverse-mode current gain of Q43 (2SC458, estimated) and the knee of the junctions' soft model.
const BETA_R: f64 = 2.0;
const KNEE: f64 = 0.025;

/// Bass drum, parts from the service manual p.9.
mod bd {
    // Pulse shaper: C40 ∥ R163 in series, R162 to ground, D53 clamps negative swings.
    pub const C40: f64 = 15e-9;
    pub const R163: f64 = 100e3;
    pub const R162: f64 = 4.7e3;
    /// Q41's base divider R157 + R158: what loads Q40's collector when Q40 is off.
    pub const R_OFF: f64 = 8.2e3 + 2.7e3;
    // Bridged-T around IC12 (pins 1–3): C41, C42 in series from − to the output, R167 across them,
    // R166 + R165 from their middle to ground, Q43 across R165.
    pub const C41: f64 = 15e-9;
    pub const C42: f64 = 15e-9;
    pub const R167: f64 = 1e6;
    pub const R166: f64 = 6.8e3;
    pub const R165: f64 = 47e3;
    pub const R159: f64 = 100e3;
    // Retrigger: Q41/Q42 with C38, R156, R160; C39 and D52 into the bridged-T through R161.
    pub const C38: f64 = 0.1e-6;
    pub const R156: f64 = 1e6;
    pub const R160: f64 = 22e3;
    pub const C39: f64 = 0.033e-6;
    pub const R161: f64 = 1e6;
    // Feedback buffer IC12 (pins 5–7): R164 in, R169 ∥ VR6 (DECAY, 500 kΩ B) back, R170 to the T.
    pub const R164: f64 = 47e3;
    pub const R169: f64 = 47e3;
    pub const VR6: f64 = 500e3;
    pub const R170: f64 = 470e3;
    // TONE: R171, VR5 (10 kΩ) ∥ R172 (10 kΩ), C45 to ground.
    pub const R171: f64 = 220.0;
    pub const VR5: f64 = 10e3;
    pub const R172: f64 = 10e3;
    pub const C45: f64 = 0.1e-6;
    // Coupling into LEVEL: C47 0.47 µF into VR4; VR4's value is not printed, 50 kΩ assumed.
    pub const C47: f64 = 0.47e-6;
    pub const VR4: f64 = 50e3;
}

/// Smooth "max(0, v)": a junction that turns on gradually.
#[inline]
fn soft(v: f64) -> (f64, f64) {
    let z = v / KNEE;
    if z > 30.0 {
        (v, 1.0)
    } else {
        let e = z.exp();
        (KNEE * (1.0 + e).ln(), e / (1.0 + e))
    }
}

/// The TR-808 bass drum circuit.
#[derive(Clone, Debug)]
pub struct BassDrum {
    h: f64,
    over: usize,
    /// Trigger pulse still to go (s) and its height (the accent bus, 4–14 V).
    pulse: f64,
    vtrig: f64,
    // Capacitor voltages and currents (trapezoidal history).
    v40: f64,
    i40: f64,
    v41: f64,
    i41: f64,
    v42: f64,
    i42: f64,
    v39: f64,
    i39: f64,
    v38: f64,
    // Node voltages.
    m: f64,
    o: f64,
    n: f64,
    r: f64,
    // Tone and coupling.
    tone: f64,
    hp: f64,
    hp_in: f64,
    // Knobs, as part values.
    g_fb: f64,
    r_tone: f64,
    /// Capacitor tolerance (ageing): C41 and C42 scaled by this.
    c_scale: f64,
}

impl Default for BassDrum {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl BassDrum {
    pub fn new(sr: f32) -> Self {
        let mut b = Self {
            h: 0.0,
            over: 1,
            pulse: 0.0,
            vtrig: 0.0,
            v40: 0.0,
            i40: 0.0,
            v41: 0.0,
            i41: 0.0,
            v42: 0.0,
            i42: 0.0,
            v39: 0.1,
            i39: 0.0,
            v38: VBE + 0.05,
            m: 0.0,
            o: 0.0,
            n: 0.0,
            r: 0.0,
            tone: 0.0,
            hp: 0.0,
            hp_in: 0.0,
            g_fb: 0.0,
            r_tone: 0.0,
            c_scale: 1.0,
        };
        b.set_sample_rate(sr);
        b.set_knobs(0.5, 0.5, 1.0);
        b
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.over = ((192_000.0 / sr.max(1.0)).ceil() as usize).max(1);
        self.h = 1.0 / (sr as f64 * self.over as f64);
    }

    /// DECAY and TONE (0..1) as the pots' resistance; `detune` > 1 raises the pitch (worn parts).
    pub fn set_knobs(&mut self, decay: f32, tone: f32, detune: f32) {
        use bd::*;
        // VR6 is linear (B). Inverting gain of the feedback buffer: (R169 ∥ VR6) / R164.
        let vr6 = VR6 * decay.clamp(0.0, 1.0) as f64;
        self.g_fb = if vr6 < 1.0 { 0.0 } else { (R169 * vr6 / (R169 + vr6)) / R164 };
        // VR5: the brighter the knob, the less resistance; reverse-log taper (estimated).
        let vr5 = VR5 * (1.0 - tone.clamp(0.0, 1.0) as f64).powf(2.5);
        self.r_tone = R171 + vr5 * R172 / (vr5 + R172);
        // f ∝ 1/C
        self.c_scale = 1.0 / (detune.clamp(0.5, 2.0) as f64);
    }

    /// A trigger pulse of `volts` (4 V without accent, up to 14 V at full ACCENT) lasting `len` s.
    pub fn trigger(&mut self, volts: f32, len: f32) {
        self.vtrig = volts as f64;
        self.pulse = len as f64;
    }

    /// Is anything still moving?
    pub fn is_quiet(&self) -> bool {
        self.pulse <= 0.0 && self.o.abs() < 2e-5 && self.m.abs() < 2e-5 && self.tone.abs() < 2e-5 && self.r.abs() < 1e-3
    }

    /// One output sample (volts at the LEVEL pot, before it).
    pub fn tick(&mut self) -> f32 {
        let mut acc = 0.0;
        for _ in 0..self.over {
            acc += self.step();
        }
        (acc / self.over as f64) as f32
    }

    fn step(&mut self) -> f64 {
        use bd::*;
        let h = self.h;
        let on = self.pulse > 0.0;
        self.pulse -= h;

        // --- Pulse shaper (Q40 collector s → C40 ∥ R163 → x, R162 and D53 to ground) ---
        let g40 = 2.0 * C40 / h;
        let j40 = g40 * self.v40 + self.i40;
        let gp = g40 + 1.0 / R163;
        let gx = 1.0 / R162;
        let (s, mut x);
        if on {
            s = self.vtrig;
            x = (gp * s - j40) / (gp + gx);
        } else {
            let gs = 1.0 / R_OFF;
            // (gs+gp) s − gp x = j40 ; −gp s + (gp+gx) x = −j40
            let det = (gs + gp) * (gp + gx) - gp * gp;
            x = ((gs + gp) * -j40 + gp * j40) / det;
            if x < -VBE {
                x = -VBE;
                s = (j40 + gp * x) / (gs + gp);
            } else {
                s = (j40 + gp * x) / (gs + gp);
            }
        }
        if x < -VBE {
            x = -VBE;
        }
        self.v40 = s - x;
        self.i40 = g40 * self.v40 - j40;

        // --- Retrigger timing: Q41 (on while s is up) empties C38; R156 refills it until Q42 conducts ---
        let q41 = s * R_OFF.recip() * 2.7e3 > VBE;
        if q41 {
            self.v38 += (0.1 - self.v38) * (1.0 - (-h / 30e-6).exp());
        } else if self.v38 < VBE + 0.05 {
            self.v38 += (SUPPLY - self.v38) * (1.0 - (-h / (R156 * C38)).exp());
        }
        let q42 = ((self.v38 - (VBE - 0.15)) / 0.2).clamp(0.0, 1.0);
        // Q42's collector: R160 from B2, held by Q43's base through R159 when Q42 is off.
        let high = VBE + (SUPPLY - VBE) * R159 / (R159 + R160);
        let y = 0.1 + (1.0 - q42) * (high - 0.1);

        // C39 + D52 → R161 → the middle of the T (uses the last value of m).
        let g39 = 2.0 * C39 / h;
        let j39 = g39 * self.v39 + self.i39;
        let mut r = (g39 * y - j39 + self.m / R161) / (g39 + 1.0 / R161);
        if r > VBE {
            r = VBE;
        }
        self.v39 = y - r;
        self.i39 = g39 * self.v39 - j39;
        self.r = r;

        // --- Bridged-T and IC12 ---
        let ga = 2.0 * C41 * self.c_scale / h;
        let gb = 2.0 * C42 * self.c_scale / h;
        let j41 = ga * self.v41 + self.i41;
        let j42 = gb * self.v42 + self.i42;
        let gfb = self.g_fb / R170;
        // Q43 forward: switched by Q42's collector through R159.
        let fwd = ((y - VBE - 0.1) / 1.0).clamp(0.0, 1.0) / 30.0;
        let mut n0 = self.n;
        let (mut m, mut o, mut u) = (self.m, self.o, x);
        for _ in 0..3 {
            // Current leaving n through Q43 = gq·n + iq, linearised at n0.
            // Inverse mode: the base (at most one junction above ground) pulls n up when n swings negative.
            let (sp, ds) = soft(y.min(VBE + 0.05) - VBE - n0);
            let k = (1.0 + BETA_R) / R159;
            let i_n0 = fwd * n0 - k * sp;
            let gq = fwd + k * ds;
            let iq = i_n0 - gq * n0;
            let dn = 1.0 / R166 + 1.0 / R165 + gq;
            let b1 = (1.0 / R166) / dn;
            let b0 = -iq / dn;
            let common = 1.0 / R166 - b1 / R166 + 1.0 / R161 + 1.0 / R170;
            // Linear region: v− = x, o = a0 + a1 m.
            let a1 = -R167 * ga;
            let a0 = x + R167 * (ga * x - j41);
            let cm = ga + gb + common + (gfb - gb) * a1;
            let cc = -ga * x + j41 + j42 - b0 / R166 - r / R161 + (gfb - gb) * a0;
            m = -cc / cm;
            o = a0 + a1 * m;
            u = x;
            if o.abs() > OPAMP_SAT {
                // Output at the rail: v− is free.
                o = o.clamp(-OPAMP_SAT, OPAMP_SAT);
                let d = ga + 1.0 / R167;
                let c1 = ga / d;
                let c0 = (j41 + o / R167) / d;
                let cm = ga + gb - ga * c1 + common;
                let cc = -ga * c0 + j41 - gb * o + j42 - b0 / R166 - r / R161 + gfb * o;
                m = -cc / cm;
                u = c0 + c1 * m;
            }
            n0 = b0 + b1 * m;
        }
        self.n = n0;
        self.m = m;
        self.o = o;
        self.v41 = u - m;
        self.i41 = ga * self.v41 - j41;
        self.v42 = o - m;
        self.i42 = gb * self.v42 - j42;

        // --- TONE low-pass, then C47 into LEVEL ---
        let a = 1.0 - (-h / (self.r_tone * C45)).exp();
        self.tone += a * (o - self.tone);
        let c = (-h / (C47 * VR4)).exp();
        self.hp = c * (self.hp + self.tone - self.hp_in);
        self.hp_in = self.tone;
        self.hp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zero crossings → frequency over a window.
    fn freq(x: &[f32], sr: f32, from: f32, to: f32) -> f32 {
        let (a, b) = ((from * sr) as usize, (to * sr) as usize);
        let mut cross = vec![];
        for i in a..b - 1 {
            if x[i] <= 0.0 && x[i + 1] > 0.0 {
                cross.push(i as f32 + x[i] / (x[i] - x[i + 1]));
            }
        }
        if cross.len() < 2 {
            return 0.0;
        }
        (cross.len() - 1) as f32 * sr / (cross[cross.len() - 1] - cross[0])
    }

    fn hit(decay: f32, tone: f32, volts: f32) -> Vec<f32> {
        let sr = 48_000.0;
        let mut bd = BassDrum::new(sr);
        bd.set_knobs(decay, tone, 1.0);
        bd.trigger(volts, 0.001);
        (0..(sr * 1.5) as usize).map(|_| bd.tick()).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Time for the ring to fall by 1/e, from the RMS of 20 ms windows.
    fn tau(x: &[f32], sr: f32) -> f32 {
        let w = (0.02 * sr) as usize;
        let start = (0.03 * sr) as usize;
        let r0 = rms(&x[start..start + w]);
        let mut i = start;
        while i + w < x.len() && rms(&x[i..i + w]) > r0 / std::f32::consts::E {
            i += w / 4;
        }
        (i - start) as f32 / sr
    }

    #[test]
    fn bass_drum_circuit_rings_like_the_machine() {
        let sr = 48_000.0;
        let x = hit(0.5, 0.5, 4.0);
        let peak = x.iter().fold(0f32, |a, v| a.max(v.abs()));
        let early = freq(&x, sr, 0.008, 0.06);
        let late = freq(&x, sr, 0.2, 0.5);
        println!("peak {peak:.2} V, pitch {early:.1} Hz early, {late:.1} Hz late");
        assert!(peak > 0.5 && peak < 14.0, "peak {peak}");
        // Service manual: 56 Hz; recordings: about 50 Hz once it has settled.
        assert!((45.0..60.0).contains(&late), "late pitch {late}");
        assert!(early >= late - 0.5, "the pitch must not rise: {early} → {late}");
        // DECAY sets the length: the manual's 50–800 ms range and the recordings' order.
        let taus: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|&d| tau(&hit(d, 0.5, 4.0), sr)).collect();
        println!("decay τ: {taus:?}");
        for w in taus.windows(2) {
            assert!(w[1] > w[0], "DECAY must lengthen the sound: {taus:?}");
        }
        assert!(taus[0] < 0.04 && taus[4] > 0.25, "{taus:?}");
        // TONE brightens the attack.
        let dull = hit(0.5, 0.0, 4.0);
        let bright = hit(0.5, 1.0, 4.0);
        // Energy above about 1 kHz in the first 5 ms (one-pole high-pass).
        let hf = |x: &[f32]| {
            let c = (-std::f32::consts::TAU * 1000.0 / sr).exp();
            let (mut y, mut last, mut e) = (0f32, 0f32, 0f32);
            for &v in &x[..(0.005 * sr) as usize] {
                y = c * (y + v - last);
                last = v;
                e += y * y;
            }
            e
        };
        println!("click energy: TONE 0 {:.4}, TONE 10 {:.4}", hf(&dull), hf(&bright));
        assert!(hf(&bright) > 2.0 * hf(&dull));
        // Accent: a higher pulse gives a louder hit.
        let loud = hit(0.5, 0.5, 14.0);
        let pk = |x: &[f32]| x.iter().fold(0f32, |a, v| a.max(v.abs()));
        println!("accent peak {:.2} V vs {:.2} V", pk(&loud), pk(&x));
        assert!(pk(&loud) > 1.4 * pk(&x));
        // And it stops.
        let mut bd = BassDrum::new(sr);
        bd.set_knobs(0.5, 0.5, 1.0);
        bd.trigger(4.0, 0.001);
        let mut n = 0;
        while !bd.is_quiet() && n < (sr * 10.0) as usize {
            bd.tick();
            n += 1;
        }
        assert!(n < (sr * 6.0) as usize, "never went quiet");
    }
}
