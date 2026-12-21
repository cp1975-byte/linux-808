//! C interface around the plug-in's engine for the web app: one instance runs in the audio thread,
//! a second one in the page keeps the song for display, saving and WAV export.
#![allow(dead_code)]

#[path = "../../src/engine.rs"]
mod engine;
#[path = "../../src/synth.rs"]
mod synth;
#[path = "../../src/trig.rs"]
mod trig;

use engine::*;
use serde::{Deserialize, Serialize};

const BLOCK: usize = 128;

struct App {
    e: Engine,
    l: [f32; BLOCK],
    r: [f32; BLOCK],
    /// playing, pattern, then (variation, step) for each track (step −1 = not playing), then the lights.
    state: [f32; 2 + TRACKS * 2 + INSTS],
    text: Vec<u8>,
    wav: (Vec<f32>, Vec<f32>),
}

static mut APP: Option<App> = None;

// The module is only ever used from the one thread that made it.
#[allow(static_mut_refs)]
fn app() -> &'static mut App {
    unsafe { APP.as_mut().expect("l808_new comes first") }
}

fn fresh(mut song: Song, sr: f32) -> Engine {
    song.daw_lock = false;
    song.options.low_cpu = false;
    Engine::new(song, sr)
}

#[no_mangle]
#[allow(static_mut_refs)]
pub extern "C" fn l808_new(sr: f32) {
    let app = App {
        e: fresh(Song::default(), sr),
        l: [0.0; BLOCK],
        r: [0.0; BLOCK],
        state: [0.0; 2 + TRACKS * 2 + INSTS],
        text: vec![],
        wav: (vec![], vec![]),
    };
    unsafe { APP = Some(app) }
}

/// Room for `n` bytes of text coming in; returns its address.
#[no_mangle]
pub extern "C" fn l808_text(n: usize) -> *mut u8 {
    let t = &mut app().text;
    t.clear();
    t.resize(n, 0);
    t.as_mut_ptr()
}

#[no_mangle]
pub extern "C" fn l808_text_ptr() -> *const u8 {
    app().text.as_ptr()
}

#[no_mangle]
pub extern "C" fn l808_left() -> *const f32 {
    app().l.as_ptr()
}

#[no_mangle]
pub extern "C" fn l808_right() -> *const f32 {
    app().r.as_ptr()
}

#[no_mangle]
pub extern "C" fn l808_render(n: usize) {
    let a = app();
    let n = n.min(BLOCK);
    a.e.render_stereo(&mut a.l[..n], &mut a.r[..n]);
}

#[no_mangle]
pub extern "C" fn l808_state() -> *const f32 {
    let a = app();
    a.state[0] = a.e.playing as u8 as f32;
    a.state[1] = a.e.song.pattern as f32;
    for t in 0..TRACKS {
        a.state[2 + t * 2] = a.e.now[t].0 as f32;
        a.state[3 + t * 2] = a.e.now[t].1.map_or(-1.0, |s| s as f32);
    }
    a.state[2 + TRACKS * 2..].copy_from_slice(&a.e.lights);
    a.state.as_ptr()
}

#[no_mangle]
pub extern "C" fn l808_start() {
    app().e.start();
}

#[no_mangle]
pub extern "C" fn l808_stop() {
    app().e.stop();
}

#[no_mangle]
pub extern "C" fn l808_hit(inst: usize) {
    if inst < INSTS {
        app().e.hit(inst, 1.0);
    }
}

/// flags: 1 on, 2 weak, 4 flam, 8/16/24/32 = 1–4 hits in the step.
#[no_mangle]
pub extern "C" fn l808_step(p: usize, v: usize, t: usize, s: usize, flags: u32) {
    if p < PATTERNS && v < VARS && t < TRACKS && s < STEPS {
        let sub = ((flags >> 3) & 7) as u8;
        app().e.song.patterns[p].vars[v].tracks[t].steps[s] = Step { on: flags & 1 != 0, weak: flags & 2 != 0, flam: flags & 4 != 0, sub };
    }
}

#[no_mangle]
pub extern "C" fn l808_last(p: usize, v: usize, t: usize, n: usize) {
    if p < PATTERNS && v < VARS && t < TRACKS {
        app().e.song.patterns[p].vars[v].tracks[t].last = n.clamp(1, STEPS);
    }
}

#[no_mangle]
pub extern "C" fn l808_scale(p: usize, i: usize) {
    if p < PATTERNS {
        app().e.song.patterns[p].scale = Scale::ALL[i.min(3)];
    }
}

/// id: 0 volume, 1 shuffle, 2 accent, 3 tempo, 4–6 trigger on / level / tone,
/// 100 + 10 × instrument + level, tune, tone, decay, snappy, gain, pan.
#[no_mangle]
pub extern "C" fn l808_set(id: usize, v: f32) {
    let s = &mut app().e.song;
    let v = if v.is_finite() { v } else { 0.0 };
    let u = v.clamp(0.0, 1.0);
    match id {
        0 => s.volume = u,
        1 => s.shuffle = u,
        2 => s.kit.accent = u,
        3 => s.tempo = v.clamp(TEMPO_MIN, TEMPO_MAX),
        4 => s.options.trig.on = u > 0.5,
        5 => s.options.trig.level = u,
        6 => s.options.trig.tone = u,
        100.. => {
            if let Some(p) = s.kit.params.get_mut((id - 100) / 10) {
                match (id - 100) % 10 {
                    0 => p.level = u,
                    1 => p.tune = u,
                    2 => p.tone = u,
                    3 => p.decay = u,
                    4 => p.snappy = u,
                    5 => p.gain = u,
                    6 => p.pan = u,
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

/// what: 0 mute, 1 solo, 2 alternate sound.
#[no_mangle]
pub extern "C" fn l808_flag(what: usize, inst: usize, on: u32) {
    let s = &mut app().e.song;
    let on = on != 0;
    if inst >= INSTS {
        return;
    }
    match (what, inst) {
        (0, _) => s.mute[inst] = on,
        (1, _) => s.solo[inst] = on,
        (2, 2..=4) => s.kit.conga[inst - 2] = on,
        (2, 5) => s.kit.claves = on,
        (2, 6) => s.kit.maracas = on,
        _ => {}
    }
}

#[no_mangle]
pub extern "C" fn l808_pattern(i: usize) {
    app().e.select_pattern(i);
}

/// The variations to play, one bit each, in order A–H.
#[no_mangle]
pub extern "C" fn l808_vars(mask: u32) {
    app().e.select_vars((0..VARS).filter(|v| mask >> v & 1 == 1).collect(), false);
}

#[no_mangle]
pub extern "C" fn l808_kit(i: usize) {
    app().e.song.select_kit(i);
}

/// Load one of LINUX-808's own banks.
#[no_mangle]
pub extern "C" fn l808_bank(i: usize) {
    app().e.song.load_own_bank(i);
}

/// Back to the patterns and kits the app starts with.
#[no_mangle]
pub extern "C" fn l808_factory() {
    let s = &mut app().e.song;
    let (volume, trig) = (s.volume, s.options.trig.clone());
    *s = Song { volume, daw_lock: false, ..Song::default() };
    s.options.trig = trig;
}

/// The song without its patterns.
#[derive(Serialize, Deserialize)]
struct Meta {
    kit: Kit,
    kits: Vec<Kit>,
    kit_index: usize,
    pattern: usize,
    volume: f32,
    shuffle: f32,
    tempo: f32,
    mute: Vec<bool>,
    solo: Vec<bool>,
    bank: String,
    trig: trig::TrigOptions,
}

/// A bank file as the plug-in reads and writes it (BANK → Import… / Export…).
#[derive(Serialize, Deserialize)]
struct Bank {
    name: String,
    patterns: Vec<Pattern>,
    kits: Vec<Kit>,
}

fn put(text: Result<Vec<u8>, serde_json::Error>) -> usize {
    let a = app();
    a.text = text.unwrap_or_default();
    a.text.len()
}

/// Text out: the song without its patterns. Returns the length; read it at `l808_text_ptr`.
#[no_mangle]
pub extern "C" fn l808_get_meta() -> usize {
    let s = &app().e.song;
    put(serde_json::to_vec(&Meta {
        kit: s.kit.clone(),
        kits: s.kits.clone(),
        kit_index: s.kit_index,
        pattern: s.pattern,
        volume: s.volume,
        shuffle: s.shuffle,
        tempo: s.tempo,
        mute: s.mute.clone(),
        solo: s.solo.clone(),
        bank: s.bank.clone(),
        trig: s.options.trig.clone(),
    }))
}

#[no_mangle]
pub extern "C" fn l808_get_pattern(i: usize) -> usize {
    put(serde_json::to_vec(&app().e.song.patterns[i.min(PATTERNS - 1)]))
}

#[no_mangle]
pub extern "C" fn l808_get_bank() -> usize {
    let s = &app().e.song;
    let mut kits = s.kits.clone();
    if let Some(k) = kits.get_mut(s.kit_index) {
        *k = s.kit.clone();
    }
    put(serde_json::to_vec(&Bank { name: s.bank.clone(), patterns: s.patterns.clone(), kits }))
}

fn sound_pattern(p: &Pattern) -> bool {
    p.vars.len() == VARS && p.inst_shuffle.len() == INSTS && p.vars.iter().all(|v| v.tracks.len() == TRACKS && v.tracks.iter().all(|t| t.steps.len() == STEPS && (1..=STEPS).contains(&t.last)))
}

fn sound_kit(k: &Kit) -> bool {
    k.params.len() == INSTS
}

/// Text in (written at `l808_text`). Returns 1 when it was accepted.
#[no_mangle]
pub extern "C" fn l808_put_meta() -> u32 {
    let a = app();
    let Ok(m) = serde_json::from_slice::<Meta>(&a.text) else { return 0 };
    if !sound_kit(&m.kit) || !m.kits.iter().all(sound_kit) || m.mute.len() != INSTS || m.solo.len() != INSTS {
        return 0;
    }
    let s = &mut a.e.song;
    s.kit = m.kit;
    s.kits = m.kits;
    s.kit_index = m.kit_index;
    s.pattern = m.pattern;
    s.volume = m.volume;
    s.shuffle = m.shuffle;
    s.tempo = m.tempo;
    s.mute = m.mute;
    s.solo = m.solo;
    s.bank = m.bank;
    s.options.trig = m.trig;
    s.normalize();
    1
}

#[no_mangle]
pub extern "C" fn l808_put_pattern(i: usize) -> u32 {
    let a = app();
    match serde_json::from_slice::<Pattern>(&a.text) {
        Ok(p) if i < PATTERNS && sound_pattern(&p) => {
            a.e.song.patterns[i] = p;
            1
        }
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn l808_put_bank() -> u32 {
    let a = app();
    let Ok(b) = serde_json::from_slice::<Bank>(&a.text) else { return 0 };
    if b.patterns.is_empty() || b.kits.is_empty() || !b.patterns.iter().all(sound_pattern) || !b.kits.iter().all(sound_kit) {
        return 0;
    }
    let s = &mut a.e.song;
    s.patterns = b.patterns;
    s.kits = b.kits;
    s.bank = b.name;
    s.kit_index = 0;
    s.kit = s.kits[0].clone();
    s.pattern = 0;
    s.normalize();
    s.pattern_settings();
    1
}

/// Render the chosen variations as a seamless loop (the second pass is kept, so tails wrap round).
/// Returns the number of frames; the sides are at `l808_loop_left` / `l808_loop_right`.
#[no_mangle]
pub extern "C" fn l808_loop(mask: u32, sr: f32) -> usize {
    let a = app();
    let vars: Vec<usize> = (0..VARS).filter(|v| mask >> v & 1 == 1).collect();
    if vars.is_empty() {
        return 0;
    }
    let s = a.e.song.clone();
    let spb = s.patterns[s.pattern].scale.steps_per_beat();
    let len = (sr as f64 * 60.0 / s.tempo as f64 / spb * (STEPS * vars.len()) as f64).round() as usize;
    let mut e = fresh(s, sr);
    e.select_vars(vars, true);
    e.start();
    let (mut l, mut r) = (vec![0.0; len * 2], vec![0.0; len * 2]);
    e.render_stereo(&mut l, &mut r);
    a.wav = (l.split_off(len), r.split_off(len));
    len
}

#[no_mangle]
pub extern "C" fn l808_loop_left() -> *const f32 {
    app().wav.0.as_ptr()
}

#[no_mangle]
pub extern "C" fn l808_loop_right() -> *const f32 {
    app().wav.1.as_ptr()
}
