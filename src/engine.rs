//! Pattern memory, the step sequencer and the mixer (see MECHANICS.md).

use crate::trig::{Trig, TrigOptions};
use crate::synth::{soft_limit, Metal, Inst, Voice, VoiceParams, INSTRUMENTS};
use serde::{Deserialize, Serialize};

pub const STEPS: usize = 16;
pub const INSTS: usize = 11;
/// Track index of TOTAL ACCENT (tracks 0..11 are the instruments).
pub const ACCENT: usize = 11;
pub const TRACKS: usize = 12;
pub const VARS: usize = 8;
/// Pattern memory: the original's 32 preset patterns, then 3 of ours, then empty slots.
pub const PATTERNS: usize = 64;
/// Kit memory: the original's 10 preset kits, then 8 of ours, then empty slots
/// (64, so every one of the original's banks fits: the largest has 33 kits).
pub const KITS: usize = 64;
/// Where our own demo patterns start (after the original's presets).
pub const DEMO_START: usize = if cfg!(feature = "original-banks") { 32 } else { 0 };
pub const TEMPO_MIN: f32 = 30.0;
pub const TEMPO_MAX: f32 = 300.0;

/// GAIN (PANEL view), measured on Roland's plug-in (COMPARISON-ROLAND-PLUGIN.md). The knob has
/// steps −128…127. Each step below the centre cuts 0.625 dB (−40 dB at −64; −128 is silent). Each
/// step above it adds 0.3 dB of drive into a saturator, so the top of the range distorts hard.
pub const GAIN_CUT_DB_PER_STEP: f32 = 0.625;
pub const GAIN_DRIVE_DB_PER_STEP: f32 = 0.3;
/// Where the output of a voice flattens, in the MASTER mix's units: 2.6 dB above the bass drum's normal peak, as
/// in Roland's plug-in, where a full snare and the clap both stop there whatever GAIN is. With an accent it
/// rises as the voice does, so that accents keep their size.
pub const CEILING: f32 = 0.33;
/// Straight up to about two thirds of the ceiling, then bends towards it.
fn saturate(x: f32, ceiling: f32) -> f32 {
    let r = x / ceiling;
    let r2 = r * r;
    x / (1.0 + r2 * r2).sqrt().sqrt()
}

/// GAIN knob (0..1) → its step, −128…127.
pub fn gain_step(g: f32) -> f32 {
    (g.clamp(0.0, 1.0) * 255.0).round() - 128.0
}

/// GAIN below the centre: the level factor (1 at and above the centre, 0 at −128).
pub fn gain_cut(g: f32) -> f32 {
    let st = gain_step(g);
    if st <= -128.0 {
        0.0
    } else if st < 0.0 {
        10f32.powf(GAIN_CUT_DB_PER_STEP * st / 20.0)
    } else {
        1.0
    }
}

/// GAIN above the centre: the drive factor into the saturator (1 = none).
pub fn gain_drive(g: f32) -> f32 {
    let st = gain_step(g);
    if st > 0.0 { 10f32.powf(GAIN_DRIVE_DB_PER_STEP * st / 20.0) } else { 1.0 }
}

/// Level of each voice in the MASTER mix, dB, for the normal engine and for Circuit Simulation.
/// Order: BD SD LT MT HT RS CP CB CY OH CH LC MC HC CL MA.
///
/// The hardware's MASTER output doesn't add its voices evenly: they reach the mixer through resistors on the
/// jack board (service manual p.13), 22 k for BD, 33 k for SD, toms, RS and CP, 47 k for CB, CY and CH, 56 k for OH,
/// which puts the metal 6.6 to 8.1 dB below the bass drum. These figures start from there and are then set so that
/// the loudness (loudest 50 ms) against the bass drum, with every LEVEL alike, matches Roland's own plug-in (the bass drum 1 dB lower).
/// The sub outputs, like the hardware's separate jacks, come before the mix.
const MIX_DB: [[f32; 16]; 2] = [
    [-1.0, 3.5, 2.0, 2.8, 2.0, 4.0, -4.8, -6.0, -6.5, -8.7, -7.5, -1.5, 0.0, -2.0, -1.6, -6.5],
    [-1.0, 3.0, 2.6, 3.3, 2.3, 4.0, -4.0, -4.8, -13.3, -14.0, -10.9, -1.5, 0.9, -2.3, -2.0, -9.0],
];
/// Where each instrument stands between the speakers in a new kit (0 left, 0.5 centre, 1 right).
/// Slight, as on Roland's plug-in; the hardware's MASTER output is mono.
const PAN: [f32; INSTS] = [0.5, 0.5, 0.40, 0.5, 0.60, 0.5, 0.5, 0.57, 0.43, 0.64, 0.64];

/// Level of a weak beat compared with a normal step.
pub const WEAK_LEVEL: f32 = 0.5;
/// Largest swing delay of an off-beat step, as a fraction of a step, at full shuffle.
pub const SHUFFLE_MAX: f64 = 1.0 / 3.0;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub struct Step {
    pub on: bool,
    pub weak: bool,
    pub flam: bool,
    /// 0 = none, otherwise 2 (duplets), 3 (triplets) or 4 (quadruplets) hits in the step.
    pub sub: u8,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub steps: Vec<Step>,
    /// LAST STEP: 1..=16.
    pub last: usize,
}

impl Default for Track {
    fn default() -> Self {
        Self { steps: vec![Step::default(); STEPS], last: STEPS }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Variation {
    pub tracks: Vec<Track>, // [TRACKS]
}

impl Variation {
    pub fn new() -> Self {
        Self { tracks: vec![Track::default(); TRACKS] }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Scale {
    Sixteenth,
    EighthTriplet,
    ThirtySecond,
    SixteenthTriplet,
}

impl Scale {
    pub const ALL: [Scale; 4] = [Scale::Sixteenth, Scale::EighthTriplet, Scale::ThirtySecond, Scale::SixteenthTriplet];
    pub fn steps_per_beat(self) -> f64 {
        match self {
            Scale::Sixteenth => 4.0,
            Scale::EighthTriplet => 3.0,
            Scale::ThirtySecond => 8.0,
            Scale::SixteenthTriplet => 6.0,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Scale::Sixteenth => "1/16",
            Scale::EighthTriplet => "1/8 T",
            Scale::ThirtySecond => "1/32",
            Scale::SixteenthTriplet => "1/16 T",
        }
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(i + 1) % 4]
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub name: String,
    pub vars: Vec<Variation>, // [VARS]
    pub scale: Scale,
    /// FLAM TYPE 1..=9: type 1 = 0 ms, types 2–9 = 20–48 ms in 4 ms steps.
    pub flam_type: u8,
    /// Per-instrument shuffle amount 0..1 (multiplied by the main SHUFFLE knob).
    pub inst_shuffle: Vec<f32>, // [INSTS]
    /// AB mode (as on the hardware TR-808): variations play in pairs A+B, C+D, E+F, G+H,
    /// one 32-step sequence edited in one grid.
    #[serde(default)]
    pub ab: bool,
    /// Preset patterns carry the tempo and swing they were made with; picking the pattern sets them.
    #[serde(default)]
    pub tempo: Option<f32>,
    #[serde(default)]
    pub shuffle: Option<f32>,
    /// ACCENT level stored with the pattern (the original keeps its AC LEVEL knob in the pattern).
    #[serde(default)]
    pub accent: Option<f32>,
    /// Picking the pattern switches the accent trigger sound on; leaving it switches it off again.
    #[serde(default)]
    pub trig: bool,
}

impl Pattern {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            vars: (0..VARS).map(|_| Variation::new()).collect(),
            scale: Scale::Sixteenth,
            flam_type: 3,
            inst_shuffle: vec![1.0; INSTS],
            ab: false,
            tempo: None,
            shuffle: None,
            accent: None,
            trig: false,
        }
    }
    pub fn flam_ms(&self) -> f32 {
        if self.flam_type <= 1 { 0.0 } else { 20.0 + (self.flam_type.min(9) as f32 - 2.0) * 4.0 }
    }
}

/// The 11 instrument settings plus switches ("kit").
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub name: String,
    pub params: Vec<VoiceParams>, // [INSTS]
    pub accent: f32,
    pub conga: [bool; 3],
    pub claves: bool,
    pub maracas: bool,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            name: "Classic Kit".into(),
            params: PAN.iter().map(|&pan| VoiceParams { pan, ..VoiceParams::default() }).collect(),
            accent: 0.5,
            conga: [false; 3],
            claves: false,
            maracas: false,
        }
    }
}

/// Everything the person edits; saved with the project (plug-in) or to a file (stand-alone).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub patterns: Vec<Pattern>,
    /// The kit being played and edited (a working copy of `kits[kit_index]`).
    pub kit: Kit,
    /// Kit memory: 16 kits.
    #[serde(default = "preset_kits")]
    pub kits: Vec<Kit>,
    #[serde(default)]
    pub kit_index: usize,
    pub pattern: usize,
    pub volume: f32,
    pub shuffle: f32,
    pub tempo: f32,
    pub mute: Vec<bool>, // [INSTS]
    pub solo: Vec<bool>, // [INSTS]
    /// Plug-in only: follow the DAW's play/stop and position.
    pub daw_lock: bool,
    /// Option menu settings (manual p.12).
    #[serde(default)]
    pub options: Options,
    /// MIDI CC → knob links (MIDI Learn, manual p.11). Starts as the manual's CC table (p.8).
    #[serde(default = "default_cc_map")]
    pub cc_map: Vec<CcLink>,
    /// Name of the bank (patterns + kits) last saved or loaded.
    #[serde(default = "default_bank_name")]
    pub bank: String,
}

/// Option menu settings.
#[derive(Clone, PartialEq, Serialize, Deserialize, Default, Debug)]
pub struct Options {
    /// Layout: Compact (true) or Original (false).
    #[serde(default)]
    pub compact: bool,
    /// Mouse wheel turns knobs the other way.
    #[serde(default)]
    pub flip_scroll: bool,
    /// Optimize for Lower CPU Usage: the voices run at half the sample rate.
    #[serde(default)]
    pub low_cpu: bool,
    /// Pattern export as audio (WAV) instead of MIDI.
    #[serde(default)]
    pub export_audio: bool,
    /// Per instrument: play from its own sub output instead of the main output.
    #[serde(default)]
    pub sub_out: Vec<bool>,
    /// MIDI CTRL Input switched off: incoming MIDI CCs don't move the knobs (Option menu → Setup).
    #[serde(default)]
    pub midi_ctrl_in_off: bool,
    /// MIDI CTRL Output: moving a knob that has a CC sends that CC to the DAW (Option menu → Setup).
    #[serde(default)]
    pub midi_ctrl_out: bool,
    /// Stand-alone MIDI input: "" = every MIDI device, "none" = off, otherwise one device's name.
    #[serde(default)]
    pub midi_in: String,
    /// Stand-alone sample rate (Hz); 0 = 44100. The original offers 44.1 / 48 / 88.2 / 96 kHz.
    #[serde(default)]
    pub sample_rate: u32,
    /// ACCENT trigger out as a sound and as a MIDI note.
    #[serde(default)]
    pub trig: TrigOptions,
    /// The user's trigger settings while a pattern has switched the sound on; they come back after it.
    #[serde(default)]
    pub trig_before: Option<TrigOptions>,
    /// Worn components, 0 = as built .. 1 = badly aged (see `Wear`).
    #[serde(default)]
    pub age: f32,
    /// Which machine: each number has its own set of component errors.
    #[serde(default)]
    pub unit: u32,
    /// Sound engine: false = tuned to recordings of the hardware, true = component-level circuit
    /// simulation of every voice (`circuit.rs`).
    #[serde(default)]
    pub circuit: bool,
}

/// The stand-alone app's sample rates (the original's Sample Rate menu has four).
pub const SAMPLE_RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];

impl Options {
    pub fn sub(&self, inst: usize) -> bool {
        self.sub_out.get(inst).copied().unwrap_or(false)
    }
    /// Stand-alone sample rate in Hz.
    pub fn rate(&self) -> u32 {
        if SAMPLE_RATES.contains(&self.sample_rate) { self.sample_rate } else { SAMPLE_RATES[0] }
    }
}

fn default_bank_name() -> String {
    "Bank 1".into()
}

/// One MIDI CC driving one knob. `ctl` is a control key (see [`control`]).
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct CcLink {
    pub cc: u8,
    pub ctl: String,
}

/// Instrument codes, used in control keys such as "BD.tune".
pub const CODES: [&str; INSTS] = ["BD", "SD", "LT", "MT", "HT", "RS", "CP", "CB", "CY", "OH", "CH"];

/// Sub output (0-based) of each instrument, from the manual's multi-out table (p.8):
/// 1 BD, 2 SD, 3 LT/LC, 4 MT/MC, 5 HT/HC, 6 RS/CL, 7 CP/MA, 8 CH, 9 OH, 10 CY, 11 CB.
pub const SUB_OF: [usize; INSTS] = [0, 1, 2, 3, 4, 5, 6, 10, 9, 8, 7];

/// The manual's CC table (p.8).
pub fn default_cc_map() -> Vec<CcLink> {
    [
        (7, "volume"),
        (9, "shuffle"),
        (20, "BD.tune"),
        (21, "BD.tone"),
        (23, "BD.decay"),
        (24, "BD.level"),
        (25, "SD.tone"),
        (26, "SD.snappy"),
        (29, "SD.level"),
        (46, "LT.tune"),
        (48, "LT.level"),
        (49, "MT.tune"),
        (51, "MT.level"),
        (52, "HT.tune"),
        (54, "HT.level"),
        (57, "RS.level"),
        (60, "CP.level"),
        (63, "CH.level"),
        (71, "accent"),
        (81, "OH.decay"),
        (82, "OH.level"),
        (83, "CY.tone"),
        (84, "CY.decay"),
        (85, "CY.level"),
        (86, "CB.tune"),
        (88, "CB.level"),
    ]
    .iter()
    .map(|&(cc, ctl)| CcLink { cc, ctl: ctl.into() })
    .collect()
}

/// The value behind a control key: "volume", "shuffle", "accent" or "<CODE>.<level|tune|tone|decay|snappy|gain|pan>".
pub fn control<'a>(song: &'a mut Song, key: &str) -> Option<&'a mut f32> {
    match key {
        "volume" => return Some(&mut song.volume),
        "shuffle" => return Some(&mut song.shuffle),
        "accent" => return Some(&mut song.kit.accent),
        _ => {}
    }
    let (code, what) = key.split_once('.')?;
    let i = CODES.iter().position(|c| *c == code)?;
    let p = song.kit.params.get_mut(i)?;
    Some(match what {
        "level" => &mut p.level,
        "tune" => &mut p.tune,
        "tone" => &mut p.tone,
        "decay" => &mut p.decay,
        "snappy" => &mut p.snappy,
        "gain" => &mut p.gain,
        "pan" => &mut p.pan,
        _ => return None,
    })
}

/// MIDI CTRL Output: for every knob in the CC map whose value (0–127) differs from what was last
/// sent on its CC, call `send(cc, value)` and remember it.
pub fn cc_out(song: &mut Song, last: &mut [u8; 128], mut send: impl FnMut(u8, u8)) {
    for i in 0..song.cc_map.len() {
        let (cc, key) = (song.cc_map[i].cc, song.cc_map[i].ctl.clone());
        if let Some(v) = control(song, &key) {
            let v = (v.clamp(0.0, 1.0) * 127.0).round() as u8;
            let slot = &mut last[(cc & 127) as usize];
            if *slot != v {
                *slot = v;
                send(cc, v);
            }
        }
    }
}

/// Apply an incoming MIDI CC through the CC map. Returns true when some knob moved.
pub fn apply_cc(song: &mut Song, cc: u8, v: f32) -> bool {
    let keys: Vec<String> = song.cc_map.iter().filter(|l| l.cc == cc).map(|l| l.ctl.clone()).collect();
    let mut any = false;
    for k in keys {
        if let Some(x) = control(song, &k) {
            *x = v.clamp(0.0, 1.0);
            any = true;
        }
    }
    any
}

/// MIDI note written for each instrument when exporting (and understood when played in): normal / alternate sound.
pub const NOTE_OUT: [(u8, u8); INSTS] = [(36, 36), (38, 38), (43, 64), (47, 63), (50, 62), (37, 75), (39, 70), (56, 56), (49, 49), (46, 46), (42, 42)];

// ---------- the original's preset bank (patterns + kits), converted from its preset file ----------

#[derive(Deserialize)]
struct PresetFile {
    patterns: Vec<PresetPattern>,
    kits: Vec<Kit>,
}

/// The original's banks, converted from its bank files: the preset bank and the artist / style
/// banks (each 32 patterns and 10–33 kits). They are only built in with the `original-banks`
/// feature (made from the person's own copy; they are not shipped in public packages).
#[cfg(feature = "original-banks")]
pub const FACTORY_BANKS: &[(&str, &str)] = &[
    ("Preset", include_str!("banks/preset.json")),
    ("Pharaoh Love", include_str!("banks/pharaoh_love.json")),
    ("Desert Prince", include_str!("banks/desert_prince.json")),
    ("A Man Named G", include_str!("banks/a_man_named_g.json")),
    ("J. Rooftile", include_str!("banks/j_rooftile.json")),
    ("Dyna Two", include_str!("banks/dyna_two.json")),
    ("Techno", include_str!("banks/techno.json")),
    ("Dark Techno", include_str!("banks/dark_techno.json")),
    ("Modern Hip Hop Beats", include_str!("banks/modern_hip_hop_beats.json")),
];

#[cfg(not(feature = "original-banks"))]
pub const FACTORY_BANKS: &[(&str, &str)] = &[];

#[derive(Deserialize)]
struct PresetPattern {
    name: String,
    vars: Vec<PresetVar>,
    scale: Scale,
    tempo: f32,
    shuffle: f32,
    #[serde(default)]
    accent: f32,
    /// AB mode: A+B, C+D … play as one 32-step sequence.
    #[serde(default)]
    ab: bool,
    #[serde(default)]
    trig: bool,
}

/// One variation: LAST STEP and 12 rows of 16 letters (11 instruments, then TOTAL ACCENT).
#[derive(Deserialize)]
struct PresetVar {
    last: usize,
    tracks: Vec<String>,
}

/// Step letter: . off, x on, w weak, f flam, g weak flam, 2/3/4 sub step, a/b/c weak sub step.
pub fn step_from_code(c: char) -> Step {
    let on = Step { on: true, ..Step::default() };
    match c {
        'x' => on,
        'w' => Step { weak: true, ..on },
        'f' => Step { flam: true, ..on },
        'g' => Step { flam: true, weak: true, ..on },
        '2' | '3' | '4' => Step { sub: c as u8 - b'0', ..on },
        'a' | 'b' | 'c' => Step { sub: c as u8 - b'a' + 2, weak: true, ..on },
        _ => Step::default(),
    }
}

fn bank_file(i: usize) -> PresetFile {
    serde_json::from_str(FACTORY_BANKS[i].1).expect("built-in bank file")
}

/// The original's 32 preset patterns.
pub fn factory_patterns() -> Vec<Pattern> {
    if FACTORY_BANKS.is_empty() {
        return Vec::new();
    }
    bank_patterns(bank_file(0))
}

fn bank_patterns(f: PresetFile) -> Vec<Pattern> {
    f.patterns
        .into_iter()
        .map(|pp| {
            let mut p = Pattern::new(&pp.name);
            p.scale = pp.scale;
            p.tempo = Some(pp.tempo);
            p.shuffle = Some(pp.shuffle);
            p.accent = Some(pp.accent);
            p.ab = pp.ab;
            p.trig = pp.trig;
            for (v, pv) in pp.vars.iter().enumerate().take(VARS) {
                for (t, row) in pv.tracks.iter().enumerate().take(TRACKS) {
                    let tr = &mut p.vars[v].tracks[t];
                    tr.last = pv.last.clamp(1, STEPS);
                    for (i, c) in row.chars().enumerate().take(STEPS) {
                        tr.steps[i] = step_from_code(c);
                    }
                }
            }
            p
        })
        .collect()
}

/// The original's 10 preset kits.
pub fn factory_kits() -> Vec<Kit> {
    if FACTORY_BANKS.is_empty() {
        return Vec::new();
    }
    bank_file(0).kits
}

/// One of the original's banks, filled up to the memory size with empty slots.
pub fn factory_bank(i: usize) -> (Vec<Pattern>, Vec<Kit>) {
    if FACTORY_BANKS.is_empty() {
        return padded(Vec::new(), Vec::new());
    }
    let f = bank_file(i.min(FACTORY_BANKS.len() - 1));
    let kits = f.kits.clone();
    padded(bank_patterns(f), kits)
}

/// LINUX-8080's own banks, written from scratch for it (in every build, public ones too).
/// Made by tools/make_*.py.
pub const OWN_BANKS: &[(&str, &str)] = &[("LA Electro", include_str!("own_banks/la_electro.json"))];

/// One of LINUX-8080's own banks, filled up to the memory size with empty slots.
pub fn own_bank(i: usize) -> (Vec<Pattern>, Vec<Kit>) {
    let f: PresetFile = serde_json::from_str(OWN_BANKS[i.min(OWN_BANKS.len() - 1)].1).expect("built-in bank file");
    let kits = f.kits.clone();
    padded(bank_patterns(f), kits)
}

fn padded(mut pats: Vec<Pattern>, mut kits: Vec<Kit>) -> (Vec<Pattern>, Vec<Kit>) {
    pats.truncate(PATTERNS);
    while pats.len() < PATTERNS {
        let n = pats.len() + 1;
        pats.push(Pattern::new(&format!("Pattern {n:02}")));
    }
    kits.truncate(KITS);
    while kits.len() < KITS {
        kits.push(Kit { name: format!("Kit {:02}", kits.len() + 1), ..Kit::default() });
    }
    (pats, kits)
}

impl Default for Song {
    fn default() -> Self {
        let mut patterns = factory_patterns();
        patterns.truncate(DEMO_START);
        while patterns.len() < PATTERNS {
            patterns.push(Pattern::new(&format!("Pattern {:02}", patterns.len() + 1)));
        }
        let kits = preset_kits();
        let mut s = Self {
            patterns,
            kit: kits[0].clone(),
            kits,
            kit_index: 0,
            pattern: 0,
            volume: 0.7,
            shuffle: 0.0,
            tempo: 120.0,
            mute: vec![false; INSTS],
            solo: vec![false; INSTS],
            daw_lock: true,
            options: Options::default(),
            cc_map: default_cc_map(),
            bank: default_bank_name(),
        };
        s.load_demo();
        if let Some((name, _)) = FACTORY_BANKS.first() {
            s.bank = name.to_string();
        }
        // start with the first preset's own tempo, swing and accent
        s.pattern_settings();
        s
    }
}

/// The kits the memory starts with: the original's 10 presets, then ours.
pub fn preset_kits() -> Vec<Kit> {
    let mut kits = factory_kits();
    kits.extend(own_kits());
    while kits.len() < KITS {
        kits.push(Kit { name: format!("Kit {:02}", kits.len() + 1), ..Kit::default() });
    }
    kits.truncate(KITS);
    kits
}

/// LINUX-8080's own 8 kits.
fn own_kits() -> Vec<Kit> {
    let mut kits: Vec<Kit> = (0..8).map(|i| Kit { name: format!("Kit {:02}", i + 1), ..Kit::default() }).collect();
    kits[0].name = "Classic Kit".into();
    {
        let k = &mut kits[1];
        k.name = "Deep Boom".into();
        k.params[0].decay = 0.95;
        k.params[0].tone = 0.3;
        k.params[0].tune = 0.3;
        k.params[0].level = 0.9;
    }
    {
        let k = &mut kits[2];
        k.name = "Tight Punch".into();
        k.params[0].decay = 0.25;
        k.params[0].tone = 0.75;
        k.params[1].snappy = 0.8;
        k.params[9].decay = 0.25;
        k.params[10].decay = 0.2;
    }
    {
        let k = &mut kits[3];
        k.name = "Latin Percussion".into();
        k.conga = [true; 3];
        k.claves = true;
        k.maracas = true;
    }
    {
        let k = &mut kits[4];
        k.name = "Long Cymbal".into();
        k.params[8].decay = 1.0;
        k.params[8].tone = 0.7;
        k.params[9].decay = 0.9;
    }
    {
        let k = &mut kits[5];
        k.name = "Low Tune".into();
        for p in k.params.iter_mut() {
            p.tune = 0.2;
        }
    }
    {
        let k = &mut kits[6];
        k.name = "High Tune".into();
        for p in k.params.iter_mut() {
            p.tune = 0.8;
        }
    }
    {
        let k = &mut kits[7];
        k.name = "Snappy Snare".into();
        k.params[1].snappy = 1.0;
        k.params[1].tone = 0.75;
        k.params[1].decay = 0.8;
    }
    kits
}

impl Song {
    /// Bring a song saved by an older version up to the current memory size: missing slots are
    /// filled with the original's presets first, then empty ones.
    pub fn normalize(&mut self) {
        if self.patterns.len() < PATTERNS {
            let have: Vec<String> = self.patterns.iter().map(|p| p.name.clone()).collect();
            for p in factory_patterns() {
                if self.patterns.len() < PATTERNS && !have.contains(&p.name) {
                    self.patterns.push(p);
                }
            }
            while self.patterns.len() < PATTERNS {
                let n = self.patterns.len() + 1;
                self.patterns.push(Pattern::new(&format!("Pattern {n:02}")));
            }
        }
        self.patterns.truncate(PATTERNS);
        if self.kits.len() < KITS {
            let have: Vec<String> = self.kits.iter().map(|k| k.name.clone()).collect();
            for k in preset_kits() {
                if self.kits.len() < KITS && !have.contains(&k.name) {
                    self.kits.push(k);
                }
            }
        }
        self.kits.truncate(KITS);
        self.pattern = self.pattern.min(PATTERNS - 1);
        self.kit_index = self.kit_index.min(KITS - 1);
    }

    /// A preset pattern brings its tempo, swing and accent level (as in the original).
    pub fn pattern_settings(&mut self) {
        let p = &self.patterns[self.pattern.min(PATTERNS - 1)];
        let (t, sh, ac, trig) = (p.tempo, p.shuffle, p.accent, p.trig);
        let o = &mut self.options;
        if trig && !o.trig.on {
            o.trig_before = Some(o.trig.clone());
            o.trig = TrigOptions { on: true, level: 0.5, tone: 0.0, ..o.trig.clone() };
        } else if !trig {
            if let Some(before) = o.trig_before.take() {
                o.trig = before;
            }
        }
        if let Some(t) = t {
            self.tempo = t.clamp(TEMPO_MIN, TEMPO_MAX);
        }
        if let Some(sh) = sh {
            self.shuffle = sh.clamp(0.0, 1.0);
        }
        if let Some(ac) = ac {
            self.kit.accent = ac.clamp(0.0, 1.0);
        }
    }

    /// Load one of the original's banks (see [`FACTORY_BANKS`]).
    /// Load one of LINUX-8080's own banks (see [`OWN_BANKS`]).
    pub fn load_own_bank(&mut self, i: usize) {
        let (pats, kits) = own_bank(i);
        self.set_bank(pats, kits, OWN_BANKS[i.min(OWN_BANKS.len() - 1)].0);
    }

    fn set_bank(&mut self, pats: Vec<Pattern>, kits: Vec<Kit>, name: &str) {
        self.patterns = pats;
        self.kits = kits;
        self.kit_index = 0;
        self.kit = self.kits[0].clone();
        self.pattern = 0;
        self.bank = name.to_string();
        self.pattern_settings();
    }

    pub fn load_factory_bank(&mut self, i: usize) {
        let (pats, kits) = factory_bank(i);
        self.patterns = pats;
        self.kits = kits;
        self.kit_index = 0;
        self.kit = self.kits[0].clone();
        self.pattern = 0;
        if let Some((name, _)) = FACTORY_BANKS.get(i.min(FACTORY_BANKS.len().saturating_sub(1))) {
            self.bank = name.to_string();
        }
        self.pattern_settings();
    }

    /// Load kit `i` from memory (the edited kit is kept in its own slot first).
    pub fn select_kit(&mut self, i: usize) {
        if self.kits.len() < KITS {
            self.kits = preset_kits();
        }
        let cur = self.kit_index.min(KITS - 1);
        self.kits[cur] = self.kit.clone();
        self.kit_index = i.min(KITS - 1);
        self.kit = self.kits[self.kit_index].clone();
    }

    fn load_demo(&mut self) {
        fn set(v: &mut Variation, t: usize, pat: &str) {
            for (i, c) in pat.chars().filter(|c| !c.is_whitespace()).enumerate().take(STEPS) {
                let st = &mut v.tracks[t].steps[i];
                *st = Step::default();
                match c {
                    'x' => st.on = true,
                    'w' => {
                        st.on = true;
                        st.weak = true
                    }
                    'f' => {
                        st.on = true;
                        st.flam = true
                    }
                    '3' => {
                        st.on = true;
                        st.sub = 3
                    }
                    '2' => {
                        st.on = true;
                        st.sub = 2
                    }
                    _ => {}
                }
            }
        }
        let p = &mut self.patterns[DEMO_START];
        p.name = "Electro Funk".into();
        let a = &mut p.vars[0];
        set(a, 0, "x... .... ..x. ....");
        set(a, 1, ".... x... .... x...");
        set(a, 10, "x.x. x.x. x.x. x.w.");
        set(a, 9, ".... .... .... ..x.");
        set(a, 6, ".... .... .... x...");
        set(a, ACCENT, "x... x... x... x...");
        let mut b = p.vars[0].clone();
        set(&mut b, 0, "x... .... x.x. ..x.");
        set(&mut b, 1, ".... x... .... f..x");
        set(&mut b, 2, ".... .... .... x...");
        set(&mut b, 3, ".... .... .... .x..");
        set(&mut b, 4, ".... .... .... ..x.");
        p.vars[1] = b;

        let p = &mut self.patterns[DEMO_START + 1];
        p.name = "Four On Floor".into();
        let a = &mut p.vars[0];
        set(a, 0, "x... x... x... x...");
        set(a, 6, ".... x... .... x...");
        set(a, 9, "..x. ..x. ..x. ..x.");
        set(a, 10, "x.x. x.x. x.x. x.2.");
        set(a, 7, "...x .... ...x ..x.");
        set(a, ACCENT, "..x. ..x. ..x. ..x.");

        let p = &mut self.patterns[DEMO_START + 2];
        p.name = "Slow Jam".into();
        let a = &mut p.vars[0];
        set(a, 0, "x..x ..x. ..x. ....");
        set(a, 5, "..x. .x.. x... .x..");
        set(a, 1, ".... x... .... x...");
        set(a, 7, "x... ..x. .x.. x...");
        set(a, 10, "xwxw xwxw xwxw xw3w");
        set(a, 8, "x... .... .... ....");
        set(a, ACCENT, "x... .... x... ....");
    }

    pub fn audible(&self, i: usize) -> bool {
        if self.solo.iter().any(|s| *s) {
            self.solo[i]
        } else {
            !self.mute[i]
        }
    }
}

/// A hit waiting to sound (flams, sub steps and swing delay hits).
#[derive(Clone, Copy)]
struct Pending {
    wait: f64,
    inst: usize,
    vel: f32,
    accent: bool,
}

pub struct Engine {
    pub song: Song,
    pub sr: f32,
    pub playing: bool,
    /// Variations chosen with A–H (more than one = they play one after another).
    pub play_vars: Vec<usize>,
    queued_vars: Option<Vec<usize>>,
    pub queued_pattern: Option<usize>,
    /// Global step counter since start (or since the last change of pattern/variation).
    k: i64,
    samples_to_next: f64,
    /// DAW clock: Some((beat position, tempo)) while the host transport runs.
    host: Option<(f64, f64)>,
    last_host_step: Option<i64>,
    /// Tempo coming from the DAW, shown instead of the tempo knob.
    pub host_tempo: Option<f32>,
    voices: Vec<Voice>,
    pending: Vec<Pending>,
    /// For the panel: per instrument, the playing variation and step (step = None when stopped).
    pub now: [(usize, Option<usize>); TRACKS],
    /// Short light per instrument after it sounded.
    pub lights: [f32; INSTS],
    /// Output meter (peak), both sides and left / right (the original shows L and R bars).
    pub meter: f32,
    pub meter_lr: [f32; 2],
    /// MIDI Learn: the next incoming CC is linked to this control key.
    pub learn: Option<String>,
    /// 1, or 2 when "Optimize for Lower CPU Usage" runs the voices at half rate.
    rate_div: u32,
    half: [(f32, f32); INSTS],
    /// The six oscillators cymbal, hats and cowbell share. They never stop.
    metal: Metal,
    wear: Wear,
    supply: Supply,
    /// ACCENT trigger: its sound, the wait (samples) of the next pulse, and the time left on a sent note.
    trig: Trig,
    trig_wait: Option<f64>,
    trig_note: Option<(u8, u32)>,
    /// MIDI notes to send: (frame in the last rendered stretch, note, on).
    pub trig_events: Vec<(u32, u8, bool)>,
}

/// Ageing. Nothing here is measured: it is a plausible picture of worn parts and warm-up, scaled by
/// the Age setting. At 0 it does nothing.
struct Wear {
    /// Slow drift with temperature, about −1..1.
    warm: f32,
    rng: u32,
}

impl Wear {
    fn new() -> Self {
        Self { warm: 0.0, rng: 0x2F6E_2B1 }
    }
    /// A fixed error −1..1 for one part of one machine; small errors are more common than large ones.
    fn part(unit: u32, part: u32) -> f32 {
        let mut h = unit.wrapping_mul(0x9E37_79B1) ^ part.wrapping_mul(0x85EB_CA77) ^ 0x5bd1_e995;
        let mut draw = || {
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297A_2D39);
            h ^= h >> 15;
            h as f32 / u32::MAX as f32
        };
        draw() + draw() - 1.0
    }
    /// Move the temperature on by `dt` seconds (it wanders over about half a minute).
    fn drift(&mut self, dt: f32) {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let r = self.rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
        self.warm += -self.warm * (dt / 30.0).min(1.0) + r * (dt / 30.0).sqrt() * 0.9;
        self.warm = self.warm.clamp(-1.5, 1.5);
    }
}

/// The ±15 V supply every voice shares (service notes p.13): transformer, bridge D2, filter
/// capacitors C12/C13 (1000 µF), then the TA7179P tracking regulator with pass transistors Q1/Q2.
/// All voices draw from it, so they act on each other through it. In a healthy machine the
/// regulator holds the rail within millivolts (5 mV from 0 to 50 mA, 75 dB ripple rejection, p.2).
/// Filter capacitors dry out with age: the ripple grows, and once its troughs reach the regulator's
/// minimum input the rail follows them, so loud hits come out with a buzz at twice the mains rate.
struct Supply {
    /// Voltage on the filter capacitor.
    vin: f32,
    /// Mains phase, 0..1.
    phase: f32,
    /// Current drawn in the last frame, A.
    load: f32,
    /// Rail now / rail at rest.
    gain: f32,
}

impl Supply {
    const RAIL: f32 = 15.0;
    /// TA7179P load regulation: 5 mV over 0–50 mA.
    const R_OUT: f32 = 0.005 / 0.05;
    /// TA7179P ripple rejection, 75 dB.
    const PSRR: f32 = 1.778e-4;
    /// TA7179P input range starts at 18 V for a 15 V output.
    const HEADROOM: f32 = 3.0;
    /// Transformer: 23 V DC at 0.15 A from the bridge into the 1000 µF capacitor.
    const V_DC: f32 = 23.0;
    const I_RATED: f32 = 0.15;
    const C: f32 = 1000e-6;
    /// 220/240 V boards (PS3116-054); a 100/117 V machine would run at 60 Hz.
    const MAINS: f32 = 50.0;
    /// Idle draw of each ±15 V rail. Estimated, in line with the 8 W the machine takes (p.1) once the
    /// +5 V side (CPU, LEDs) and the transformer's losses are taken off.
    const I_IDLE: f32 = 0.06;
    /// Extra draw per unit of voice output. The voices' op-amps drive their output jacks (p.14,
    /// DC SUPPLY: low-impedance loads draw large currents) through 1 kΩ (p.1), about 5 V at the peak
    /// (amplitude table, p.14); the load is taken as a 10 kΩ line input (estimated).
    const I_VOICE: f32 = 5.0 / (1e3 + 10e3);

    fn new() -> Self {
        Self { vin: Self::peak(), phase: 0.0, load: Self::I_IDLE, gain: 1.0 }
    }
    /// Crest of the rectified wave: 23 V is the average at 0.15 A, half the ripple below the crest.
    fn peak() -> f32 {
        Self::V_DC + Self::I_RATED / (4.0 * Self::MAINS * Self::C)
    }
    /// One frame; `cap` is the capacitors' remaining fraction, `load` the current drawn (A).
    fn step(&mut self, dt: f32, cap: f32, load: f32) {
        self.phase = (self.phase + Self::MAINS * dt).fract();
        let crest = Self::peak() * (std::f32::consts::TAU * self.phase).sin().abs();
        self.vin = (self.vin - load * dt / (Self::C * cap)).max(crest);
        let rest = Self::RAIL - Self::I_IDLE * Self::R_OUT;
        let reg = Self::RAIL - load * Self::R_OUT + (self.vin - Self::V_DC) * Self::PSRR;
        self.gain = reg.min(self.vin - Self::HEADROOM) / rest;
        self.load = load;
    }
}

/// Voices that stay at the full sample rate in low-CPU mode.
#[inline]
fn full_rate(inst: Inst) -> bool {
    matches!(inst, Inst::Cy | Inst::Oh | Inst::Ch | Inst::Cb)
}

impl Engine {
    pub fn new(mut song: Song, sr: f32) -> Self {
        song.normalize();
        let voices = INSTRUMENTS.iter().enumerate().map(|(i, &inst)| Voice::new(inst, 0x9E37_79B9 ^ (i as u32 * 7919 + 1), sr)).collect();
        Self {
            song,
            sr,
            playing: false,
            play_vars: vec![0],
            queued_vars: None,
            queued_pattern: None,
            k: 0,
            samples_to_next: 0.0,
            host: None,
            last_host_step: None,
            host_tempo: None,
            voices,
            pending: Vec::with_capacity(256),
            now: [(0, None); TRACKS],
            lights: [0.0; INSTS],
            meter: 0.0,
            meter_lr: [0.0; 2],
            learn: None,
            rate_div: 1,
            half: [(0.0, 0.0); INSTS],
            metal: Metal::new(),
            wear: Wear::new(),
            supply: Supply::new(),
            trig: Trig::new(sr),
            trig_wait: None,
            trig_note: None,
            trig_events: Vec::with_capacity(256),
        }
    }

    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        let k = (1.0 / self.rate_div as f32).sqrt();
        for v in self.voices.iter_mut() {
            // Cymbal and hats live above 6 kHz, so they always run at the full rate.
            let div = if full_rate(v.inst) { 1 } else { self.rate_div };
            v.set_sample_rate(sr / div as f32);
            v.set_noise_scale(k);
        }
        self.trig.set_sample_rate(sr);
        self.trig_wait = None;
        self.pending.clear();
    }

    pub fn start(&mut self) {
        self.apply_queue();
        self.playing = true;
        self.k = 0;
        self.samples_to_next = 0.0;
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.now = [(0, None); TRACKS];
    }

    /// Pick a pattern: while playing it takes over at the start of the next measure.
    pub fn select_pattern(&mut self, idx: usize) {
        let idx = idx.min(PATTERNS - 1);
        if self.playing {
            self.queued_pattern = Some(idx);
        } else {
            self.song.pattern = idx;
            self.queued_pattern = None;
            self.pattern_settings();
        }
    }

    fn pattern_settings(&mut self) {
        self.song.pattern_settings();
    }

    /// Choose the variations that play. While playing it switches at the next measure,
    /// unless `now` (MIDI notes 24–31 switch right away).
    pub fn select_vars(&mut self, vars: Vec<usize>, now: bool) {
        if vars.is_empty() {
            return;
        }
        let vars = self.pairs(&vars);
        if self.playing && !now {
            self.queued_vars = Some(vars);
        } else {
            self.play_vars = vars;
            self.queued_vars = None;
            if now {
                self.k = 0;
            }
        }
    }

    /// In AB mode every chosen variation brings its partner (A+B, C+D, E+F, G+H).
    fn pairs(&self, vars: &[usize]) -> Vec<usize> {
        if !self.song.patterns[self.song.pattern].ab {
            return vars.to_vec();
        }
        let mut out: Vec<usize> = Vec::new();
        for &v in vars {
            let a = v & !1;
            if !out.contains(&a) {
                out.push(a);
                out.push(a + 1);
            }
        }
        out
    }

    pub fn queued_vars(&self) -> Option<&Vec<usize>> {
        self.queued_vars.as_ref()
    }

    fn apply_queue(&mut self) -> bool {
        let mut changed = false;
        if let Some(p) = self.queued_pattern.take() {
            self.song.pattern = p;
            self.pattern_settings();
            changed = true;
        }
        if let Some(v) = self.queued_vars.take() {
            self.play_vars = v;
            changed = true;
        }
        changed
    }

    /// Play a sound right now (pads, keyboard, MIDI notes). `vel` 1.0 = a normal step.
    pub fn hit(&mut self, inst: usize, vel: f32) {
        self.pending.push(Pending { wait: 0.0, inst, vel, accent: false });
    }

    /// Tell the engine where the DAW is (call once per audio block).
    pub fn set_host(&mut self, host: Option<(f64, f64)>, tempo: Option<f64>) {
        self.host_tempo = tempo.map(|t| t as f32);
        let host = if self.song.daw_lock { host } else { None };
        match (host, self.host) {
            (Some(h), None) => {
                // DAW started: play along.
                self.apply_queue();
                self.playing = true;
                self.host = Some(h);
                self.last_host_step = None;
            }
            (Some(h), Some(_)) => self.host = Some(h),
            (None, Some(_)) => {
                self.host = None;
                self.stop();
            }
            (None, None) => {}
        }
    }

    fn alt_for(&self, idx: usize) -> bool {
        let k = &self.song.kit;
        match INSTRUMENTS[idx] {
            Inst::Lt => k.conga[0],
            Inst::Mt => k.conga[1],
            Inst::Ht => k.conga[2],
            Inst::Rs => k.claves,
            Inst::Cp => k.maracas,
            _ => false,
        }
    }

    fn fire(&mut self, idx: usize, vel: f32, accent: bool) {
        if INSTRUMENTS[idx] == Inst::Ch {
            self.voices[9].choke();
        }
        let mut p = self.song.kit.params[idx];
        let alt = self.alt_for(idx);
        let (age, unit) = (self.song.options.age.clamp(0.0, 1.0), self.song.options.unit);
        let v = &mut self.voices[idx];
        v.circuit = self.song.options.circuit;
        v.pitch = 1.0;
        v.jitter = 1.0;
        if age > 0.0 {
            let part = |k: u32| Wear::part(unit, idx as u32 * 4 + k);
            v.pitch = 1.0 + age * (0.03 * part(0) + 0.006 * self.wear.warm);
            v.jitter = 1.0 + 3.0 * age;
            p.decay = (p.decay + age * 0.12 * part(1)).clamp(0.0, 1.0);
            p.tone = (p.tone + age * 0.10 * part(2)).clamp(0.0, 1.0);
        }
        let acc = if accent { self.song.kit.accent } else { 0.0 };
        self.voices[idx].trigger(p, alt, vel, acc);
        self.lights[idx] = 1.0;
    }

    /// The DAW's tempo while "Position Lock to DAW" is on, otherwise LINUX-8080's own TEMPO.
    fn tempo(&self) -> f64 {
        let t = if self.song.daw_lock { self.host_tempo.unwrap_or(self.song.tempo) } else { self.song.tempo };
        t.clamp(TEMPO_MIN, TEMPO_MAX) as f64
    }

    fn step_samples(&self) -> f64 {
        let spb = self.song.patterns[self.song.pattern].scale.steps_per_beat();
        self.sr as f64 * 60.0 / self.tempo() / spb
    }

    fn measure_steps(&self) -> i64 {
        (self.song.patterns[self.song.pattern].scale.steps_per_beat() * 4.0) as i64
    }

    /// Where track `t` is at global step `k`: (variation, step).
    fn locate(&self, t: usize, k: i64) -> (usize, usize) {
        let pat = &self.song.patterns[self.song.pattern];
        // In AB mode a variation chosen alone still plays with its partner.
        let mut list = [0usize; 2 * VARS];
        let mut n = 0;
        for &v in &self.play_vars {
            let group: &[usize] = if pat.ab { &[v & !1, v | 1] } else { &[v] };
            for &g in group {
                if n < list.len() && !(pat.ab && list[..n].contains(&g)) {
                    list[n] = g;
                    n += 1;
                }
            }
        }
        let list = &list[..n.max(1)];
        // In AB mode the A half always runs its full 16 steps; LAST STEP (17–32) cuts the B half.
        let len_of = |i: usize, v: usize| -> i64 {
            if pat.ab && v % 2 == 0 && list.get(i + 1) == Some(&(v + 1)) {
                STEPS as i64
            } else {
                pat.vars[v].tracks[t].last.clamp(1, STEPS) as i64
            }
        };
        let total: i64 = list.iter().enumerate().map(|(i, &v)| len_of(i, v)).sum();
        let mut pos = k.rem_euclid(total.max(1));
        for (i, &v) in list.iter().enumerate() {
            let len = len_of(i, v);
            if pos < len {
                return (v, pos as usize);
            }
            pos -= len;
        }
        (list[0], 0)
    }

    /// Sound everything on global step `k`.
    fn play_step(&mut self, k: i64) {
        // New measure: pattern / variation changes take effect.
        if k > 0 && k % self.measure_steps() == 0 && (self.queued_pattern.is_some() || self.queued_vars.is_some()) {
            self.apply_queue();
            self.k = 0;
            return self.play_step_at(0);
        }
        self.play_step_at(k);
    }

    fn play_step_at(&mut self, k: i64) {
        let step_len = self.step_samples();
        let (av, as_) = self.locate(ACCENT, k);
        let pat_idx = self.song.pattern;
        let accent = self.song.patterns[pat_idx].vars[av].tracks[ACCENT].steps[as_].on;
        self.now[ACCENT] = (av, Some(as_));
        let off_beat = k.rem_euclid(2) == 1;
        // The trigger follows the accent row alone: it needs no instrument on the step.
        if accent && (self.song.options.trig.on || self.song.options.trig.midi) {
            self.trig_wait = Some(if off_beat { self.song.shuffle as f64 * SHUFFLE_MAX * step_len } else { 0.0 });
        }
        let flam_samples = self.song.patterns[pat_idx].flam_ms() as f64 * 0.001 * self.sr as f64;
        for t in 0..INSTS {
            let (v, s) = self.locate(t, k);
            self.now[t] = (v, Some(s));
            let st = self.song.patterns[pat_idx].vars[v].tracks[t].steps[s];
            if !st.on || !self.song.audible(t) {
                continue;
            }
            let swing = if off_beat {
                self.song.shuffle as f64 * self.song.patterns[pat_idx].inst_shuffle[t] as f64 * SHUFFLE_MAX * step_len
            } else {
                0.0
            };
            let vel = if st.weak { WEAK_LEVEL } else { 1.0 };
            if st.sub >= 2 {
                for i in 0..st.sub as usize {
                    let wait = swing + step_len * i as f64 / st.sub as f64;
                    self.pending.push(Pending { wait, inst: t, vel, accent: accent && i == 0 });
                }
            } else if st.flam {
                // Grace note first, the main hit a flam-spacing later.
                self.pending.push(Pending { wait: swing, inst: t, vel: vel * 0.6, accent: false });
                self.pending.push(Pending { wait: swing + flam_samples, inst: t, vel, accent });
            } else {
                self.pending.push(Pending { wait: swing, inst: t, vel, accent });
            }
        }
    }

    /// Render the main stereo mix.
    pub fn render_stereo(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.render(left, right, &mut []);
    }

    /// Render the main mix plus, when `subs` holds the 11 sub outputs (manual p.8 order),
    /// the instruments set to "sub out" go there instead of into the main mix.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], subs: &mut [(&mut [f32], &mut [f32])]) {
        let n = left.len().min(right.len());
        let use_subs = subs.len() >= INSTS && subs.iter().all(|(l, r)| l.len() >= n && r.len() >= n);
        let div = if self.song.options.low_cpu { 2 } else { 1 };
        if div != self.rate_div {
            self.rate_div = div;
            let sr = self.sr;
            self.set_sample_rate(sr);
            self.half = [(0.0, 0.0); INSTS];
        }
        let mut routed = [false; INSTS];
        for (i, r) in routed.iter_mut().enumerate() {
            *r = use_subs && self.song.options.sub(i);
        }
        let sr = self.sr as f64;
        let mut peak = 0.0f32;
        let mut peak_lr = [0.0f32; 2];
        // Pan/gain per instrument for this block.
        let mut gl = [0.0f32; INSTS];
        let mut gr = [0.0f32; INSTS];
        // GAIN: below the centre it turns the instrument down (0.625 dB a step); above it drives
        // the instrument into a saturator (0.3 dB a step), as measured on Roland's plug-in.
        let mut drive = [1.0f32; INSTS];
        for (i, d) in drive.iter_mut().enumerate() {
            *d = gain_drive(self.song.kit.params[i].gain);
        }
        for i in 0..INSTS {
            let p = self.song.kit.params[i];
            let g = gain_cut(p.gain);
            let a = p.pan.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
            gl[i] = g * a.cos() * std::f32::consts::SQRT_2;
            gr[i] = g * a.sin() * std::f32::consts::SQRT_2;
        }
        let mut mix = [1.0f32; INSTS];
        for (i, m) in mix.iter_mut().enumerate() {
            let kit = &self.song.kit;
            let k = match i {
                2..=4 if kit.conga[i - 2] => 9 + i,
                5 if kit.claves => 14,
                6 if kit.maracas => 15,
                _ => i,
            };
            *m = 10f32.powf(MIX_DB[self.song.options.circuit as usize][k] / 20.0);
        }
        let mut ceiling = [CEILING; INSTS];
        for (i, c) in ceiling.iter_mut().enumerate() {
            // Toms and congas are the loudest here and clean on the recordings, so they get the most room; the
            // spikes of the snare's noise need some too.
            *c *= match i { 1 => 1.6, 2..=4 => 2.4, _ => 1.0 } / mix[i];
        }
        let volume = self.song.volume * self.song.volume * 1.6;
        let age = self.song.options.age.clamp(0.0, 1.0);
        if age > 0.0 {
            self.wear.drift(n as f32 / self.sr);
        }
        // dried-out filter capacitors: down to about a tenth at full Age
        let cap = 1.0 - 0.9 * age * (0.85 + 0.15 * Wear::part(self.song.options.unit, 200));
        let dt = 1.0 / self.sr;
        for i in 0..6 {
            self.metal.detune[i] = 1.0 + age * (0.04 * Wear::part(self.song.options.unit, 100 + i as u32) + 0.006 * self.wear.warm);
        }
        let soloed = self.song.solo.iter().any(|s| *s);
        self.trig_events.clear();
        for f in 0..n {
            // ---- clock ----
            if let Some((beat, tempo)) = self.host {
                let spb = self.song.patterns[self.song.pattern].scale.steps_per_beat();
                let k = (beat * spb + 1e-9).floor() as i64;
                if self.last_host_step != Some(k) {
                    self.last_host_step = Some(k);
                    if k >= 0 {
                        self.play_step(k);
                    }
                }
                self.host = Some((beat + tempo / 60.0 / sr, tempo));
            } else if self.playing {
                if self.samples_to_next <= 0.0 {
                    let k = self.k;
                    self.play_step(k);
                    self.k += 1;
                    self.samples_to_next += self.step_samples();
                }
                // Ripple on the supply makes the TEMPO clock unstable (p.14, DC SUPPLY); taken here
                // as the clock speed following the rail one to one (estimated).
                self.samples_to_next -= self.supply.gain as f64;
            }
            // ---- delayed hits ----
            let mut i = 0;
            while i < self.pending.len() {
                if self.pending[i].wait <= 0.0 {
                    let p = self.pending.swap_remove(i);
                    self.fire(p.inst, p.vel, p.accent);
                } else {
                    self.pending[i].wait -= 1.0;
                    i += 1;
                }
            }
            // ---- accent trigger ----
            if let Some((note, left)) = self.trig_note {
                if left == 0 {
                    self.trig_events.push((f as u32, note, false));
                    self.trig_note = None;
                } else {
                    self.trig_note = Some((note, left - 1));
                }
            }
            if let Some(w) = self.trig_wait {
                if w > 0.0 {
                    self.trig_wait = Some(w - 1.0);
                } else {
                    self.trig_wait = None;
                    if self.song.options.trig.on {
                        self.trig.fire();
                    }
                    if self.song.options.trig.midi {
                        if let Some((note, _)) = self.trig_note.take() {
                            self.trig_events.push((f as u32, note, false));
                        }
                        let note = self.song.options.trig.note.min(127);
                        self.trig_events.push((f as u32, note, true));
                        self.trig_note = Some((note, (crate::trig::WIDTH * self.sr) as u32));
                    }
                }
            }
            // ---- mix ----
            let (mut l, mut r) = (0.0, 0.0);
            let tick = self.trig.next(&self.song.options.trig);
            // SOLO on an instrument silences the trigger too.
            let tick = if soloed { 0.0 } else { tick };
            if use_subs && subs.len() > INSTS {
                let out = if self.song.options.trig.sub { soft_limit(tick * volume) } else { 0.0 };
                subs[INSTS].0[f] = out;
                subs[INSTS].1[f] = out;
            }
            if !(use_subs && subs.len() > INSTS && self.song.options.trig.sub) {
                l += tick;
                r += tick;
            }
            let bus = self.metal.next(self.sr);
            let supply = self.supply.gain;
            let mut draw = Supply::I_IDLE;
            let even = self.rate_div == 1 || f % 2 == 0;
            for (idx, v) in self.voices.iter_mut().enumerate() {
                let s = if self.rate_div == 1 || full_rate(v.inst) {
                    if v.is_active() { v.next_with(bus) * supply } else { 0.0 }
                } else {
                    // half rate: a new sample every other frame, the frame between is interpolated
                    let h = &mut self.half[idx];
                    if even {
                        let cur = if v.is_active() { v.next_with(bus) * supply } else { 0.0 };
                        let out = (h.0 + cur) * 0.5;
                        *h = (cur, cur);
                        out
                    } else {
                        h.1
                    }
                };
                draw += s.abs() * Supply::I_VOICE;
                let s = if s == 0.0 { s } else { saturate(s * drive[idx], ceiling[idx] * v.ceiling) };
                if use_subs {
                    let (sl, sr_) = &mut subs[SUB_OF[idx]];
                    if routed[idx] {
                        sl[f] = soft_limit(s * gl[idx] * volume);
                        sr_[f] = soft_limit(s * gr[idx] * volume);
                        continue;
                    }
                    sl[f] = 0.0;
                    sr_[f] = 0.0;
                }
                l += s * gl[idx] * mix[idx];
                r += s * gr[idx] * mix[idx];
            }
            self.supply.step(dt, cap, draw);
            let l = soft_limit(l * volume);
            let r = soft_limit(r * volume);
            peak = peak.max(l.abs()).max(r.abs());
            peak_lr[0] = peak_lr[0].max(l.abs());
            peak_lr[1] = peak_lr[1].max(r.abs());
            left[f] = l;
            right[f] = r;
        }
        let fall = (-(n as f32) / (0.12 * self.sr)).exp();
        for l in self.lights.iter_mut() {
            *l *= fall;
        }
        self.meter = peak.max(self.meter * fall);
        for (m, p) in self.meter_lr.iter_mut().zip(peak_lr) {
            *m = p.max(*m * fall);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lowest rail over one second with a steady draw, as a fraction of the rail at rest.
    fn lowest_rail(cap: f32, load: f32) -> f32 {
        let mut sup = Supply::new();
        let mut low = f32::MAX;
        for i in 0..48_000 {
            sup.step(1.0 / 48_000.0, cap, load);
            if i > 4_800 {
                low = low.min(sup.gain);
            }
        }
        low
    }

    #[test]
    fn supply_holds_unless_dried_out_and_overloaded() {
        // all eleven voices at full output into line inputs: about 5 mA more
        let loud = Supply::I_IDLE + 11.0 * Supply::I_VOICE;
        assert!(lowest_rail(1.0, loud) > 0.999);
        // capacitors dried to a tenth still hold with line inputs
        assert!(lowest_rail(0.1, loud) > 0.999);
        // ... but not with low-impedance loads on the jacks (p.14 warns of these)
        let heavy = lowest_rail(0.1, Supply::I_IDLE + 0.02);
        assert!(heavy < 0.99 && heavy > 0.7, "{heavy}");
    }

    #[test]
    fn every_sound_makes_noise_and_stays_clean() {
        for alt in [false, true] {
            for i in 0..INSTS {
                let mut song = Song::default();
                song.kit.conga = [alt; 3];
                song.kit.claves = alt;
                song.kit.maracas = alt;
                let mut e = Engine::new(song, 48_000.0);
                e.hit(i, 1.0);
                let mut l = vec![0.0f32; 48_000];
                let mut r = vec![0.0f32; 48_000];
                e.render_stereo(&mut l, &mut r);
                let peak = l.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                let rms = (l.iter().map(|s| s * s).sum::<f32>() / l.len() as f32).sqrt();
                println!("{:?} alt={alt}: peak {peak:.3} rms {rms:.4}", INSTRUMENTS[i]);
                assert!(l.iter().chain(r.iter()).all(|s| s.is_finite()));
                assert!(peak > 0.05, "{:?} is too quiet", INSTRUMENTS[i]);
                assert!(peak < 1.0);
            }
        }
    }

    #[test]
    fn sequencer_keeps_time() {
        let mut e = Engine::new(Song::default(), 44_100.0);
        e.song.tempo = 120.0;
        e.start();
        // 120 BPM, 1/16: 16 steps last 2 s.
        let mut l = vec![0.0f32; 2 * 44_100];
        let mut r = l.clone();
        e.render_stereo(&mut l, &mut r);
        assert_eq!(e.k, 16);
    }

    #[test]
    fn last_step_per_instrument() {
        let mut song = Song::default();
        song.patterns[0].vars[0].tracks[0].last = 3;
        let e = Engine::new(song, 44_100.0);
        assert_eq!(e.locate(0, 4), (0, 1));
        assert_eq!(e.locate(1, 4), (0, 4));
    }

    #[test]
    fn variation_chain_plays_in_turn() {
        let mut e = Engine::new(Song::default(), 44_100.0);
        e.select_vars(vec![0, 1], false);
        assert_eq!(e.locate(0, 15), (0, 15));
        assert_eq!(e.locate(0, 16), (1, 0));
        assert_eq!(e.locate(0, 32), (0, 0));
    }

    #[test]
    fn flam_spacing() {
        let mut p = Pattern::new("x");
        p.flam_type = 1;
        assert_eq!(p.flam_ms(), 0.0);
        p.flam_type = 2;
        assert_eq!(p.flam_ms(), 20.0);
        p.flam_type = 9;
        assert_eq!(p.flam_ms(), 48.0);
    }

    #[test]
    fn ab_mode_plays_32_steps() {
        let mut song = Song::default();
        song.patterns[0].ab = true;
        let mut e = Engine::new(song, 44_100.0);
        e.select_vars(vec![0], false);
        assert_eq!(e.play_vars, vec![0, 1]);
        assert_eq!(e.locate(0, 15), (0, 15));
        assert_eq!(e.locate(0, 16), (1, 0));
        assert_eq!(e.locate(0, 31), (1, 15));
        assert_eq!(e.locate(0, 32), (0, 0));
        // LAST STEP 24 = B stops after 8 steps; A still runs all 16
        e.song.patterns[0].vars[0].tracks[0].last = 5;
        e.song.patterns[0].vars[1].tracks[0].last = 8;
        assert_eq!(e.locate(0, 23), (1, 7));
        assert_eq!(e.locate(0, 24), (0, 0));
        // choosing D in AB mode plays C+D
        e.select_vars(vec![3], false);
        assert_eq!(e.play_vars, vec![2, 3]);
    }

    #[test]
    fn age_changes_the_sound_only_when_asked() {
        let run = |age: f32, unit: u32| {
            let mut song = Song::default();
            song.daw_lock = false;
            song.options.age = age;
            song.options.unit = unit;
            let mut e = Engine::new(song, 48_000.0);
            e.start();
            let (mut l, mut r) = (vec![0.0f32; 96_000], vec![0.0f32; 96_000]);
            for (a, b) in l.chunks_mut(480).zip(r.chunks_mut(480)) {
                e.render_stereo(a, b);
            }
            l
        };
        let far = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        let new = run(0.0, 0);
        assert_eq!(far(&new, &run(0.0, 7)), 0.0, "at 0 every machine is the same");
        assert!(far(&new, &run(1.0, 0)) > 0.01);
        assert!(far(&run(1.0, 1), &run(1.0, 2)) > 0.01, "machines differ");
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let (a, b) = (rms(&new), rms(&run(1.0, 3)));
        assert!((a / b).log10().abs() * 20.0 < 2.0, "about as loud: {a} {b}");
        for k in 0..2000 {
            assert!(Wear::part(k, k * 3).abs() <= 1.0);
        }
    }

    #[test]
    fn accent_trigger_plays_alone_and_sends_notes() {
        let run = |on: bool, midi: bool, sub: bool| {
            let mut song = Song::default();
            let p = song.pattern;
            for t in 0..INSTS {
                for v in song.patterns[p].vars.iter_mut() {
                    v.tracks[t].steps.iter_mut().for_each(|s| s.on = false);
                }
            }
            for v in song.patterns[p].vars.iter_mut() {
                for (i, s) in v.tracks[ACCENT].steps.iter_mut().enumerate() {
                    s.on = i % 4 == 0;
                }
            }
            song.kit.accent = 0.0;
            song.tempo = 120.0;
            song.daw_lock = false;
            song.options.trig = TrigOptions { on, midi, sub, ..TrigOptions::default() };
            let mut e = Engine::new(song, 48_000.0);
            e.start();
            // one bar at 120 BPM = 2 s, in blocks as a DAW would ask for them
            let (mut main, mut own, mut notes) = (vec![], vec![], vec![]);
            for b in 0..200u32 {
                let (mut l, mut r) = (vec![0.0f32; 480], vec![0.0f32; 480]);
                let mut bufs = vec![(vec![0.0f32; 480], vec![0.0f32; 480]); INSTS + 1];
                let mut subs: Vec<(&mut [f32], &mut [f32])> = bufs.iter_mut().map(|(a, b)| (&mut a[..], &mut b[..])).collect();
                e.render(&mut l, &mut r, &mut subs);
                notes.extend(e.trig_events.iter().map(|&(f, n, on)| (b * 480 + f, n, on)));
                main.extend(l);
                own.extend(bufs[INSTS].0.clone());
            }
            let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            (peak(&main), peak(&own), notes)
        };
        let off = run(false, false, false);
        assert!(off.0 < 1e-6 && off.2.is_empty(), "silent when switched off");
        let on = run(true, false, false);
        println!("trigger peak {:.3}", on.0);
        assert!(on.0 > 0.05 && on.1 == 0.0, "heard in the mix with ACCENT level 0 and no instruments");
        let sub = run(true, false, true);
        assert!(sub.0 < 1e-6 && sub.1 > 0.05, "moves to its own output");
        let midi = run(false, true, false);
        let starts: Vec<u32> = midi.2.iter().filter(|n| n.2).map(|n| n.0).collect();
        println!("notes on at {starts:?}, {} off", midi.2.iter().filter(|n| !n.2).count());
        assert!(midi.0 < 1e-6, "MIDI only makes no sound");
        assert_eq!(starts.len(), 4);
        assert_eq!(midi.2.iter().filter(|n| !n.2).count(), 4, "every note is released");
        assert!(starts.windows(2).all(|w| (w[1] - w[0]).abs_diff(24_000) <= 1));
    }

    #[test]
    fn sub_outputs_take_the_instrument_out_of_the_mix() {
        let mut song = Song::default();
        song.options.sub_out = vec![false; INSTS];
        song.options.sub_out[0] = true;
        let mut e = Engine::new(song, 44_100.0);
        e.hit(0, 1.0);
        let n = 4410;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        let mut bufs: Vec<(Vec<f32>, Vec<f32>)> = (0..INSTS).map(|_| (vec![0.0; n], vec![0.0; n])).collect();
        let mut subs: Vec<(&mut [f32], &mut [f32])> = bufs.iter_mut().map(|(a, b)| (a.as_mut_slice(), b.as_mut_slice())).collect();
        e.render(&mut l, &mut r, &mut subs);
        let peak = |v: &[f32]| v.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak(&l) < 1e-6, "BD still in the main mix");
        assert!(peak(&bufs[SUB_OF[0]].0) > 0.05, "BD not on sub out 1");
        // without sub buffers (stereo-only DAW setup) it stays in the main mix
        let mut e2 = Engine::new(e.song.clone(), 44_100.0);
        e2.hit(0, 1.0);
        let (mut l2, mut r2) = (vec![0.0f32; n], vec![0.0f32; n]);
        e2.render_stereo(&mut l2, &mut r2);
        assert!(peak(&l2) > 0.05);
    }

    #[test]
    fn lower_cpu_mode_still_sounds_alike() {
        for i in 0..INSTS {
            let mut a = Engine::new(Song::default(), 48_000.0);
            let mut song = Song::default();
            song.options.low_cpu = true;
            let mut b = Engine::new(song, 48_000.0);
            let n = 24_000;
            let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
            let (mut l2, mut r2) = (vec![0.0f32; n], vec![0.0f32; n]);
            // first block switches the rate, then hit
            b.render_stereo(&mut l2[..64], &mut r2[..64]);
            a.hit(i, 1.0);
            b.hit(i, 1.0);
            a.render_stereo(&mut l, &mut r);
            b.render_stereo(&mut l2, &mut r2);
            let rms = |v: &[f32]| (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
            let ratio = rms(&l2) / rms(&l);
            println!("{:?}: low-CPU / normal loudness {ratio:.2}", INSTRUMENTS[i]);
            assert!(l2.iter().all(|s| s.is_finite()));
            assert!(ratio > 0.5 && ratio < 1.5, "{:?} changes too much in low-CPU mode ({ratio})", INSTRUMENTS[i]);
        }
    }

    /// MIDI CTRL Output sends a knob's CC once when it moves, and nothing while it stays put.
    #[test]
    fn midi_ctrl_output_sends_moved_knobs() {
        let mut song = Song::default();
        let mut last = [255u8; 128];
        let mut sent = Vec::new();
        cc_out(&mut song, &mut last, |c, v| sent.push((c, v)));
        assert_eq!(sent.len(), song.cc_map.len(), "first pass sends every mapped knob");
        sent.clear();
        cc_out(&mut song, &mut last, |c, v| sent.push((c, v)));
        assert!(sent.is_empty(), "nothing moved, nothing sent");
        song.volume = 1.0;
        cc_out(&mut song, &mut last, |c, v| sent.push((c, v)));
        assert_eq!(sent, vec![(7, 127)], "volume is CC 7");
    }

    /// In a DAW the tempo follows the DAW while Position Lock is on; with it off, TEMPO rules.
    #[test]
    fn own_tempo_when_not_locked_to_the_daw() {
        let mut e = Engine::new(Song::default(), 48_000.0);
        e.song.tempo = 100.0;
        e.set_host(None, Some(140.0));
        e.song.daw_lock = true;
        assert_eq!(e.tempo(), 140.0);
        e.song.daw_lock = false;
        assert_eq!(e.tempo(), 100.0);
    }

    /// LINUX-8080's own LA Electro bank loads in every build, brings its tempo and plays.
    #[test]
    fn own_bank_loads_and_plays() {
        let mut s = Song::default();
        s.load_own_bank(0);
        assert_eq!(s.bank, "LA Electro");
        assert_eq!(s.patterns[0].name, "Freeway Funk");
        assert_eq!(s.tempo, 126.0);
        assert_eq!(s.kits[0].name, "Electro Boom");
        assert_eq!(s.patterns.iter().filter(|p| p.tempo.is_some()).count(), 20);
        let mut e = Engine::new(s, 48_000.0);
        e.start();
        let (mut l, mut r) = (vec![0.0; 48_000], vec![0.0; 48_000]);
        e.render_stereo(&mut l, &mut r);
        assert!(l.iter().any(|v| v.abs() > 0.05), "the first pattern plays");
    }

    /// "Nile Electro" brings the accent trigger along and takes it away again, unless the user had it on.
    #[test]
    fn pattern_switches_the_accent_trigger() {
        let mut s = Song::default();
        s.load_own_bank(0);
        let nile = s.patterns.iter().position(|p| p.name == "Nile Electro").unwrap();
        assert!(s.patterns[nile].ab && !s.options.trig.on);
        let mut e = Engine::new(s, 48_000.0);
        e.select_pattern(nile);
        assert!(e.song.options.trig.on);
        assert!((e.song.tempo - 127.1).abs() < 1e-3);
        e.select_pattern(0);
        assert_eq!(e.song.options.trig, TrigOptions::default());
        e.song.options.trig.on = true;
        e.select_pattern(nile);
        e.select_pattern(0);
        assert!(e.song.options.trig.on, "the user's own setting stays");
    }

    #[test]
    fn cc_map_and_learn() {
        let mut song = Song::default();
        assert!(apply_cc(&mut song, 20, 0.1));
        assert!((song.kit.params[0].tune - 0.1).abs() < 1e-6);
        assert!(apply_cc(&mut song, 71, 0.9));
        assert!((song.kit.accent - 0.9).abs() < 1e-6);
        assert!(!apply_cc(&mut song, 99, 0.3));
        song.cc_map.push(CcLink { cc: 99, ctl: "OH.pan".into() });
        assert!(apply_cc(&mut song, 99, 0.3));
        assert!((song.kit.params[9].pan - 0.3).abs() < 1e-6);
        song.cc_map.clear();
        assert!(!apply_cc(&mut song, 20, 0.5));
        // every default link points at a real knob
        let mut s2 = Song::default();
        for l in default_cc_map() {
            assert!(control(&mut s2, &l.ctl).is_some(), "{}", l.ctl);
        }
    }

    /// GAIN from the centre (0) to the maximum (127): how much louder each instrument gets.
    #[test]
    fn gain_rise_per_instrument() {
        let peak_at = |i: usize, g: f32| -> f32 {
            let mut song = Song::default();
            song.kit.params[i].gain = g;
            let mut e = Engine::new(song, 48_000.0);
            e.hit(i, 1.0);
            let (mut l, mut r) = (vec![0.0f32; 48_000], vec![0.0f32; 48_000]);
            e.render_stereo(&mut l, &mut r);
            l.iter().chain(r.iter()).fold(0.0f32, |m, s| m.max(s.abs()))
        };
        for i in 0..INSTS {
            let mid = peak_at(i, 128.0 / 255.0);
            let max = peak_at(i, 1.0);
            let quarter = peak_at(i, 64.0 / 255.0);
            let db = |a: f32, b: f32| 20.0 * (a / b).log10();
            println!("{:?}: GAIN -64 {:+.1} dB, GAIN 127 {:+.1} dB (peak {:.2} -> {:.2})", INSTRUMENTS[i], db(quarter, mid), db(max, mid), mid, max);
            assert!(max > mid);
        }
    }

    #[cfg(feature = "original-banks")]
    #[test]
    fn original_presets_are_in_memory() {
        let song = Song::default();
        assert_eq!(song.patterns.len(), PATTERNS);
        assert_eq!(song.kits.len(), KITS);
        let p1 = &song.patterns[0];
        assert_eq!(p1.name, "Preset 001");
        assert_eq!(p1.tempo, Some(128.0));
        let bd: String = p1.vars[0].tracks[0].steps.iter().map(|s| if s.on { 'x' } else { '.' }).collect();
        assert_eq!(bd, "x..x..x.........");
        let acc: String = p1.vars[0].tracks[ACCENT].steps.iter().map(|s| if s.on { 'x' } else { '.' }).collect();
        assert_eq!(acc, "x...x..x....x...");
        let p7 = &song.patterns[6];
        assert_eq!(p7.scale, Scale::EighthTriplet);
        assert_eq!(p7.vars[0].tracks[0].last, 12);
        assert_eq!(song.patterns[31].name, "Preset 032");
        assert_eq!(song.patterns[DEMO_START].name, "Electro Funk");
        assert_eq!(song.kits[0].name, "808 Basic Kit 1");
        assert_eq!(song.kits[1].conga, [true; 3]);
        assert!(song.kits[1].claves && song.kits[1].maracas);
        assert_eq!(song.kits[9].name, "808 Drive Kit 4");
        assert!(song.kits[9].params[0].gain > 0.9);
        assert_eq!(song.kits[10].name, "Classic Kit");
        // every preset has some steps and sounds
        for (i, p) in song.patterns.iter().take(32).enumerate() {
            assert!(p.vars[0].tracks.iter().any(|t| t.steps.iter().any(|s| s.on)), "preset {} is empty", i + 1);
        }
    }

    #[cfg(feature = "original-banks")]
    #[test]
    fn preset_pattern_brings_its_tempo() {
        let mut e = Engine::new(Song::default(), 44_100.0);
        e.select_pattern(1);
        assert_eq!(e.song.tempo, 156.0);
        e.select_pattern(DEMO_START);
        assert_eq!(e.song.tempo, 156.0, "own patterns keep the tempo");
    }

    #[cfg(feature = "original-banks")]
    #[test]
    fn older_saves_get_the_presets() {
        let mut old = Song::default();
        old.patterns = (0..16).map(|i| Pattern::new(&format!("Mine {i}"))).collect();
        old.kits.truncate(16);
        let e = Engine::new(old, 44_100.0);
        assert_eq!(e.song.patterns.len(), PATTERNS);
        assert_eq!(e.song.patterns[0].name, "Mine 0");
        assert_eq!(e.song.patterns[16].name, "Preset 001");
        assert_eq!(e.song.kits.len(), KITS);
    }

    /// GAIN at the top drives the sound into distortion: the waveform's shape changes, not just its size.
    #[test]
    fn gain_matches_the_measured_curve() {
        // peak change against GAIN 0 measured on Roland's plug-in (CH, the least squashed)
        let measure = |i: usize, step: f32| -> (f32, f32) {
            let mut song = Song::default();
            song.kit = Kit::default();
            song.kit.params[i].gain = (step + 128.0) / 255.0;
            song.volume = 0.2;
            let mut e = Engine::new(song, 48_000.0);
            e.hit(i, 1.0);
            let (mut l, mut r) = (vec![0.0f32; 24_000], vec![0.0f32; 24_000]);
            e.render_stereo(&mut l, &mut r);
            let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, s| m.max(s.abs()));
            (peak, (l.iter().chain(r.iter()).map(|s| s * s).sum::<f32>() / 48_000.0).sqrt())
        };
        let peak_at = |i: usize, step: f32| measure(i, step).0;
        let db = |a: f32, b: f32| 20.0 * (a / b).log10();
        for i in 0..INSTS {
            let mid = peak_at(i, 0.0);
            for (step, want) in [(-16.0, -10.0), (-32.0, -20.0), (-64.0, -40.0), (-96.0, -60.0)] {
                let got = db(peak_at(i, step), mid);
                assert!((got - want).abs() < 0.6, "{:?} GAIN {step}: {got:.1} dB, measured {want}", INSTRUMENTS[i]);
            }
            assert_eq!(peak_at(i, -128.0), 0.0, "{:?}: GAIN -128 is silent", INSTRUMENTS[i]);
            // The loud voices already touch the ceiling, so drive makes them denser rather than taller.
            let top = db(measure(i, 127.0).1, measure(i, 0.0).1);
            println!("{:?}: GAIN +127 {top:+.1} dB r.m.s.", INSTRUMENTS[i]);
            assert!(top > 1.0, "{:?}: GAIN +127 must be louder", INSTRUMENTS[i]);
        }
        assert!((gain_drive(1.0) - 10f32.powf(0.3 * 127.0 / 20.0)).abs() < 1e-3);
    }

    #[test]
    fn gain_maximum_distorts() {
        let wave = |g: f32| -> Vec<f32> {
            let mut song = Song::default();
            song.kit = Kit::default();
            song.kit.params[0].gain = g;
            song.volume = 0.3;
            let mut e = Engine::new(song, 48_000.0);
            e.hit(0, 1.0);
            let (mut l, mut r) = (vec![0.0f32; 6_000], vec![0.0f32; 6_000]);
            e.render_stereo(&mut l, &mut r);
            let peak = l.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            l.iter().map(|s| s / peak).collect()
        };
        let shape_change = |a: &[f32], b: &[f32]| (a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>() / a.len() as f32).sqrt();
        let clean = wave(0.5);
        let low = wave(0.3);
        let driven = wave(1.0);
        let d_low = shape_change(&clean, &low);
        let d_max = shape_change(&clean, &driven);
        println!("shape change: GAIN below centre {d_low:.3}, GAIN maximum {d_max:.3}");
        assert!(d_low < 0.01, "turning GAIN down must stay clean");
        assert!(d_max > 0.1, "no distortion at maximum GAIN");
    }

    #[cfg(feature = "original-banks")]
    #[test]
    fn every_original_bank_loads_and_plays() {
        for (i, (name, _)) in FACTORY_BANKS.iter().enumerate() {
            let mut song = Song::default();
            song.load_factory_bank(i);
            assert_eq!(song.patterns.len(), PATTERNS, "{name}");
            assert_eq!(song.kits.len(), KITS, "{name}");
            let named = song.patterns.iter().filter(|p| p.tempo.is_some()).count();
            assert!(named >= 32, "{name}: only {named} patterns");
            let mut e = Engine::new(song, 44_100.0);
            e.start();
            let (mut l, mut r) = (vec![0.0f32; 88_200], vec![0.0f32; 88_200]);
            e.render_stereo(&mut l, &mut r);
            assert!(l.iter().all(|x| x.is_finite()));
            assert!(l.iter().any(|x| x.abs() > 0.02), "{name}: first pattern is silent");
        }
        let mut s = Song::default();
        s.load_factory_bank(1);
        assert_eq!(s.bank, "Pharaoh Love");
        assert_eq!(s.kits[0].name, "Pharaoh Kit 01");
        assert_eq!(s.patterns[0].name, "Pharaoh Beat 01");
        s.load_factory_bank(2);
        assert_eq!(s.kits[0].name, "The Beat Kit");
        assert_eq!(s.patterns[0].name, "The Beat");
        s.load_factory_bank(6);
        assert_eq!(s.kits.iter().filter(|k| !k.name.starts_with("Kit ")).count(), 33, "Techno has 33 kits");
    }

    #[cfg(feature = "original-banks")]
    #[test]
    fn pattern_brings_its_accent_level() {
        let mut s = Song::default();
        s.load_factory_bank(2);
        let want = s.patterns.iter().position(|p| p.accent.unwrap_or(0.0) > 0.5).expect("an accented pattern");
        let mut e = Engine::new(s, 44_100.0);
        e.select_pattern(want);
        assert!(e.song.kit.accent > 0.5);
    }
}

