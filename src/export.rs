//! Pattern export (stands in for the original's "Drag & Drop Pattern as MIDI / Audio", manual p.7 and p.12):
//! a variation (or an AB pair) is written as a Standard MIDI File or a WAV file that can be dragged into a DAW.
//! Also bank files (patterns + kits, manual p.9–10).

use crate::engine::{Engine, Kit, Pattern, Song, ACCENT, INSTS, NOTE_OUT, SHUFFLE_MAX, STEPS, WEAK_LEVEL};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The person's own folder: $HOME, or %USERPROFILE% on Windows (where HOME, if set at all, belongs
/// to some other tool).
fn user_dir() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// ~/LINUX-8080 (created when needed). Before the rename it was ~/LINUX-808: if only that one
/// exists, it is renamed, so saved banks and exports stay where the program looks.
pub fn home_dir() -> PathBuf {
    let home = user_dir();
    let dir = home.join("LINUX-8080");
    let old = home.join("LINUX-808");
    if !dir.exists() && old.is_dir() && std::fs::rename(&old, &dir).is_err() {
        return old;
    }
    dir
}

pub fn export_dir() -> PathBuf {
    home_dir().join("Export")
}

pub fn bank_dir() -> PathBuf {
    home_dir().join("Banks")
}

const PPQ: u32 = 96;
const LETTERS: [&str; 8] = ["A", "B", "C", "D", "E", "F", "G", "H"];

fn safe(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "untitled".into() } else { s }
}

fn label(vars: &[usize]) -> String {
    vars.iter().map(|&v| LETTERS[v.min(7)]).collect()
}

/// One note in the exported sequence (time in ticks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub tick: u32,
    pub len: u32,
    pub key: u8,
    pub vel: u8,
}

/// The notes of the variations `vars` played one after another, each track for its full length.
pub fn pattern_notes(song: &Song, pat: &Pattern, vars: &[usize], tempo: f32) -> (Vec<Note>, u32) {
    let spb = pat.scale.steps_per_beat();
    let step = PPQ as f64 / spb;
    let total_steps = STEPS * vars.len();
    let ticks = (total_steps as f64 * step).round() as u32;
    let flam = (pat.flam_ms() as f64 * 0.001 * tempo as f64 / 60.0 * PPQ as f64).round() as u32;
    let mut out = Vec::new();
    let pos = |t: usize, k: usize| -> (usize, usize) {
        // per-track LAST STEP: the track loops on its own length inside the exported span
        let total: usize = vars.iter().map(|&v| pat.vars[v].tracks[t].last.clamp(1, STEPS)).sum::<usize>().max(1);
        let mut p = k % total;
        for &v in vars {
            let len = pat.vars[v].tracks[t].last.clamp(1, STEPS);
            if p < len {
                return (v, p);
            }
            p -= len;
        }
        (vars[0], 0)
    };
    for k in 0..total_steps {
        let (av, as_) = pos(ACCENT, k);
        let accent = pat.vars[av].tracks[ACCENT].steps[as_].on;
        let base = k as f64 * step;
        for t in 0..INSTS {
            if !song.audible(t) {
                continue;
            }
            let (v, s) = pos(t, k);
            let st = pat.vars[v].tracks[t].steps[s];
            if !st.on {
                continue;
            }
            let swing = if k % 2 == 1 { song.shuffle as f64 * pat.inst_shuffle[t] as f64 * SHUFFLE_MAX * step } else { 0.0 };
            let alt = match t {
                2..=4 => song.kit.conga[t - 2],
                5 => song.kit.claves,
                6 => song.kit.maracas,
                _ => false,
            };
            let key = if alt { NOTE_OUT[t].1 } else { NOTE_OUT[t].0 };
            let vel = |weak: bool, acc: bool| -> u8 {
                if acc {
                    127
                } else if weak {
                    (100.0 * WEAK_LEVEL) as u8
                } else {
                    100
                }
            };
            let start = (base + swing).round() as u32;
            let len = (step / 2.0).max(1.0) as u32;
            if st.sub >= 2 {
                for i in 0..st.sub as u32 {
                    let tk = (base + swing + step * i as f64 / st.sub as f64).round() as u32;
                    out.push(Note { tick: tk, len: (len / st.sub as u32).max(1), key, vel: vel(st.weak, accent && i == 0) });
                }
            } else if st.flam {
                out.push(Note { tick: start, len: flam.max(1), key, vel: (vel(st.weak, false) as f32 * 0.6) as u8 });
                out.push(Note { tick: start + flam, len, key, vel: vel(st.weak, accent) });
            } else {
                out.push(Note { tick: start, len, key, vel: vel(st.weak, accent) });
            }
        }
    }
    out.sort_by_key(|n| (n.tick, n.key));
    (out, ticks)
}

fn vlq(mut v: u32, out: &mut Vec<u8>) {
    let mut buf = [0u8; 5];
    let mut i = 4;
    buf[i] = (v & 0x7f) as u8;
    v >>= 7;
    while v > 0 {
        i -= 1;
        buf[i] = 0x80 | (v & 0x7f) as u8;
        v >>= 7;
    }
    out.extend_from_slice(&buf[i..]);
}

/// Standard MIDI File, format 0, channel 10.
pub fn midi_bytes(name: &str, notes: &[Note], end: u32, tempo: f32) -> Vec<u8> {
    let mut ev: Vec<(u32, u8, Vec<u8>)> = Vec::new(); // (tick, order, bytes) — note-offs before note-ons
    for n in notes {
        ev.push((n.tick, 1, vec![0x99, n.key, n.vel.max(1)]));
        ev.push((n.tick + n.len, 0, vec![0x89, n.key, 0]));
    }
    ev.sort_by_key(|e| (e.0, e.1));
    let mut trk = Vec::new();
    // tempo, time signature 4/4, track name
    let us = (60_000_000.0 / tempo.max(1.0)) as u32;
    trk.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    trk.extend_from_slice(&[0x00, 0xFF, 0x58, 0x04, 4, 2, 24, 8]);
    let nm = name.as_bytes();
    trk.extend_from_slice(&[0x00, 0xFF, 0x03]);
    vlq(nm.len() as u32, &mut trk);
    trk.extend_from_slice(nm);
    let mut last = 0;
    for (t, _, b) in ev {
        vlq(t - last, &mut trk);
        trk.extend_from_slice(&b);
        last = t;
    }
    vlq(end.saturating_sub(last), &mut trk);
    trk.extend_from_slice(&[0xFF, 0x2F, 0x00]);
    let mut f = Vec::new();
    f.extend_from_slice(b"MThd");
    f.extend_from_slice(&6u32.to_be_bytes());
    f.extend_from_slice(&0u16.to_be_bytes());
    f.extend_from_slice(&1u16.to_be_bytes());
    f.extend_from_slice(&(PPQ as u16).to_be_bytes());
    f.extend_from_slice(b"MTrk");
    f.extend_from_slice(&(trk.len() as u32).to_be_bytes());
    f.extend_from_slice(&trk);
    f
}

/// Render the variations as one seamless loop: the sequence plays twice and the second pass is kept,
/// so the tails of the end ring into the start as they would when looping.
pub fn render_loop(song: &Song, vars: &[usize], tempo: f32, sr: f32) -> (Vec<f32>, Vec<f32>) {
    let mut s = song.clone();
    s.tempo = tempo;
    s.daw_lock = false;
    s.options.sub_out.clear();
    let pat = &s.patterns[s.pattern];
    let len = (sr as f64 * 60.0 / tempo as f64 / pat.scale.steps_per_beat() * (STEPS * vars.len()) as f64).round() as usize;
    let mut e = Engine::new(s, sr);
    e.select_vars(vars.to_vec(), true);
    e.start();
    let mut l = vec![0.0; len * 2];
    let mut r = vec![0.0; len * 2];
    e.render_stereo(&mut l, &mut r);
    (l.split_off(len), r.split_off(len))
}

/// 24-bit stereo WAV.
pub fn wav_bytes(l: &[f32], r: &[f32], sr: u32) -> Vec<u8> {
    let n = l.len().min(r.len());
    let data = (n * 6) as u32;
    let mut f = Vec::with_capacity(44 + data as usize);
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(36 + data).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&2u16.to_le_bytes());
    f.extend_from_slice(&sr.to_le_bytes());
    f.extend_from_slice(&(sr * 6).to_le_bytes());
    f.extend_from_slice(&6u16.to_le_bytes());
    f.extend_from_slice(&24u16.to_le_bytes());
    f.extend_from_slice(b"data");
    f.extend_from_slice(&data.to_le_bytes());
    for i in 0..n {
        for x in [l[i], r[i]] {
            let v = (x.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
            f.extend_from_slice(&v.to_le_bytes()[..3]);
        }
    }
    f
}

/// Write the variations of the current pattern to ~/LINUX-8080/Export. Returns the file path.
pub fn export_pattern(song: &Song, vars: &[usize], tempo: f32, audio: bool) -> Result<PathBuf, String> {
    let pat = &song.patterns[song.pattern];
    let name = format!("{} {}", pat.name, label(vars));
    let dir = export_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}_{}.{}", safe(&pat.name), label(vars), if audio { "wav" } else { "mid" }));
    let bytes = if audio {
        let (l, r) = render_loop(song, vars, tempo, 44_100.0);
        wav_bytes(&l, &r, 44_100)
    } else {
        let (notes, end) = pattern_notes(song, pat, vars, tempo);
        midi_bytes(&name, &notes, end, tempo)
    };
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Open a folder in the file manager.
pub fn open_folder(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(dir).spawn();
}

/// A bank file: all patterns and kits.
#[derive(Serialize, Deserialize)]
pub struct Bank {
    pub name: String,
    pub patterns: Vec<Pattern>,
    pub kits: Vec<Kit>,
}

const BANK_EXT: &str = "l808bank";

/// The banks saved in ~/LINUX-8080/Banks, by name.
pub fn list_banks() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(bank_dir())
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    if p.extension().and_then(|x| x.to_str()) == Some(BANK_EXT) {
                        p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn bank_path(name: &str) -> PathBuf {
    bank_dir().join(format!("{}.{BANK_EXT}", safe(name)))
}

pub fn save_bank(song: &Song, name: &str) -> Result<PathBuf, String> {
    let mut kits = song.kits.clone();
    if let Some(k) = kits.get_mut(song.kit_index) {
        *k = song.kit.clone();
    }
    let b = Bank { name: name.to_string(), patterns: song.patterns.clone(), kits };
    std::fs::create_dir_all(bank_dir()).map_err(|e| e.to_string())?;
    let path = bank_path(name);
    let json = serde_json::to_string_pretty(&b).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load_bank(name: &str) -> Result<Bank, String> {
    let text = std::fs::read_to_string(bank_path(name)).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn delete_bank(name: &str) -> Result<(), String> {
    std::fs::remove_file(bank_path(name)).map_err(|e| e.to_string())
}

/// BANK → Import: a LINUX-8080 bank file or a bank file saved by the original plug-in (.bin).
pub fn import_bank_file(path: &std::path::Path) -> Result<Bank, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if crate::bankfile::is_original_bank(&bytes) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported");
        let name = stem.trim_start_matches('~').trim();
        return crate::bankfile::read_original_bank(&bytes, if name.is_empty() { "Imported" } else { name });
    }
    let text = String::from_utf8(bytes).map_err(|_| "not a bank file".to_string())?;
    serde_json::from_str(&text).map_err(|_| "not a bank file".to_string())
}

/// BANK → Export: the current patterns and kits as a LINUX-8080 bank file at `path`.
pub fn export_bank_file(song: &Song, name: &str, path: &std::path::Path) -> Result<(), String> {
    let mut kits = song.kits.clone();
    if let Some(k) = kits.get_mut(song.kit_index) {
        *k = song.kit.clone();
    }
    let b = Bank { name: name.to_string(), patterns: song.patterns.clone(), kits };
    let json = serde_json::to_string_pretty(&b).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Bank files from the original (.bin) put in the Banks folder; listed under BANK → Load….
pub fn list_original_bank_files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(bank_dir())
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("bin"))).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// The Windows file chooser (GetOpenFileNameW / GetSaveFileNameW).
/// Blocks until the person chooses, so call it from a thread. None = cancelled.
#[cfg(windows)]
pub fn pick_file(save: bool, suggested: &str) -> Result<Option<PathBuf>, String> {
    use std::ffi::{c_void, OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    /// OPENFILENAMEW
    #[repr(C)]
    struct OpenFileName {
        size: u32,
        owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        max_custom_filter: u32,
        filter_index: u32,
        file: *mut u16,
        max_file: u32,
        file_title: *mut u16,
        max_file_title: u32,
        initial_dir: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        def_ext: *const u16,
        cust_data: isize,
        hook: *mut c_void,
        template_name: *const u16,
        reserved: *mut c_void,
        reserved2: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileName) -> i32;
        fn GetSaveFileNameW(ofn: *mut OpenFileName) -> i32;
        fn CommDlgExtendedError() -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
    }
    const OVERWRITE_PROMPT: u32 = 0x2;
    const HIDE_READ_ONLY: u32 = 0x4;
    const NO_CHANGE_DIR: u32 = 0x8;
    const PATH_MUST_EXIST: u32 = 0x800;
    const FILE_MUST_EXIST: u32 = 0x1000;
    const EXPLORER: u32 = 0x80000;

    let wide = |s: &OsStr| -> Vec<u16> { s.encode_wide().chain([0]).collect() };
    let start = bank_dir();
    let _ = std::fs::create_dir_all(&start);
    let dir = wide(start.as_os_str());
    let title = wide(OsStr::new(if save { "Export bank" } else { "Import a bank file" }));
    // pairs of text and pattern, each ended by a 0; `wide` adds the last one
    let filter = wide(OsStr::new(if save {
        "Bank files (*.l808bank)\0*.l808bank\0"
    } else {
        "Bank files (*.bin, *.l808bank)\0*.bin;*.l808bank\0All files\0*.*\0"
    }));
    let ext = wide(OsStr::new(BANK_EXT));
    let mut file = vec![0u16; 4096];
    if save {
        for (to, from) in file[..4095].iter_mut().zip(OsStr::new(suggested).encode_wide()) {
            *to = from;
        }
    }
    let checks = if save { OVERWRITE_PROMPT } else { FILE_MUST_EXIST };
    let mut ofn = OpenFileName {
        size: std::mem::size_of::<OpenFileName>() as u32,
        // the DAW's window, so the chooser opens in front of it
        owner: unsafe { GetForegroundWindow() },
        instance: std::ptr::null_mut(),
        filter: filter.as_ptr(),
        custom_filter: std::ptr::null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: std::ptr::null_mut(),
        max_file_title: 0,
        initial_dir: dir.as_ptr(),
        title: title.as_ptr(),
        flags: EXPLORER | NO_CHANGE_DIR | HIDE_READ_ONLY | PATH_MUST_EXIST | checks,
        file_offset: 0,
        file_extension: 0,
        def_ext: ext.as_ptr(),
        cust_data: 0,
        hook: std::ptr::null_mut(),
        template_name: std::ptr::null(),
        reserved: std::ptr::null_mut(),
        reserved2: 0,
        flags_ex: 0,
    };
    let chosen = unsafe { if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) } } != 0;
    if chosen {
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        return Ok(Some(PathBuf::from(OsString::from_wide(&file[..len]))));
    }
    // 0 = the person pressed Cancel
    match unsafe { CommDlgExtendedError() } {
        0 => Ok(None),
        e => Err(format!("the file chooser failed (error {e:#x})")),
    }
}

/// The file chooser of the desktop (zenity on GNOME and most others, kdialog on KDE).
/// Blocks until the person chooses, so call it from a thread. None = cancelled or no chooser.
#[cfg(not(windows))]
pub fn pick_file(save: bool, suggested: &str) -> Result<Option<PathBuf>, String> {
    let start = bank_dir();
    let _ = std::fs::create_dir_all(&start);
    let start_file = start.join(suggested);
    let tries: Vec<(&str, Vec<String>)> = if save {
        vec![
            ("zenity", vec!["--file-selection".into(), "--save".into(), "--confirm-overwrite".into(), "--title=Export bank".into(), format!("--filename={}", start_file.display())]),
            ("kdialog", vec!["--getsavefilename".into(), start_file.display().to_string(), "*.l808bank".into()]),
        ]
    } else {
        vec![
            ("zenity", vec!["--file-selection".into(), "--title=Import a bank file".into(), "--file-filter=Bank files (.bin .l808bank) | *.bin *.l808bank".into(), "--file-filter=All files | *".into(), format!("--filename={}/", start.display())]),
            ("kdialog", vec!["--getopenfilename".into(), start.display().to_string(), "*.bin *.l808bank|Bank files".into()]),
        ]
    };
    for (cmd, args) in tries {
        match std::process::Command::new(cmd).args(&args).output() {
            Ok(out) => {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if out.status.success() && !s.is_empty() { Some(PathBuf::from(s)) } else { None });
            }
            Err(_) => continue,
        }
    }
    Err("no file chooser found".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_file_is_well_formed() {
        let song = Song::default();
        // our demo "Electro Funk" (after the original's presets)
        let pat = &song.patterns[crate::engine::DEMO_START];
        let (notes, end) = pattern_notes(&song, pat, &[0], 120.0);
        assert_eq!(end, 16 * 24);
        // demo pattern A: BD on steps 1 and 11, accented on 1
        let bd: Vec<_> = notes.iter().filter(|n| n.key == 36).collect();
        assert_eq!(bd.len(), 2);
        assert_eq!(bd[0].tick, 0);
        assert_eq!(bd[0].vel, 127);
        assert_eq!(bd[1].tick, 10 * 24);
        let f = midi_bytes("x", &notes, end, 120.0);
        assert_eq!(&f[0..4], b"MThd");
        assert_eq!(&f[14..18], b"MTrk");
        let len = u32::from_be_bytes([f[18], f[19], f[20], f[21]]) as usize;
        assert_eq!(f.len(), 22 + len);
        assert_eq!(&f[f.len() - 3..], &[0xFF, 0x2F, 0x00]);
    }

    #[test]
    fn audio_loop_has_the_right_length() {
        let song = Song::default();
        let (l, r) = render_loop(&song, &[0], 120.0, 44_100.0);
        assert_eq!(l.len(), 88_200);
        assert_eq!(r.len(), 88_200);
        assert!(l.iter().any(|s| s.abs() > 0.05));
        let w = wav_bytes(&l, &r, 44_100);
        assert_eq!(w.len(), 44 + 88_200 * 6);
    }
}
