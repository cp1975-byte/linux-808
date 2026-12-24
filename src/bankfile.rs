//! Reads bank files saved by the original plug-in ("KoaBankFile00003" + "PG-TR808", .bin), so a
//! person can import banks from their own copy (BANK → Import…). Layout (see MECHANICS.md):
//! 0x18 start; 128 kit records of 2657 bytes, then 128 pattern records of 48931 bytes.
//! Every value is stored as 4-bit nibbles, most significant first (int2x4 = 2 bytes, int8x4 = 8 …).
//! Checked against the nine converted banks: same patterns, steps, tempo, swing, accent and kits.

use crate::engine::{step_from_code, Kit, Pattern, Scale, ACCENT, INSTS, KITS, PATTERNS, STEPS, VARS};
use crate::export::Bank;
use crate::synth::VoiceParams;

const MAGIC: &[u8] = b"KoaBankFile";
const START: usize = 0x18;
const KIT_REC: usize = 2657;
const PTN_REC: usize = 48931;
const SLOTS: usize = 128;
/// Start of instCommon[0] in a kit record (16-byte name first), 53 bytes per instrument.
const INST_COMMON: usize = 663;
const INST_COMMON_LEN: usize = 53;
/// saveKit (BD ATTACK, SD SNAPPY, TOM COLOR, INST0..10 BOOST, …) at the end of a kit record.
const SAVE_KIT: usize = KIT_REC - 256;
/// ptnCmn starts after the 16-byte name; each variation is 4872 bytes after ptnCmn (193 bytes).
const PTN_CMN: usize = 16;
const PTN_VAR: usize = 16 + 193;
const PTN_VAR_LEN: usize = 4872;
/// The original's instrument order (BD SD LT MT HT RS CP CH OH CY CB) → ours (… CB CY OH CH).
const ORIG_TO_OURS: [usize; INSTS] = [0, 1, 2, 3, 4, 5, 6, 10, 9, 8, 7];
/// Alternate sound numbers in INST TONE: low/mid/high conga, claves, maracas.
const ALT_TONE: [(usize, u32); 5] = [(2, 9), (3, 10), (4, 11), (5, 16), (6, 18)];
/// Steps quieter than this are weak beats (normal 0x50, weak 0x32).
const WEAK_BELOW: u32 = 64;

pub fn is_original_bank(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC) && bytes.len() >= START + SLOTS * (KIT_REC + PTN_REC)
}

fn nib(b: &[u8], o: usize, n: usize) -> u32 {
    b[o..o + n].iter().fold(0, |v, x| (v << 4) | (x & 15) as u32)
}

fn name(rec: &[u8]) -> Option<String> {
    let raw = String::from_utf8_lossy(&rec[..16]).trim_end_matches([' ', '\0']).to_string();
    // empty slots are "----------------"
    if raw.chars().all(|c| c == '-') && !raw.is_empty() {
        None
    } else {
        Some(raw)
    }
}

fn unit(v: u32) -> f32 {
    (v.min(255) as f32 / 255.0 * 10_000.0).round() / 10_000.0
}

fn read_kit(rec: &[u8], name: String) -> Kit {
    let mut kit = Kit { name, params: vec![VoiceParams::default(); INSTS], ..Kit::default() };
    let tone_sel = |i: usize| nib(rec, INST_COMMON + INST_COMMON_LEN * i, 4);
    for i in 0..INSTS {
        let b = INST_COMMON + INST_COMMON_LEN * i;
        let tune = nib(rec, b + 4, 2);
        let mut p = VoiceParams {
            level: unit(nib(rec, b + 8, 2)),
            tune: unit(tune),
            tone: 0.5,
            decay: unit(nib(rec, b + 6, 2)),
            snappy: 0.5,
            gain: unit(nib(rec, SAVE_KIT + 6 + 2 * i, 2)),
            pan: unit(nib(rec, b + 12, 2)),
        };
        match i {
            0 => p.tone = unit(nib(rec, SAVE_KIT, 2)), // BD ATTACK
            1 => {
                // SD: the TUNE value is the TONE knob; SNAPPY lives in saveKit
                p.tone = unit(tune);
                p.tune = 0.5;
                p.snappy = unit(nib(rec, SAVE_KIT + 2, 2));
            }
            9 => {
                // CY: the TUNE value is the TONE knob
                p.tone = unit(tune);
                p.tune = 0.5;
            }
            _ => {}
        }
        kit.params[ORIG_TO_OURS[i]] = p;
    }
    for (i, code) in ALT_TONE {
        let on = tone_sel(i) == code;
        match i {
            2..=4 => kit.conga[i - 2] = on,
            5 => kit.claves = on,
            _ => kit.maracas = on,
        }
    }
    kit
}

fn read_pattern(rec: &[u8], name: String) -> Pattern {
    let mut p = Pattern::new(&name);
    let c = PTN_CMN;
    p.tempo = Some(nib(rec, c + 16, 4) as f32 / 10.0);
    p.scale = match nib(rec, c + 22, 1) {
        0 => Scale::SixteenthTriplet,
        1 => Scale::EighthTriplet,
        3 => Scale::ThirtySecond,
        _ => Scale::Sixteenth,
    };
    let sh = nib(rec, c + 35, 2) as f32;
    p.shuffle = Some((((sh - 128.0) / 127.0).max(0.0) * 10_000.0).round() / 10_000.0);
    p.accent = Some(unit(nib(rec, c + 132, 2)));
    for v in 0..VARS.min(8) {
        let vb = PTN_VAR + v * PTN_VAR_LEN;
        let last = (nib(rec, c + 67 + v, 1) as usize + 1).clamp(1, STEPS);
        for i in 0..INSTS {
            let tr = &mut p.vars[v].tracks[ORIG_TO_OURS[i]];
            tr.last = last;
            for st in 0..STEPS {
                let w = nib(rec, vb + 8 + i * 128 + st * 8, 8);
                let lv = w & 0xff;
                if lv == 0 {
                    continue;
                }
                let weak = lv < WEAK_BELOW;
                let sub = (w >> 8) & 15;
                let flam = (w >> 15) & 1 == 1 || sub == 1;
                let code = match (sub, flam, weak) {
                    (2..=4, _, false) => char::from(b'0' + sub as u8),
                    (2..=4, _, true) => char::from(b'a' + sub as u8 - 2),
                    (_, true, false) => 'f',
                    (_, true, true) => 'g',
                    (_, false, true) => 'w',
                    _ => 'x',
                };
                tr.steps[st] = step_from_code(code);
            }
        }
        let acc = nib(rec, vb, 4);
        let weak = nib(rec, vb + 4, 4);
        let tr = &mut p.vars[v].tracks[ACCENT];
        tr.last = last;
        for st in 0..STEPS {
            if (acc >> st) & 1 == 1 {
                tr.steps[st] = step_from_code(if (weak >> st) & 1 == 1 { 'w' } else { 'x' });
            }
        }
    }
    p
}

/// Read an original bank file into a LINUX-8080 bank (empty slots stop the list; the rest is padded).
pub fn read_original_bank(bytes: &[u8], bank_name: &str) -> Result<Bank, String> {
    if !is_original_bank(bytes) {
        return Err("not a bank file from the original plug-in".into());
    }
    let mut kits = Vec::new();
    for k in 0..SLOTS {
        let rec = &bytes[START + k * KIT_REC..START + (k + 1) * KIT_REC];
        let Some(n) = name(rec) else { break };
        kits.push(read_kit(rec, n));
    }
    let ps = START + SLOTS * KIT_REC;
    let mut patterns = Vec::new();
    for k in 0..SLOTS {
        let rec = &bytes[ps + k * PTN_REC..ps + (k + 1) * PTN_REC];
        let Some(n) = name(rec) else { break };
        patterns.push(read_pattern(rec, n));
    }
    if patterns.is_empty() && kits.is_empty() {
        return Err("the bank file is empty".into());
    }
    patterns.truncate(PATTERNS);
    while patterns.len() < PATTERNS {
        patterns.push(Pattern::new(&format!("Pattern {:02}", patterns.len() + 1)));
    }
    kits.truncate(KITS);
    while kits.len() < KITS {
        kits.push(Kit { name: format!("Kit {:02}", kits.len() + 1), ..Kit::default() });
    }
    Ok(Bank { name: bank_name.to_string(), patterns, kits })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When the person's own bank files are next to the project, importing one gives exactly the
    /// converted bank that is built in (patterns, steps, tempo, swing, accent and kits).
    #[cfg(feature = "original-banks")]
    #[test]
    fn imported_bank_matches_the_converted_one() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference/~Techno.bin");
        let Ok(bytes) = std::fs::read(&path) else { return };
        let bank = read_original_bank(&bytes, "Techno").unwrap();
        let i = crate::engine::FACTORY_BANKS.iter().position(|(n, _)| *n == "Techno").unwrap();
        let (pats, kits) = crate::engine::factory_bank(i);
        for k in 0..33 {
            assert!(bank.patterns[k].vars[..8] == pats[k].vars[..8], "pattern {k} steps");
            assert_eq!(bank.patterns[k].tempo, pats[k].tempo, "pattern {k} tempo");
            assert_eq!(bank.patterns[k].shuffle, pats[k].shuffle, "pattern {k} swing");
            assert_eq!(bank.patterns[k].accent, pats[k].accent, "pattern {k} accent");
            assert_eq!(bank.patterns[k].scale, pats[k].scale, "pattern {k} scale");
            assert_eq!(bank.kits[k].params, kits[k].params, "kit {k}");
            assert_eq!((bank.kits[k].conga, bank.kits[k].claves, bank.kits[k].maracas), (kits[k].conga, kits[k].claves, kits[k].maracas));
        }
        assert_eq!(bank.patterns[0].name, "Basic Tech");
    }

    #[test]
    fn other_files_are_refused() {
        assert!(read_original_bank(b"not a bank", "x").is_err());
    }
}
