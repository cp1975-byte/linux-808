//! LINUX-8080 stand-alone app (the same engine and panel as the plug-in).

// no console window next to the app on Windows
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(windows, path = "audio_win.rs")]
mod audio;
#[cfg_attr(windows, path = "midi_win.rs")]
mod midi;

use eframe::egui;
use linux808::engine::{Engine, Song};
use linux808::ui::{self, Host, View};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn save_path() -> PathBuf {
    if let (true, Some(dir)) = (cfg!(windows), std::env::var_os("APPDATA")) {
        return PathBuf::from(dir).join("LINUX-8080").join("song.json");
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("linux808").join("song.json")
}

fn load_song() -> Option<Song> {
    serde_json::from_str(&std::fs::read_to_string(save_path()).ok()?).ok()
}

fn save_song(song: &Song) {
    let p = save_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(song) {
        let _ = std::fs::write(p, text);
    }
}

struct App {
    engine: Arc<Mutex<Engine>>,
    view: View,
    sound: Option<&'static str>,
    screenshot: Option<PathBuf>,
    frame: u32,
    shot_requested: bool,
    plugin_look: bool,
}

impl App {
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        ctx.request_repaint();
        self.frame += 1;
        if self.frame >= 120 && !self.shot_requested {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                if let Err(e) = buf.save(&path) {
                    eprintln!("could not save the picture: {e}");
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frame > 1200 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_screenshot(ctx);
        // --plugin-look (checks only): draw the panel as it looks inside a DAW
        let host = if self.plugin_look { Host::Plugin } else { Host::Standalone { sound: self.sound } };
        ui::draw(ctx, &self.engine, &mut self.view, host);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.screenshot.is_none() {
            if let Ok(e) = self.engine.lock() {
                save_song(&e.song);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let open_edit = args.iter().any(|a| a == "--edit");
    let open_list = args.iter().any(|a| a == "--list");
    let open_panel = args.iter().any(|a| a == "--panel");
    let open_options = args.iter().any(|a| a == "--options");
    let open_sub_out = args.iter().any(|a| a == "--subout");
    let open_trig = args.iter().any(|a| a == "--trig");
    let open_help = args.iter().any(|a| a == "--helpwin");
    let open_about = args.iter().any(|a| a == "--about");
    let plugin_look = args.iter().any(|a| a == "--plugin-look");
    let ab = args.iter().any(|a| a == "--ab");
    let compact = args.iter().any(|a| a == "--compact");
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);

    // --render-hits <wav>: one hit of each instrument (BD SD LT MT HT RS CP CB CY OH CH), 2 s apart
    // from 1 s, MIDI velocity 100, 48 kHz, default kit; no window. Used to compare with recordings.
    // With --circuit, through the component-level circuit engine.
    if let Some(path) = args.iter().position(|a| a == "--render-hits").and_then(|i| args.get(i + 1)) {
        let sr = 48_000usize;
        let mut song = Song::default();
        song.daw_lock = false;
        song.options.circuit = args.iter().any(|a| a == "--circuit");
        let mut e = Engine::new(song, sr as f32);
        let notes = [36u8, 38, 43, 47, 50, 37, 39, 56, 49, 46, 42];
        let total = sr * (2 + 2 * notes.len());
        let (mut l, mut r) = (vec![0.0f32; total], vec![0.0f32; total]);
        let mut pos = 0;
        for (i, &n) in notes.iter().enumerate() {
            let at = sr * (1 + 2 * i);
            e.render_stereo(&mut l[pos..at], &mut r[pos..at]);
            linux808::midi_note_on(&mut e, n, 100.0 / 127.0);
            pos = at;
        }
        e.render_stereo(&mut l[pos..], &mut r[pos..]);
        std::fs::write(path, linux808::export::wav_bytes(&l, &r, sr as u32)).expect("write the WAV");
        return Ok(());
    }

    // A check run always starts from the built-in patterns and never touches saved work.
    let mut song = if screenshot.is_some() { Song::default() } else { load_song().unwrap_or_default() };
    song.daw_lock = false;
    if ab {
        song.patterns[song.pattern].ab = true;
    }
    if compact {
        song.options.compact = true;
    }
    // --bank <name>: start with one of the original's banks (for checks)
    if let Some(name) = args.iter().position(|a| a == "--bank").and_then(|i| args.get(i + 1)) {
        if let Some(i) = linux808::engine::FACTORY_BANKS.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) {
            song.load_factory_bank(i);
        } else if let Some(i) = linux808::engine::OWN_BANKS.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) {
            song.load_own_bank(i);
        }
    }
    let rate = song.options.rate() as f32;
    let engine = Arc::new(Mutex::new(Engine::new(song, rate)));
    let sound = audio::start(engine.clone());
    midi::start(engine.clone());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LINUX-8080 — Analog Rhythm Machine")
        .with_inner_size([1200.0, (if open_edit { 1214.0 } else { 940.0 } - if compact { 118.0 + if open_edit { 0.0 } else { 48.0 } } else { 0.0 }) * 0.75])
        .with_min_inner_size([800.0, 470.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/linux8080.png")) {
        viewport = viewport.with_icon(icon);
    }
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "LINUX-8080",
        options,
        Box::new(move |cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals = egui::Visuals::dark();
            cc.egui_ctx.set_style(style);
            let mut view = View::default();
            view.edit_open = open_edit;
            view.panel_view = open_panel;
            if open_list {
                view.open_list();
            }
            if open_options {
                view.open_options();
            }
            if open_help {
                view.open_help();
            }
            if open_about {
                view.open_about();
            }
            if open_trig {
                view.open_trig();
            }
            if open_sub_out {
                view.open_sub_out();
            }
            Ok(Box::new(App { engine, view, sound, screenshot, frame: 0, shot_requested: false, plugin_look }))
        }),
    )
}
