//! The panel, shared by the plug-in window and the stand-alone app.
//! Layout follows the original's main window (1600×940 units) and its edit
//! window (1600×604 units); everything is drawn, no original artwork is used.

use crate::engine::{default_cc_map, preset_kits, Engine, Kit, KITS, Pattern, Scale, Song, Step, Track, Variation, ACCENT, INSTS, PATTERNS, STEPS, SUB_OF, TEMPO_MAX, TEMPO_MIN, VARS};
use crate::export;
use crate::synth::VoiceParams;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use nih_plug_egui::egui;
use std::sync::{Arc, Mutex};

// ---------- colours sampled from the original panel ----------
const BODY: Color32 = Color32::from_rgb(45, 46, 46);
const BODY_DARK: Color32 = Color32::from_rgb(36, 37, 37);
const LINE: Color32 = Color32::from_rgb(214, 216, 216);
const GREY_BOX: Color32 = Color32::from_rgb(171, 175, 175);
const GREY_DARK: Color32 = Color32::from_rgb(150, 153, 153);
const INK: Color32 = Color32::from_rgb(234, 234, 234);
const BLACK: Color32 = Color32::from_rgb(12, 12, 12);
/// Name plates under the knobs and on the instrument dial.
const PLATE: Color32 = Color32::from_rgb(236, 230, 204);
/// Knob caps and the main accent colour.
const CAP: Color32 = Color32::from_rgb(239, 84, 53);
const WORDMARK: Color32 = Color32::from_rgb(236, 96, 40);
/// The 16 step keys, four groups.
const STEP_1: Color32 = Color32::from_rgb(240, 85, 69);
const STEP_2: Color32 = Color32::from_rgb(249, 138, 58);
const STEP_3: Color32 = Color32::from_rgb(229, 204, 79);
const STEP_4: Color32 = Color32::from_rgb(232, 222, 196);
const LED_ON: Color32 = Color32::from_rgb(255, 40, 30);
const LED_OFF: Color32 = Color32::from_rgb(70, 18, 16);
/// A–H while lit.
const VAR_LIT: Color32 = Color32::from_rgb(214, 44, 58);
const VAR_GREEN: Color32 = Color32::from_rgb(52, 207, 125);
const SUB2: Color32 = Color32::from_rgb(120, 200, 245);
const SUB3: Color32 = Color32::from_rgb(70, 200, 110);
const SUB4: Color32 = Color32::from_rgb(50, 90, 210);
const PURPLE: Color32 = Color32::from_rgb(170, 90, 230);
/// Display text.
const LCD_TEXT: Color32 = Color32::from_rgb(255, 120, 60);

const PAD_COLORS: [Color32; 4] = [STEP_1, STEP_2, STEP_3, STEP_4];
const CODES: [&str; 11] = ["BD", "SD", "LT", "MT", "HT", "RS", "CP", "CB", "CY", "OH", "CH"];
/// Edit-window row order: TOTAL ACCENT, then COWBELL … BASS DRUM.
const EDIT_ROWS: [usize; 12] = [ACCENT, 7, 8, 9, 10, 6, 5, 4, 3, 2, 1, 0];

fn long_name(k: &Kit, t: usize) -> &'static str {
    match t {
        0 => "BASS DRUM",
        1 => "SNARE DRUM",
        2 => if k.conga[0] { "LOW CONGA" } else { "LOW TOM" },
        3 => if k.conga[1] { "MID CONGA" } else { "MID TOM" },
        4 => if k.conga[2] { "HI CONGA" } else { "HI TOM" },
        5 => if k.claves { "CLAVES" } else { "RIM SHOT" },
        6 => if k.maracas { "MARACAS" } else { "HAND CLAP" },
        7 => "COW BELL",
        8 => "CYMBAL",
        9 => "OPEN HIHAT",
        10 => "CLSD HIHAT",
        _ => "TOTAL ACCENT",
    }
}

#[derive(Clone, Copy)]
enum P {
    Level,
    Tune,
    Tone,
    Decay,
    Snappy,
    Gain,
    Pan,
}

/// Control key of a knob (used by MIDI Learn), e.g. "BD.tune".
fn ctl_key(t: usize, k: P) -> String {
    let w = match k {
        P::Level => "level",
        P::Tune => "tune",
        P::Tone => "tone",
        P::Decay => "decay",
        P::Snappy => "snappy",
        P::Gain => "gain",
        P::Pan => "pan",
    };
    format!("{}.{w}", CODES[t])
}

fn param(p: &mut VoiceParams, k: P) -> &mut f32 {
    match k {
        P::Level => &mut p.level,
        P::Tune => &mut p.tune,
        P::Tone => &mut p.tone,
        P::Decay => &mut p.decay,
        P::Snappy => &mut p.snappy,
        P::Gain => &mut p.gain,
        P::Pan => &mut p.pan,
    }
}

/// Knobs under LEVEL in the main view, per instrument (as on the original panel).
fn main_knobs(t: usize) -> &'static [(P, &'static str)] {
    use P::*;
    match t {
        0 => &[(Tone, "TONE"), (Decay, "DECAY")],
        1 => &[(Tone, "TONE"), (Snappy, "SNAPPY")],
        2..=4 => &[(Tune, "TUNING")],
        8 => &[(Tone, "TONE"), (Decay, "DECAY")],
        9 => &[(Decay, "DECAY")],
        _ => &[],
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum EditMode {
    Normal,
    LastStep,
    Weak,
    Flam,
    Sub,
}

#[derive(Clone, Copy, PartialEq)]
enum Popup {
    List,
    Option,
    Help,
    About,
    SubOut,
    Trig,
}

/// Stand-alone app: the MIDI devices found (written by its MIDI thread, listed in the Option menu).
pub static MIDI_DEVICES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where the panel runs.
#[derive(Clone, Copy)]
pub enum Host {
    Standalone { sound: Option<&'static str> },
    Plugin,
}

/// Panel state that isn't saved with the music.
pub struct View {
    pub edit_open: bool,
    pub panel_view: bool,
    pub inst_select: usize,
    /// None = CURRENT (follow what plays).
    pub edit_var: Option<usize>,
    pub mode: EditMode,
    pub sub_type: u8,
    popup: Option<Popup>,
    clip_var: Option<Variation>,
    clip_track: Option<Vec<Track>>,
    rename: String,
    list_kit: bool,
    last_size_request: Option<(bool, bool)>,
    /// Running inside a DAW (MIDI Learn and sub outputs are offered).
    plugin: bool,
    /// MIDI Learn asked for this control key (sent to the engine after the frame).
    learn_req: Option<String>,
    /// Short message shown at the bottom of the window, with the time it appeared.
    msg: Option<(String, f64)>,
    bank_name: String,
    confirm: Option<&'static str>,
    /// A file chooser running in the background: (export?, its answer when it comes).
    picker: Option<(bool, Arc<Mutex<Option<Result<Option<std::path::PathBuf>, String>>>>)>,
    /// Memory Select: the slot that SAVE writes the current pattern / kit into (0-based).
    save_slot: usize,
    /// TEMPO typed in after a double-click on the display.
    tempo_text: Option<String>,
    /// Put the cursor in the tempo box once, when it opens.
    tempo_focus: bool,
    /// Times of the last TAP presses (seconds).
    taps: Vec<f64>,
}

impl View {
    /// Open the Memory Select list (patterns and kits).
    pub fn open_list(&mut self) {
        self.popup = Some(Popup::List);
    }
    /// Open the Option menu.
    pub fn open_options(&mut self) {
        self.popup = Some(Popup::Option);
    }
    /// Open the ACCENT TRIGGER panel.
    /// Open the Help window (screenshots for the checks).
    pub fn open_help(&mut self) {
        self.popup = Some(Popup::Help);
    }
    /// Open the About window (screenshots for the checks).
    pub fn open_about(&mut self) {
        self.popup = Some(Popup::About);
    }
    pub fn open_trig(&mut self) {
        self.popup = Some(Popup::Trig);
    }
    /// Open the SUB OUTPUT panel.
    pub fn open_sub_out(&mut self) {
        self.popup = Some(Popup::SubOut);
    }
    fn say(&mut self, ui: &egui::Ui, text: impl ToString) {
        self.msg = Some((text.to_string(), ui.input(|i| i.time)));
    }
}

impl Default for View {
    fn default() -> Self {
        Self {
            edit_open: false,
            panel_view: false,
            inst_select: 0,
            edit_var: Some(0),
            mode: EditMode::Normal,
            sub_type: 2,
            popup: None,
            clip_var: None,
            clip_track: None,
            rename: String::new(),
            list_kit: false,
            last_size_request: None,
            plugin: false,
            learn_req: None,
            msg: None,
            bank_name: String::new(),
            confirm: None,
            picker: None,
            save_slot: 0,
            tempo_text: None,
            tempo_focus: false,
            taps: Vec::new(),
        }
    }
}

/// Things the panel asks the engine to do.
enum Action {
    StartStop,
    Hit(usize),
    SelectPattern(usize),
    SelectVars(Vec<usize>),
}

/// Copy of the engine's live state for one frame.
struct Snap {
    playing: bool,
    play_vars: Vec<usize>,
    queued_vars: Option<Vec<usize>>,
    queued_pattern: Option<usize>,
    now: [(usize, Option<usize>); 12],
    lights: [f32; INSTS],
    meter: f32,
    meter_lr: [f32; 2],
    host_tempo: Option<f32>,
    learn: Option<String>,
}

/// Maps original panel units to screen points.
#[derive(Clone)]
struct Pane {
    o: Pos2,
    s: f32,
    painter: egui::Painter,
    /// -1 when "Flip Scroll Direction" is on.
    flip: f32,
}

impl Pane {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.o + Vec2::new(x, y) * self.s
    }
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.p(x, y), Vec2::new(w, h) * self.s)
    }
    fn text(&self, x: f32, y: f32, align: Align2, t: impl ToString, size: f32, c: Color32) {
        self.painter.text(self.p(x, y), align, t.to_string(), FontId::proportional(size * self.s), c);
    }
    fn fill(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color32) {
        self.painter.rect_filled(self.r(x, y, w, h), r * self.s, c);
    }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color32) {
        self.painter.line_segment([self.p(a.0, a.1), self.p(b.0, b.1)], Stroke::new(w * self.s, c));
    }
    fn screw(&self, x: f32, y: f32) {
        let c = self.p(x, y);
        self.painter.circle_filled(c + Vec2::new(0.0, 1.0) * self.s, 8.5 * self.s, Color32::from_black_alpha(70));
        self.painter.circle_filled(c, 8.0 * self.s, Color32::from_rgb(20, 20, 20));
        self.painter.circle_filled(c, 6.0 * self.s, Color32::from_rgb(112, 114, 114));
        self.painter.circle_filled(c - Vec2::splat(1.5) * self.s, 3.5 * self.s, white(28));
        self.line((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.5, Color32::from_rgb(30, 30, 30));
        self.line((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.5, Color32::from_rgb(30, 30, 30));
    }
    /// A soft shadow under a rounded rectangle (screen rect).
    fn shadow(&self, rect: Rect, r: f32, depth: f32) {
        let s = self.s;
        for i in 0..4 {
            let k = i as f32;
            let grow = (1.0 + k * 1.2) * depth * 0.5 * s;
            let rr = rect.translate(Vec2::new(0.0, depth * 0.6 * s)).expand(grow);
            self.painter.rect_filled(rr, r * s + grow, Color32::from_black_alpha((34.0 / (1.0 + k)) as u8));
        }
    }
    /// Light from above on a rounded face: a bright top edge fading down, a little shade at the foot.
    fn sheen(&self, rect: Rect, r: f32, strength: f32) {
        let s = self.s;
        let inner = rect.shrink2(Vec2::new(r * s * 0.6, 0.0));
        let top = Rect::from_min_max(Pos2::new(inner.min.x, rect.min.y + 1.0 * s), Pos2::new(inner.max.x, rect.min.y + rect.height() * 0.5));
        self.gradient(top, white((16.0 * strength) as u8), Color32::TRANSPARENT);
        self.painter.line_segment(
            [Pos2::new(rect.min.x + r * s, rect.min.y + 0.8 * s), Pos2::new(rect.max.x - r * s, rect.min.y + 0.8 * s)],
            Stroke::new(1.0 * s, white((36.0 * strength) as u8)),
        );
        let bottom = Rect::from_min_max(Pos2::new(inner.min.x, rect.max.y - rect.height() * 0.3), Pos2::new(inner.max.x, rect.max.y - 1.0 * s));
        self.gradient(bottom, Color32::TRANSPARENT, Color32::from_black_alpha((30.0 * strength) as u8));
    }
    /// A vertical gradient over a rectangle (screen rect, square corners).
    fn gradient(&self, rect: Rect, top: Color32, bottom: Color32) {
        let mut m = egui::Mesh::default();
        m.colored_vertex(rect.left_top(), top);
        m.colored_vertex(rect.right_top(), top);
        m.colored_vertex(rect.right_bottom(), bottom);
        m.colored_vertex(rect.left_bottom(), bottom);
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        self.painter.add(egui::Shape::mesh(m));
    }
    /// A round lamp that glows by `glow` (0..1), with a halo when lit.
    fn led(&self, c: Pos2, r: f32, glow: f32, on: Color32, off: Color32) {
        let s = self.s;
        let g = glow.clamp(0.0, 1.0);
        if g > 0.01 {
            for i in 0..4 {
                let k = i as f32;
                self.painter.circle_filled(c, r * s * (1.5 + k * 0.7), on.gamma_multiply(0.16 * g / (1.0 + k)));
            }
        }
        self.painter.circle_filled(c, r * s, mix(off, on, g));
        self.painter.circle_filled(c - Vec2::new(0.3, 0.35) * r * s, r * s * 0.42, white((30.0 + 110.0 * g) as u8));
    }
    /// An LCD window: recessed glass with an inner shadow and a faint reflection.
    fn lcd(&self, x: f32, y: f32, w: f32, h: f32) {
        let rect = self.r(x, y, w, h);
        let s = self.s;
        self.painter.rect_filled(rect.expand(1.5 * s), 5.0 * s, Color32::from_rgb(70, 72, 72));
        self.painter.rect_filled(rect, 4.0 * s, Color32::from_rgb(8, 8, 8));
        self.gradient(Rect::from_min_size(rect.min + Vec2::new(4.0, 1.0) * s, Vec2::new(rect.width() - 8.0 * s, 5.0 * s)), Color32::from_black_alpha(160), Color32::TRANSPARENT);
        let glass = Rect::from_min_size(rect.min + Vec2::new(3.0, 3.0) * s, Vec2::new(rect.width() - 6.0 * s, rect.height() * 0.38));
        self.painter.rect_filled(glass, 3.0 * s, white(5));
    }
    /// LCD text with a soft glow around the characters.
    fn lcd_text(&self, x: f32, y: f32, t: impl ToString, size: f32, c: Color32) {
        let t = t.to_string();
        let f = FontId::proportional(size * self.s);
        for d in [Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0)] {
            self.painter.text(self.p(x, y) + d * 1.2 * self.s, Align2::LEFT_CENTER, &t, f.clone(), c.gamma_multiply(0.12));
        }
        self.painter.text(self.p(x, y), Align2::LEFT_CENTER, t, f, c);
    }
}

/// Blend two colours: `t` = 0 gives `a`, 1 gives `b`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// White at `a`/255 opacity, blended as it looks on screen.
fn white(a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(a, a, a, a)
}

/// How long hover and light changes take to fade, in seconds.
const FADE: f32 = 0.12;

/// A black hardware button; `lit` gives it a coloured face.
fn hw_button(ui: &mut egui::Ui, pn: &Pane, id: impl std::hash::Hash, x: f32, y: f32, w: f32, h: f32, lit: Option<Color32>, label: &str) -> egui::Response {
    let rect = pn.r(x, y, w, h);
    let uid = ui.id().with(id);
    let resp = ui.interact(rect, uid, Sense::click());
    let ctx = ui.ctx();
    let hover = ctx.animate_bool_with_time(uid.with("hover"), resp.hovered(), FADE);
    let press = ctx.animate_bool_with_time(uid.with("press"), resp.is_pointer_button_down_on(), 0.05);
    // a lit colour fades in and out instead of snapping
    let glow = ctx.animate_bool_with_time(uid.with("lit"), lit.is_some(), 0.08);
    let lit_c = ctx.data_mut(|d| {
        let slot = d.get_temp_mut_or(uid.with("litc"), Color32::from_rgb(22, 22, 22));
        if let Some(c) = lit {
            *slot = c;
        }
        *slot
    });
    pn.shadow(rect, 3.0, 3.0 * (1.0 - press));
    pn.painter.rect_filled(rect.expand(2.0 * pn.s), 4.0 * pn.s, Color32::from_rgb(8, 8, 8));
    let dark = mix(Color32::from_rgb(24, 24, 25), Color32::from_rgb(44, 44, 46), hover);
    let face = mix(dark, lit_c, glow);
    let face = mix(face, Color32::BLACK, press * 0.25);
    let fr = rect.translate(Vec2::new(0.0, press * 1.2 * pn.s));
    pn.painter.rect_filled(fr, 3.0 * pn.s, face);
    pn.sheen(fr, 3.0, 1.0 - press * 0.6);
    if glow > 0.0 {
        pn.painter.rect_stroke(rect.expand(2.0 * pn.s), 4.0 * pn.s, Stroke::new(1.5 * pn.s, lit_c.gamma_multiply(0.35 * glow)), StrokeKind::Outside);
    }
    if !label.is_empty() {
        let c = mix(INK, BLACK, glow);
        pn.painter.text(fr.center(), Align2::CENTER_CENTER, label, FontId::proportional(15.0 * pn.s), c);
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Turnable knob: drag up/down or scroll; double-click resets.
fn knob(ui: &mut egui::Ui, pn: &Pane, id: impl std::hash::Hash, cx: f32, cy: f32, r: f32, cap: Color32, value: &mut f32, default: f32, tip: &str) -> egui::Response {
    let c = pn.p(cx, cy);
    let rad = r * pn.s;
    let rect = Rect::from_center_size(c, Vec2::splat(rad * 2.6));
    let base = ui.id().with(id);
    let resp = ui.interact(rect, base, Sense::click_and_drag());
    if resp.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        *value -= resp.drag_delta().y * if fine { 0.001 } else { 0.005 };
    }
    if resp.hovered() {
        let sc = ui.input(|i| i.smooth_scroll_delta.y);
        if sc != 0.0 {
            *value += sc * 0.002 * pn.flip;
        }
    }
    if resp.double_clicked() {
        *value = default;
    }
    *value = value.clamp(0.0, 1.0);
    let ctx = ui.ctx();
    let uid = base.with("anim");
    let hover = ctx.animate_bool_with_time(uid.with("hover"), resp.hovered() || resp.dragged(), FADE);
    // the pointer glides to a new value (preset or kit change) instead of jumping
    let shown = if resp.dragged() { ctx.animate_value_with_time(uid, *value, 0.0) } else { ctx.animate_value_with_time(uid, *value, 0.09) };
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    for i in 0..=10 {
        let a = start + sweep * i as f32 / 10.0;
        let d = Vec2::angled(a);
        let passed = (shown * 10.0 - i as f32 + 0.5).clamp(0.0, 1.0);
        let tick = mix(INK.gamma_multiply(0.75), INK, passed.max(hover * 0.5));
        pn.painter.line_segment([c + d * (rad * 1.12), c + d * (rad * 1.32)], Stroke::new(1.6 * pn.s, tick));
    }
    // shadow cast on the panel
    for (k, a) in [(1.10, 60u8), (1.20, 30), (1.32, 14)] {
        pn.painter.circle_filled(c + Vec2::new(0.0, rad * 0.10), rad * k, Color32::from_black_alpha(a));
    }
    pn.painter.circle_filled(c, rad, Color32::from_rgb(10, 10, 10));
    // knurled skirt
    for i in 0..24 {
        let d = Vec2::angled(i as f32 / 24.0 * std::f32::consts::TAU);
        let lightness = 38.0 + 22.0 * (-d.y).max(0.0);
        pn.painter.line_segment([c + d * (rad * 0.78), c + d * (rad * 0.98)], Stroke::new(1.0 * pn.s, Color32::from_gray(lightness as u8)));
    }
    pn.painter.circle_stroke(c, rad, Stroke::new(1.0 * pn.s, white((10.0 + 26.0 * hover) as u8)));
    let cap_c = mix(cap, cap.linear_multiply(1.12), hover);
    pn.painter.circle_filled(c + Vec2::new(0.0, rad * 0.05), rad * 0.64, Color32::from_black_alpha(90));
    pn.painter.circle_filled(c, rad * 0.62, cap_c);
    // light from above on the cap
    // a soft highlight, built from many faint rings so it has no visible steps
    for i in 0..12 {
        let k = 0.52 - i as f32 * 0.036;
        pn.painter.circle_filled(c - Vec2::new(rad * 0.10, rad * 0.16), rad * k, white(3));
    }
    pn.painter.circle_stroke(c, rad * 0.62, Stroke::new(0.8 * pn.s, Color32::from_black_alpha(70)));
    let d = Vec2::angled(start + sweep * shown);
    let (a, b) = (c + d * (rad * 0.15), c + d * (rad * 0.6));
    let w = 2.6 * pn.s;
    pn.painter.line_segment([a, b], Stroke::new(w, BLACK));
    pn.painter.circle_filled(a, w * 0.5, BLACK);
    pn.painter.circle_filled(b, w * 0.5, BLACK);
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(if resp.dragged() { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::Grab });
    }
    if resp.hovered() || resp.dragged() {
        resp.clone().on_hover_text(format!("{tip}: {}", readout(tip, *value)));
    }
    resp
}

/// Knob value as the original shows it: GAIN −128…127 (0 in the middle), PAN L128…0…127R,
/// the other knobs 0…100.
fn readout(tip: &str, v: f32) -> String {
    let idx = (v.clamp(0.0, 1.0) * 255.0).round() as i32;
    match tip {
        "GAIN" => format!("{}", idx - 128),
        "PAN" => match idx {
            i if i < 128 => format!("L{}", 128 - i),
            128 => "0".to_string(),
            i => format!("{}R", i - 128),
        },
        _ => format!("{:.0}", v * 100.0),
    }
}

/// Where an instrument plays from: the main mix or its own sub output (manual p.8).
fn out_label(song: &Song, t: usize) -> String {
    if song.options.sub(t) { format!("SUB {}", SUB_OF[t] + 1) } else { "MIX".to_string() }
}

fn set_sub(song: &mut Song, t: usize, on: bool) {
    if song.options.sub_out.len() < INSTS {
        song.options.sub_out.resize(INSTS, false);
    }
    song.options.sub_out[t] = on;
}

/// Right-click menu for an instrument's output (plug-in only).
fn output_menu(resp: &egui::Response, song: &mut Song, view: &View, t: usize) {
    if !view.plugin || t >= INSTS {
        return;
    }
    resp.context_menu(|ui| {
        ui.label(format!("{} output", long_name(&song.kit, t)));
        let mut sub = song.options.sub(t);
        if ui.radio_value(&mut sub, false, "Main mix").clicked() || ui.radio_value(&mut sub, true, format!("Own output: Sub {}", SUB_OF[t] + 1)).clicked() {
            set_sub(song, t, sub);
            ui.close_menu();
        }
        ui.separator();
        if ui.button("All instruments to their own outputs").clicked() {
            song.options.sub_out = vec![true; INSTS];
            ui.close_menu();
        }
        if ui.button("All instruments to the main mix").clicked() {
            song.options.sub_out = vec![false; INSTS];
            ui.close_menu();
        }
    });
}

/// Right-click menu of a knob: MIDI Learn (manual p.11). Only inside a DAW.
fn midi_menu(ui: &egui::Ui, pn: &Pane, resp: &egui::Response, key: &str, song: &mut Song, snap: &Snap, view: &mut View) {
    if !view.plugin {
        return;
    }
    let waiting = snap.learn.as_deref() == Some(key) || view.learn_req.as_deref() == Some(key);
    if waiting {
        let blink = (ui.input(|i| i.time) * 4.0) as i64 % 2 == 0;
        if blink {
            pn.painter.circle_stroke(resp.rect.center(), resp.rect.width() * 0.45, Stroke::new(3.0 * pn.s, VAR_GREEN));
        }
    }
    let cur = song.cc_map.iter().find(|l| l.ctl == key).map(|l| l.cc);
    resp.context_menu(|ui| {
        ui.label(match cur {
            Some(c) => format!("MIDI CC {c}"),
            None => "No MIDI CC".to_string(),
        });
        if ui.button("Learn MIDI CC").on_hover_text("Then move a knob on your MIDI controller").clicked() {
            view.learn_req = Some(key.to_string());
            ui.close_menu();
        }
        if ui.add_enabled(cur.is_some(), egui::Button::new("Forget MIDI CC")).clicked() {
            song.cc_map.retain(|l| l.ctl != key);
            ui.close_menu();
        }
    });
}

/// Main entry: draw the whole panel and apply the person's changes to the engine.
pub fn draw(ctx: &egui::Context, engine: &Arc<Mutex<Engine>>, view: &mut View, host: Host) {
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BODY_DARK)).show(ctx, |ui| draw_in(ui, engine, view, host));
}

/// Draw the panel inside `ui` (fills its whole area).
pub fn draw_in(ui: &mut egui::Ui, engine: &Arc<Mutex<Engine>>, view: &mut View, host: Host) {
    let ctx = &ui.ctx().clone();
    ctx.request_repaint_after(std::time::Duration::from_millis(16));

    let (mut song, snap) = {
        let e = engine.lock().unwrap();
        (
            e.song.clone(),
            Snap {
                playing: e.playing,
                play_vars: e.play_vars.clone(),
                queued_vars: e.queued_vars().cloned(),
                queued_pattern: e.queued_pattern,
                now: e.now,
                lights: e.lights,
                meter: e.meter,
                meter_lr: e.meter_lr,
                host_tempo: e.host_tempo,
                learn: e.learn.clone(),
            },
        )
    };
    let before = song.clone();
    let mut actions: Vec<Action> = Vec::new();
    view.plugin = matches!(host, Host::Plugin);

    // Keyboard: space = START/STOP (not while typing a name).
    if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
        actions.push(Action::StartStop);
    }

    // Layout Compact (manual p.12): the band with the name plate at the top and the margin under
    // the pads are left out; knobs and buttons keep their size.
    let compact = song.options.compact;
    let top_cut = if compact { 118.0 } else { 0.0 };
    let bottom_cut = if compact && !view.edit_open { 48.0 } else { 0.0 };
    let units_h = if view.edit_open { 1214.0 } else { 940.0 } - top_cut - bottom_cut;

    if let Host::Standalone { .. } = host {
        let key = (view.edit_open, compact);
        if view.last_size_request != Some(key) {
            if view.last_size_request.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1200.0, units_h * 0.75)));
            }
            view.last_size_request = Some(key);
        }
    }

    {
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0.0, BODY_DARK);
        let s = (full.width() / 1600.0).min(full.height() / units_h);
        let shown = Pos2::new(full.center().x - 800.0 * s, full.top() + ((full.height() - units_h * s) / 2.0).max(0.0));
        let clip = Rect::from_min_size(shown, Vec2::new(1600.0, units_h) * s);
        let painter = ui.painter().with_clip_rect(clip);
        let o = shown - Vec2::new(0.0, top_cut * s);
        let flip = if song.options.flip_scroll { -1.0 } else { 1.0 };
        let pn = Pane { o, s, painter, flip };
        pn.fill(0.0, top_cut, 1600.0, units_h, 6.0, BODY);
        let body = pn.r(0.0, top_cut, 1600.0, units_h);
        let mid = Pos2::new(body.max.x, body.min.y + body.height() * 0.5);
        pn.gradient(Rect::from_min_max(body.min, mid), white(9), Color32::TRANSPARENT);
        pn.gradient(Rect::from_min_max(Pos2::new(body.min.x, mid.y), body.max), Color32::TRANSPARENT, Color32::from_black_alpha(30));

        top_section(ui, &pn, &mut song, &snap, view, host, &mut actions);
        if view.edit_open {
            let pe = Pane { o: pn.p(0.0, 610.0), s, painter: pn.painter.clone(), flip };
            edit_section(ui, &pe, &mut song, &snap, view, &mut actions);
        } else {
            bottom_section(ui, &pn, &mut song, &snap, view, &mut actions);
        }
    }

    popups(ctx, &mut song, &snap, view, host, &mut actions);
    picker_result(ctx, &mut song, view);

    // short message (exports, banks)
    if let Some((text, t0)) = view.msg.clone() {
        if ctx.input(|i| i.time) - t0 < 6.0 {
            egui::Area::new(egui::Id::new("linux808-msg")).anchor(Align2::CENTER_BOTTOM, [0.0, -12.0]).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(text));
            });
        } else {
            view.msg = None;
        }
    }

    // ---- write back ----
    let mut e = engine.lock().unwrap();
    if song != before {
        if song.pattern == before.pattern {
            song.pattern = e.song.pattern; // the engine may have moved on at a measure start
        }
        if song.cc_map == before.cc_map {
            song.cc_map = e.song.cc_map.clone(); // MIDI Learn may have linked a CC meanwhile
        }
        e.song = song;
    }
    if let Some(k) = view.learn_req.take() {
        e.learn = Some(k);
    }
    for a in actions {
        match a {
            Action::StartStop => {
                if e.playing {
                    e.stop()
                } else {
                    e.start()
                }
            }
            Action::Hit(i) => e.hit(i, 1.0),
            Action::SelectPattern(i) => e.select_pattern(i),
            Action::SelectVars(v) => e.select_vars(v, false),
        }
    }
}

fn top_section(ui: &mut egui::Ui, pn: &Pane, song: &mut Song, snap: &Snap, view: &mut View, host: Host, actions: &mut Vec<Action>) {
    // frame, screws and rules
    pn.fill(0.0, 0.0, 1600.0, 8.0, 0.0, Color32::from_rgb(90, 92, 92));
    for (x, y) in [(48.0, 35.0), (292.0, 35.0), (775.0, 35.0), (1390.0, 35.0), (1550.0, 35.0), (48.0, 322.0), (780.0, 520.0), (1325.0, 520.0)] {
        pn.screw(x, y);
    }
    for (a, b, w) in [((46.0, 130.0), (1552.0, 130.0), 3.0), ((46.0, 612.0), (1552.0, 612.0), 3.0)] {
        pn.line((a.0, a.1 + 1.5), (b.0, b.1 + 1.5), w, Color32::from_black_alpha(60));
        pn.line(a, b, w, LINE);
    }
    pn.line((458.0, 137.0), (458.0, 605.0), 2.0, LINE);
    // own wordmark (top right)
    pn.text(1370.0, 98.0, Align2::RIGHT_CENTER, "LINUX-8080", 52.0, WORDMARK);

    // ---- display box: LIST / PATTERN / KIT ----
    pn.shadow(pn.r(46.0, 141.0, 404.0, 147.0), 6.0, 3.0);
    pn.fill(46.0, 141.0, 404.0, 147.0, 6.0, GREY_BOX);
    pn.sheen(pn.r(46.0, 141.0, 404.0, 147.0), 6.0, 0.6);
    let list_btn = hw_button(ui, pn, "list", 57.0, 146.0, 55.0, 20.0, None, "").on_hover_text("Memory list: patterns and kits");
    let list_lbl = ui.interact(pn.r(52.0, 167.0, 66.0, 20.0), ui.id().with("listlbl"), Sense::click());
    pn.text(85.0, 177.0, Align2::CENTER_CENTER, "LIST", 16.0, BLACK);
    if list_btn.clicked() || list_lbl.clicked() {
        view.popup = Some(Popup::List);
        view.rename.clear();
    }
    let lcd = Color32::from_rgb(8, 8, 8);
    let lcd_text = LCD_TEXT;
    let _ = lcd;
    pn.lcd(128.0, 145.0, 249.0, 40.0);
    // TEMPO (BPM): ◀ ▶ (Shift: 0.1), drag or scroll the display, double-click to type, TAP.
    // Inside a DAW with "Position Lock to DAW" on, the DAW's tempo rules and is shown instead.
    let follows_daw = matches!(host, Host::Plugin) && song.daw_lock;
    if let Some(k) = &snap.learn {
        pn.lcd_text(140.0, 165.0, format!("MIDI LEARN  {k}"), 17.0, lcd_text);
    } else if follows_daw {
        let t = snap.host_tempo.map(|t| format!("DAW  {t:.1} BPM")).unwrap_or_else(|| "DAW SYNC".into());
        pn.lcd_text(140.0, 165.0, t, 17.0, lcd_text);
    }
    let r = pn.r(128.0, 145.0, 249.0, 40.0);
    let resp = ui.interact(r, ui.id().with("tempo"), Sense::click_and_drag());
    let mut nudge = |song: &mut Song, view: &mut View, ui: &egui::Ui, d: f32| {
        if follows_daw {
            view.say(ui, "The DAW sets the tempo. To use your own: OPTION → untick Position Lock to DAW");
        } else {
            song.tempo = ((song.tempo + d) * 10.0).round() / 10.0;
        }
    };
    if follows_daw {
        resp.on_hover_text("Tempo comes from the DAW (OPTION → Position Lock to DAW)");
    } else {
        let resp = resp.on_hover_text("TEMPO: drag up/down or scroll · double-click to type · ◀ ▶ (Shift: 0.1) · TAP");
        if resp.dragged() {
            song.tempo -= resp.drag_delta().y * 0.25;
        }
        if resp.hovered() {
            song.tempo += ui.input(|i| i.smooth_scroll_delta.y) * 0.05 * pn.flip;
        }
        if resp.double_clicked() && view.tempo_text.is_none() {
            view.tempo_text = Some(format!("{:.1}", song.tempo));
            view.tempo_focus = true;
        }
        if view.tempo_text.is_some() {
            // typed BPM: Enter or ✓ keeps it, Esc or ✕ cancels, clicking anywhere else keeps it too
            let edit_rect = pn.r(150.0, 150.0, 120.0, 30.0);
            let ok_rect = pn.r(276.0, 150.0, 30.0, 30.0);
            let cancel_rect = pn.r(310.0, 150.0, 30.0, 30.0);
            let text = view.tempo_text.as_mut().unwrap();
            let edit = egui::TextEdit::singleline(text).font(FontId::monospace(16.0 * pn.s)).desired_width(110.0 * pn.s).hint_text("BPM");
            let er = ui.put(edit_rect, edit);
            if view.tempo_focus {
                er.request_focus();
                view.tempo_focus = false;
            }
            let ok = ui.put(ok_rect, egui::Button::new("✓")).on_hover_text("Use this tempo (Enter)").clicked();
            let cancel = ui.put(cancel_rect, egui::Button::new("✕")).on_hover_text("Cancel (Esc)").clicked();
            let (enter, esc, pressed_at) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }));
            let clicked_away = pressed_at.is_some_and(|p| !edit_rect.contains(p) && !ok_rect.contains(p) && !cancel_rect.contains(p));
            if cancel || esc {
                view.tempo_text = None;
            } else if ok || enter || clicked_away || er.lost_focus() {
                let text = view.tempo_text.take().unwrap_or_default();
                match text.trim().replace(',', ".").parse::<f32>() {
                    Ok(v) if v.is_finite() => {
                        let v = v.clamp(TEMPO_MIN, TEMPO_MAX);
                        song.tempo = (v * 10.0).round() / 10.0;
                        view.say(ui, format!("Tempo {:.1} BPM", song.tempo));
                    }
                    _ => view.say(ui, format!("\"{}\" isn't a tempo: type a number from {TEMPO_MIN} to {TEMPO_MAX}", text.trim())),
                }
            }
        } else {
            pn.lcd_text(140.0, 165.0, format!("TEMPO  {:.1} BPM", song.tempo), 17.0, lcd_text);
        }
    }
    let fine = ui.input(|i| i.modifiers.shift);
    let step = if fine { 0.1 } else { 1.0 };
    if hw_button(ui, pn, "tprev", 389.0, 146.0, 25.0, 18.0, None, "◀").on_hover_text("Slower (Shift: 0.1 BPM)").clicked() {
        nudge(song, view, ui, -step);
    }
    if hw_button(ui, pn, "tnext", 418.0, 146.0, 25.0, 18.0, None, "▶").on_hover_text("Faster (Shift: 0.1 BPM)").clicked() {
        nudge(song, view, ui, step);
    }
    if hw_button(ui, pn, "tap", 389.0, 166.0, 54.0, 17.0, None, "TAP").on_hover_text("Tap the beat a few times to set the tempo").clicked() {
        let now = ui.input(|i| i.time);
        if view.taps.last().is_some_and(|&t| now - t > 2.0) {
            view.taps.clear();
        }
        view.taps.push(now);
        if view.taps.len() > 5 {
            view.taps.remove(0);
        }
        if view.taps.len() >= 2 {
            let span = view.taps[view.taps.len() - 1] - view.taps[0];
            let bpm = 60.0 * (view.taps.len() - 1) as f64 / span;
            nudge(song, view, ui, (bpm as f32 - song.tempo) * if follows_daw { 0.0 } else { 1.0 });
        }
    }
    song.tempo = song.tempo.clamp(TEMPO_MIN, TEMPO_MAX);
    // level meter
    // L (upper) and R (lower) bars, as in the original's display
    for (side, y) in [(0usize, 187.0), (1, 190.5)] {
        let v = snap.meter_lr[side];
        pn.fill(100.0, y, 343.0, 3.0, 1.5, Color32::from_rgb(90, 90, 90));
        let m = (v.max(1e-4).log10() * 20.0 + 48.0).clamp(0.0, 48.0) / 48.0;
        // rises at once, falls back gently
        let id = ui.id().with(("meter", side));
        let held = ui.ctx().data_mut(|d| {
            let h = d.get_temp_mut_or(id, 0.0f32);
            *h = if m > *h { m } else { *h + (m - *h) * 0.12 };
            *h
        });
        pn.fill(100.0, y, 343.0 * held, 3.0, 1.5, if v > 0.95 { LED_ON } else { Color32::from_rgb(180, 60, 50) });
    }

    pn.text(86.0, 219.0, Align2::CENTER_CENTER, "PATTERN", 16.0, BLACK);
    pn.lcd(128.0, 199.0, 249.0, 40.0);
    let pi = snap.queued_pattern.unwrap_or(song.pattern);
    let blink = (ui.input(|i| i.time) * 4.0) as i64 % 2 == 0;
    if snap.queued_pattern.is_none() || blink {
        pn.lcd_text(140.0, 219.0, format!("{:02} {}", pi + 1, song.patterns[pi].name), 17.0, lcd_text);
    }
    let pd = ui.interact(pn.r(46.0, 199.0, 331.0, 40.0), ui.id().with("pdisp"), Sense::click()).on_hover_text("Click to open the pattern list");
    if pd.clicked() {
        view.popup = Some(Popup::List);
        view.list_kit = false;
        view.rename.clear();
    }
    if hw_button(ui, pn, "pprev", 389.0, 200.0, 25.0, 18.0, None, "◀").clicked() {
        actions.push(Action::SelectPattern((pi + PATTERNS - 1) % PATTERNS));
    }
    if hw_button(ui, pn, "pnext", 418.0, 200.0, 25.0, 18.0, None, "▶").clicked() {
        actions.push(Action::SelectPattern((pi + 1) % PATTERNS));
    }
    pn.text(86.0, 263.0, Align2::CENTER_CENTER, "KIT", 16.0, BLACK);
    pn.lcd(128.0, 244.0, 249.0, 40.0);
    pn.lcd_text(140.0, 264.0, format!("{:02} {}", song.kit_index + 1, song.kit.name), 17.0, lcd_text);
    let kd = ui.interact(pn.r(46.0, 244.0, 331.0, 40.0), ui.id().with("kdisp"), Sense::click()).on_hover_text("Click to open the kit list");
    if kd.clicked() {
        view.popup = Some(Popup::List);
        view.list_kit = true;
        view.rename.clear();
    }
    if hw_button(ui, pn, "kprev", 389.0, 250.0, 25.0, 18.0, None, "◀").clicked() {
        song.select_kit((song.kit_index + KITS - 1) % KITS);
    }
    if hw_button(ui, pn, "knext", 418.0, 250.0, 25.0, 18.0, None, "▶").clicked() {
        song.select_kit((song.kit_index + 1) % KITS);
    }

    // ---- VOLUME ----
    pn.text(153.0, 387.0, Align2::CENTER_CENTER, "VOLUME", 17.0, INK);
    for i in 0..=10 {
        let a = std::f32::consts::PI * 0.75 + std::f32::consts::PI * 1.5 * i as f32 / 10.0;
        let d = Vec2::angled(a);
        pn.painter.text(pn.p(153.0, 493.0) + d * 88.0 * pn.s, Align2::CENTER_CENTER, i.to_string(), FontId::proportional(12.0 * pn.s), INK);
    }
    pn.painter.circle_filled(pn.p(153.0, 495.0), 82.0 * pn.s, Color32::from_black_alpha(60));
    pn.painter.circle_filled(pn.p(153.0, 493.0), 80.0 * pn.s, Color32::from_rgb(160, 162, 162));
    pn.painter.circle_stroke(pn.p(153.0, 493.0), 79.0 * pn.s, Stroke::new(1.5 * pn.s, white(50)));
    pn.painter.circle_filled(pn.p(153.0, 493.0), 74.0 * pn.s, Color32::from_rgb(28, 28, 28));
    let mut vol = song.volume;
    let r = knob(ui, pn, "vol", 153.0, 493.0, 64.0, Color32::from_rgb(38, 38, 38), &mut vol, 0.7, "Volume");
    song.volume = vol;
    midi_menu(ui, pn, &r, "volume", song, snap, view);

    // ---- INSTRUMENT SELECT (11 positions) ----
    pn.text(336.0, 314.0, Align2::CENTER_CENTER, "INSTRUMENT SELECT", 16.0, INK);
    let ic = pn.p(336.0, 395.0);
    for t in 0..INSTS {
        let a = std::f32::consts::PI * (0.5 + 0.12) + t as f32 / 10.0 * std::f32::consts::PI * 1.76;
        let d = Vec2::angled(a);
        let lp = ic + d * 64.0 * pn.s;
        let r = Rect::from_center_size(lp, Vec2::new(30.0, 15.0) * pn.s);
        let resp = ui.interact(r, ui.id().with(("isel", t)), Sense::click());
        let on = ui.ctx().animate_bool_with_time(ui.id().with(("isel-on", t)), view.inst_select == t, FADE);
        let hv = ui.ctx().animate_bool_with_time(ui.id().with(("isel-hv", t)), resp.hovered(), FADE);
        pn.painter.rect_filled(r.translate(Vec2::new(0.0, 1.0 * pn.s)), 3.0 * pn.s, Color32::from_black_alpha(70));
        pn.painter.rect_filled(r, 3.0 * pn.s, mix(mix(PLATE, Color32::WHITE, hv * 0.3), CAP, on));
        pn.painter.text(r.center(), Align2::CENTER_CENTER, CODES[t], FontId::proportional(11.0 * pn.s), BLACK);
        pn.painter.text(ic + d * 43.0 * pn.s, Align2::CENTER_CENTER, (t + 1).to_string(), FontId::proportional(10.0 * pn.s), CAP);
        if resp.clicked() {
            view.inst_select = t;
        }
    }
    let mut isel = view.inst_select as f32 / 10.0;
    let r = 30.0 * pn.s;
    let resp = ui.interact(Rect::from_center_size(ic, Vec2::splat(r * 2.0)), ui.id().with("iselknob"), Sense::click_and_drag());
    if resp.dragged() {
        isel = (isel - resp.drag_delta().y * 0.01).clamp(0.0, 1.0);
        view.inst_select = (isel * 10.0).round() as usize;
    }
    pn.painter.circle_filled(ic, r, Color32::from_rgb(30, 30, 30));
    for i in 0..18 {
        let d = Vec2::angled(i as f32 / 18.0 * std::f32::consts::TAU);
        pn.painter.circle_filled(ic + d * r * 0.7, 2.0 * pn.s, Color32::from_rgb(55, 55, 55));
    }
    let shown = ui.ctx().animate_value_with_time(ui.id().with("isel-anim"), view.inst_select as f32, 0.12);
    let a = std::f32::consts::PI * (0.5 + 0.12) + shown / 10.0 * std::f32::consts::PI * 1.76;
    pn.painter.circle_stroke(ic, r, Stroke::new(1.0 * pn.s, white(24)));
    pn.painter.line_segment([ic + Vec2::angled(a) * r * 0.5, ic + Vec2::angled(a) * r * 1.05], Stroke::new(3.0 * pn.s, INK));

    // ---- SHUFFLE ----
    pn.text(336.0, 492.0, Align2::CENTER_CENTER, "SHUFFLE", 17.0, INK);
    let mut sh = song.shuffle;
    let r = knob(ui, pn, "shuffle", 336.0, 538.0, 24.0, Color32::from_rgb(40, 40, 40), &mut sh, 0.0, "Shuffle");
    song.shuffle = sh;
    midi_menu(ui, pn, &r, "shuffle", song, snap, view);

    // ---- instrument columns ----
    for col in 0..12 {
        let x0 = 458.0 + col as f32 * 91.0;
        let cx = x0 + 46.0;
        if col > 0 {
            pn.line((x0, 137.0), (x0, 500.0), 2.0, LINE);
        }
        let t = if col == 0 { ACCENT } else { col - 1 };
        if t == ACCENT {
            pn.text(cx, 148.0, Align2::CENTER_CENTER, "LEVEL", 16.0, INK);
            let mut a = song.kit.accent;
            let r = knob(ui, pn, "acc", cx, 190.0, 26.0, CAP, &mut a, 0.5, "Accent");
            song.kit.accent = a;
            midi_menu(ui, pn, &r, "accent", song, snap, view);
        } else {
            let rows: Vec<(P, &str)> = if view.panel_view {
                vec![(P::Gain, "GAIN"), (P::Pan, "PAN"), (P::Tune, "TUNE")]
            } else {
                let mut v = vec![(P::Level, "LEVEL")];
                v.extend_from_slice(main_knobs(t));
                v
            };
            for (i, (k, label)) in rows.iter().enumerate() {
                let y = 148.0 + i as f32 * 104.0;
                pn.text(cx, y, Align2::CENTER_CENTER, *label, 16.0, INK);
                let mut v = *param(&mut song.kit.params[t], *k);
                let def = match k {
                    P::Level => 0.75,
                    _ => 0.5,
                };
                let cap = if i == 0 { CAP } else { INK };
                let r = knob(ui, pn, ("k", t, i, view.panel_view), cx, y + 42.0, if i == 0 { 26.0 } else { 24.0 }, cap, &mut v, def, label);
                *param(&mut song.kit.params[t], *k) = v;
                midi_menu(ui, pn, &r, &ctl_key(t, *k), song, snap, view);
            }
            // light that flashes when the instrument sounds
            let lv = snap.lights[t];
            pn.led(pn.p(x0 + 10.0, 142.0), 3.5, ((lv - 0.05) / 0.4).clamp(0.0, 1.0), LED_ON, LED_OFF);
            // alternative-sound switches
            let alt: Option<(&str, bool)> = match t {
                2 => Some(("LOWCONGA", song.kit.conga[0])),
                3 => Some(("MIDCONGA", song.kit.conga[1])),
                4 => Some(("HICONGA", song.kit.conga[2])),
                5 => Some(("CLAVES", song.kit.claves)),
                6 => Some(("MARACAS", song.kit.maracas)),
                _ => None,
            };
            // PANEL view shows only GAIN / PAN / TUNE; the switches would sit on the TUNE knobs
            if let (Some((label, on)), false) = (alt, view.panel_view) {
                pn.fill(x0 + 5.0, 380.0, 81.0, 21.0, 3.0, Color32::from_black_alpha(60));
                pn.fill(x0 + 5.0, 379.0, 81.0, 21.0, 3.0, PLATE);
                pn.text(cx, 389.5, Align2::CENTER_CENTER, label, 13.0, BLACK);
                let sw = pn.r(cx - 11.0, 412.0, 22.0, 52.0);
                let resp = ui.interact(sw, ui.id().with(("sw", t)), Sense::click()).on_hover_text("Switch between the two sounds");
                pn.painter.rect_filled(sw, 3.0 * pn.s, Color32::from_rgb(6, 6, 6));
                let k = ui.ctx().animate_bool_with_time(ui.id().with(("sw-anim", t)), on, 0.1);
                let ky = 438.0 - 24.0 * k;
                let lever = pn.r(cx - 8.0, ky, 16.0, 24.0);
                pn.painter.rect_filled(lever, 3.0 * pn.s, if resp.hovered() { Color32::from_rgb(86, 86, 88) } else { Color32::from_rgb(70, 70, 72) });
                pn.sheen(lever, 3.0, 1.0);
                if resp.clicked() {
                    match t {
                        2..=4 => song.kit.conga[t - 2] = !on,
                        5 => song.kit.claves = !on,
                        _ => song.kit.maracas = !on,
                    }
                }
            }
        }
        // name plate
        pn.fill(x0 + 4.0, 481.0, 83.0, 21.0, 3.0, Color32::from_black_alpha(60));
        pn.fill(x0 + 4.0, 480.0, 83.0, 21.0, 3.0, PLATE);
        let name = match t {
            ACCENT => "ACCENT",
            _ => long_name(&song.kit, t),
        };
        let name = match t {
            2..=4 => ["LOW TOM", "MID TOM", "HI TOM"][t - 2],
            5 => "RIM SHOT",
            6 => "HAND CLAP",
            _ => name,
        };
        pn.text(cx, 490.5, Align2::CENTER_CENTER, name, 13.0, BLACK);
        if t < INSTS && view.plugin {
            let plate = ui.interact(pn.r(x0 + 4.0, 480.0, 83.0, 21.0), ui.id().with(("plate", t)), Sense::click()).on_hover_text("Right-click: output (main mix or own output)");
            if song.options.sub(t) {
                // a small tag over the plate: this instrument plays from its own output
                pn.fill(x0 + 22.0, 504.0, 47.0, 15.0, 2.0, STEP_2);
                pn.text(cx, 511.5, Align2::CENTER_CENTER, out_label(song, t), 11.0, BLACK);
            }
            output_menu(&plate, song, view, t);
        }
    }
    // own wordmark (lower right)
    pn.text(1365.0, 550.0, Align2::RIGHT_CENTER, "Analog Rhythm Machine   LINUX-8080", 40.0, WORDMARK);
    pn.line((470.0, 572.0), (1540.0, 572.0), 2.0, WORDMARK);
    pn.text(1365.0, 590.0, Align2::RIGHT_CENTER, "Software Instrument", 20.0, INK);
}

fn bottom_section(ui: &mut egui::Ui, pn: &Pane, song: &mut Song, snap: &Snap, view: &mut View, actions: &mut Vec<Action>) {
    for (x, y) in [(205.0, 902.0), (780.0, 902.0), (1390.0, 902.0)] {
        pn.screw(x, y);
    }
    // OPTION / HELP / ABOUT / PANEL
    pn.fill(46.0, 683.0, 252.0, 22.0, 4.0, GREY_BOX);
    pn.fill(310.0, 683.0, 70.0, 22.0, 4.0, GREY_BOX);
    let labels = [("OPTION", 84.0), ("HELP", 171.0), ("ABOUT", 257.0), ("PANEL", 345.0)];
    for (i, (l, x)) in labels.iter().enumerate() {
        pn.text(*x, 694.0, Align2::CENTER_CENTER, *l, 16.0, BLACK);
        let lit = if i == 3 && view.panel_view { Some(STEP_4) } else { None };
        if hw_button(ui, pn, ("menu", i), x - 28.0, 655.0, 55.0, 21.0, lit, "").clicked() {
            match i {
                0 => view.popup = Some(Popup::Option),
                1 => view.popup = Some(Popup::Help),
                2 => view.popup = Some(Popup::About),
                _ => view.panel_view = !view.panel_view,
            }
        }
    }
    // A–H variation buttons
    let blink = (ui.input(|i| i.time) * 3.0) as i64 % 2 == 0;
    let playing_var = snap.now[ACCENT].0;
    for v in 0..VARS {
        let x = 57.0 + (v % 4) as f32 * 87.0;
        let y = if v < 4 { 727.0 } else { 766.0 };
        let chosen = snap.play_vars.contains(&v);
        let queued = snap.queued_vars.as_ref().is_some_and(|q| q.contains(&v));
        let lit = if queued && blink {
            Some(VAR_GREEN)
        } else if chosen && !(snap.playing && playing_var == v && blink && snap.play_vars.len() > 1) {
            Some(VAR_LIT)
        } else {
            None
        };
        let label = ["A", "B", "C", "D", "E", "F", "G", "H"][v];
        let resp = hw_button(ui, pn, ("var", v), x, y, 55.0, 27.0, lit, label).on_hover_text("Variation (Shift-click to chain several, right-click to export)");
        export_menu(&resp, song, snap, view, v);
        if resp.clicked() {
            let shift = ui.input(|i| i.modifiers.shift);
            let mut vars = snap.queued_vars.clone().unwrap_or_else(|| snap.play_vars.clone());
            if shift {
                if let Some(p) = vars.iter().position(|x| *x == v) {
                    if vars.len() > 1 {
                        vars.remove(p);
                    }
                } else {
                    vars.push(v);
                    vars.sort();
                }
            } else {
                vars = vec![v];
            }
            actions.push(Action::SelectVars(vars));
            view.edit_var = Some(v);
        }
    }
    // START/STOP + EDIT
    pn.shadow(pn.r(46.0, 813.0, 349.0, 73.0), 6.0, 3.0);
    pn.fill(46.0, 813.0, 349.0, 73.0, 6.0, GREY_BOX);
    pn.sheen(pn.r(46.0, 813.0, 349.0, 73.0), 6.0, 0.6);
    pn.fill(395.0, 860.0, 1157.0, 26.0, 0.0, GREY_DARK);
    let lit = if snap.playing { Some(Color32::from_rgb(245, 245, 245)) } else { None };
    if hw_button(ui, pn, "start", 145.0, 823.0, 142.0, 56.0, lit, "START / STOP").on_hover_text("Space").clicked() {
        actions.push(Action::StartStop);
    }
    if hw_button(ui, pn, "edit", 318.0, 829.0, 55.0, 29.0, if view.edit_open { Some(STEP_4) } else { None }, "").clicked() {
        view.edit_open = !view.edit_open;
    }
    pn.text(345.0, 874.0, Align2::CENTER_CENTER, "EDIT", 16.0, BLACK);

    // scale ruler (click to change the scale)
    let pat = &mut song.patterns[song.pattern];
    let rows: [(Scale, usize); 4] = [(Scale::SixteenthTriplet, 8), (Scale::EighthTriplet, 4), (Scale::Sixteenth, 4), (Scale::ThirtySecond, 2)];
    for (ri, (sc, segs)) in rows.iter().enumerate() {
        let y = 630.0 + ri as f32 * 26.0;
        let seg_w = 1134.0 / *segs as f32;
        for sgi in 0..*segs {
            let x = 418.0 + sgi as f32 * seg_w;
            let active = ui.ctx().animate_bool_with_time(ui.id().with(("scale-row", ri)), pat.scale == *sc, FADE);
            pn.fill(x, y, seg_w - 6.0, 20.0, 4.0, mix(GREY_DARK, Color32::from_rgb(232, 234, 234), active));
            if sgi == 0 {
                pn.text(x + 12.0, y + 10.0, Align2::LEFT_CENTER, sc.label(), 13.0, BLACK);
            }
        }
    }
    let rr = pn.r(418.0, 630.0, 1134.0, 100.0);
    if ui.interact(rr, ui.id().with("scale"), Sense::click()).on_hover_text("Scale (click to change)").clicked() {
        pat.scale = pat.scale.next();
    }

    // 16 instrument pads / step lights
    let t = view.inst_select;
    for i in 0..STEPS {
        let x = 418.0 + i as f32 * 71.9;
        pn.text(x + 27.0, 748.0, Align2::CENTER_CENTER, (i + 1).to_string(), 16.0, INK);
        let rect = pn.r(x, 762.0, 55.0, 90.0);
        let resp = ui.interact(rect, ui.id().with(("pad", i)), Sense::click());
        let press = ui.ctx().animate_bool_with_time(ui.id().with(("pad-press", i)), resp.is_pointer_button_down_on(), 0.05);
        let hv = ui.ctx().animate_bool_with_time(ui.id().with(("pad-hv", i)), resp.hovered(), FADE);
        pn.shadow(rect, 4.0, 4.0 * (1.0 - press * 0.7));
        pn.painter.rect_filled(rect.expand(2.0 * pn.s), 5.0 * pn.s, Color32::from_rgb(6, 6, 6));
        let col = PAD_COLORS[i / 4];
        let col = mix(mix(col, Color32::WHITE, hv * 0.10), col.linear_multiply(0.8), press);
        let face = rect.translate(Vec2::new(0.0, press * 1.5 * pn.s));
        pn.painter.rect_filled(face, 4.0 * pn.s, col);
        pn.painter.rect_filled(Rect::from_min_size(Pos2::new(face.min.x, face.min.y + 30.0 * pn.s), Vec2::new(face.width(), 2.0 * pn.s)), 0.0, col.linear_multiply(0.75));
        pn.sheen(face, 4.0, 1.0 - press * 0.5);
        // LED: while playing, shows the steps of the selected instrument (and the running step)
        let (v, now) = snap.now[t];
        let led_on = if snap.playing {
            let st = song.patterns[song.pattern].vars[v].tracks[t].steps[i];
            now == Some(i) || st.on
        } else {
            i < INSTS && snap.lights[i] > 0.15
        };
        let glow = ui.ctx().animate_bool_with_time(ui.id().with(("pad-led", i)), led_on, 0.06);
        let lc = pn.p(x + 27.5, 776.0 + press * 1.5);
        pn.painter.circle_filled(lc, 6.0 * pn.s, Color32::from_rgb(20, 20, 20));
        pn.led(lc, 4.5, glow, LED_ON, LED_OFF);
        if i < INSTS {
            pn.text(x + 27.0, 874.0, Align2::CENTER_CENTER, CODES[i], 16.0, BLACK);
            if resp.clicked() {
                actions.push(Action::Hit(i));
            }
        }
    }
}

/// Right-click on A–H: write the variation (or the AB pair) as a MIDI or WAV file to drag into the DAW.
fn export_menu(resp: &egui::Response, song: &Song, snap: &Snap, view: &mut View, v: usize) {
    resp.context_menu(|ui| {
        let ab = song.patterns[song.pattern].ab;
        let vars = if ab { vec![v & !1, v | 1] } else { vec![v] };
        let name: String = vars.iter().map(|&x| ["A", "B", "C", "D", "E", "F", "G", "H"][x]).collect();
        let audio = song.options.export_audio;
        let tempo = snap.host_tempo.unwrap_or(song.tempo);
        let what = if audio { "audio file (WAV)" } else { "MIDI file" };
        if ui.button(format!("Export {name} as {what}")).clicked() {
            match export::export_pattern(song, &vars, tempo, audio) {
                Ok(p) => view.say(ui, format!("Saved {} — drag it from the folder into your DAW", p.display())),
                Err(e) => view.say(ui, format!("Could not export: {e}")),
            }
            ui.close_menu();
        }
        let other = if audio { "MIDI file" } else { "audio file (WAV)" };
        if ui.button(format!("Export {name} as {other}")).clicked() {
            match export::export_pattern(song, &vars, tempo, !audio) {
                Ok(p) => view.say(ui, format!("Saved {} — drag it from the folder into your DAW", p.display())),
                Err(e) => view.say(ui, format!("Could not export: {e}")),
            }
            ui.close_menu();
        }
        if ui.button("Open export folder").clicked() {
            export::open_folder(&export::export_dir());
            ui.close_menu();
        }
    });
}

fn edit_section(ui: &mut egui::Ui, pn: &Pane, song: &mut Song, snap: &Snap, view: &mut View, actions: &mut Vec<Action>) {
    let pi = song.pattern;
    let blink = (ui.input(|i| i.time) * 3.0) as i64 % 2 == 0;
    // EDIT VARIATION SELECT
    pn.fill(46.0, 12.0, 357.0, 101.0, 4.0, GREY_BOX);
    let ab = song.patterns[pi].ab;
    for v in 0..VARS {
        let x = 59.0 + (v % 4) as f32 * 64.0;
        let y = if v < 4 { 21.0 } else { 57.0 };
        let sel = match view.edit_var {
            Some(e) if ab => e & !1 == v & !1,
            Some(e) => e == v,
            None => false,
        };
        let lit = if sel { Some(STEP_4) } else { Some(Color32::from_rgb(110, 112, 112)) };
        let resp = hw_button(ui, pn, ("evar", v), x, y, 50.0, 25.0, lit, ["A", "B", "C", "D", "E", "F", "G", "H"][v]);
        if resp.clicked() {
            view.edit_var = Some(if ab { v & !1 } else { v });
        }
        resp.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                view.clip_var = Some(song.patterns[pi].vars[v].clone());
                ui.close_menu();
            }
            if ui.add_enabled(view.clip_var.is_some(), egui::Button::new("Paste")).clicked() {
                if let Some(c) = view.clip_var.clone() {
                    song.patterns[pi].vars[v] = c;
                }
                ui.close_menu();
            }
            if ui.button("Clear").clicked() {
                song.patterns[pi].vars[v] = Variation::new();
                ui.close_menu();
            }
            ui.menu_button("Swap with", |ui| {
                for o in 0..VARS {
                    if o != v && ui.button(["A", "B", "C", "D", "E", "F", "G", "H"][o]).clicked() {
                        song.patterns[pi].vars.swap(v, o);
                        ui.close_menu();
                    }
                }
            });
        });
    }
    let cur = view.edit_var.is_none();
    if hw_button(ui, pn, "ecur", 323.0, 21.0, 60.0, 22.0, if cur { Some(STEP_4) } else { Some(Color32::from_rgb(110, 112, 112)) }, "").clicked() {
        view.edit_var = None;
    }
    pn.text(355.0, 57.0, Align2::CENTER_CENTER, "CURRENT", 15.0, BLACK);
    // AB: the hardware's AB mode — A+B (C+D, E+F, G+H) as one 32-step sequence
    let ab_resp = hw_button(ui, pn, "eab", 323.0, 70.0, 60.0, 24.0, if ab { Some(STEP_2) } else { None }, "AB")
        .on_hover_text("AB mode: A+B, C+D, E+F, G+H play as one 32-step sequence, edited in one grid");
    if ab_resp.clicked() {
        let now_ab = !ab;
        song.patterns[pi].ab = now_ab;
        let cur = view.edit_var.unwrap_or(snap.play_vars.first().copied().unwrap_or(0));
        let first = snap.play_vars.first().copied().unwrap_or(0);
        if now_ab {
            view.edit_var = view.edit_var.map(|_| cur & !1);
            actions.push(Action::SelectVars(vec![first & !1]));
        } else {
            actions.push(Action::SelectVars(vec![first]));
        }
    }
    pn.text(180.0, 98.0, Align2::CENTER_CENTER, "EDIT VARIATION SELECT", 15.0, BLACK);

    // SCALE / LAST STEP / WEAK / FLAM / SUB STEP
    let pat_scale = song.patterns[pi].scale;
    if hw_button(ui, pn, "escale", 449.0, 20.0, 50.0, 25.0, None, "").on_hover_text(pat_scale.label()).clicked() {
        song.patterns[pi].scale = pat_scale.next();
    }
    pn.text(475.0, 55.0, Align2::CENTER_CENTER, "SCALE", 15.0, INK);
    pn.text(475.0, 82.0, Align2::CENTER_CENTER, pat_scale.label(), 14.0, STEP_2);
    let modes = [(EditMode::LastStep, "LAST STEP", 630.0, PURPLE), (EditMode::Weak, "WEAK", 758.0, STEP_4)];
    for (m, label, x, c) in modes {
        let on = view.mode == m;
        if hw_button(ui, pn, ("mode", label), x - 26.0, 20.0, 52.0, 25.0, if on { Some(c) } else { None }, "").clicked() {
            view.mode = if on { EditMode::Normal } else { m };
        }
        pn.text(x, 55.0, Align2::CENTER_CENTER, label, 15.0, INK);
    }
    pn.fill(843.0, 12.0, 361.0, 52.0, 4.0, GREY_BOX);
    let flam_on = view.mode == EditMode::Flam;
    if hw_button(ui, pn, "flam", 860.0, 20.0, 50.0, 25.0, if flam_on { Some(STEP_3) } else { None }, "").clicked() {
        view.mode = if flam_on { EditMode::Normal } else { EditMode::Flam };
    }
    let ft = song.patterns[pi].flam_type;
    if hw_button(ui, pn, "flamtype", 917.0, 20.0, 78.0, 25.0, None, &format!("TYPE {ft}")).on_hover_text(format!("Flam spacing {} ms (click to change)", song.patterns[pi].flam_ms())).clicked() {
        song.patterns[pi].flam_type = ft % 9 + 1;
    }
    pn.text(957.0, 55.0, Align2::CENTER_CENTER, "FLAM", 15.0, BLACK);
    let sub_on = view.mode == EditMode::Sub;
    let sub_col = match view.sub_type {
        3 => SUB3,
        4 => SUB4,
        _ => SUB2,
    };
    if hw_button(ui, pn, "sub", 1053.0, 20.0, 50.0, 25.0, if sub_on { Some(sub_col) } else { None }, "").clicked() {
        view.mode = if sub_on { EditMode::Normal } else { EditMode::Sub };
    }
    let names = ["", "", "DUPLETS", "TRIPLETS", "QUADS"];
    if hw_button(ui, pn, "subtype", 1109.0, 20.0, 80.0, 25.0, None, names[view.sub_type as usize]).on_hover_text("Sub step type (click to change)").clicked() {
        view.sub_type = if view.sub_type >= 4 { 2 } else { view.sub_type + 1 };
    }
    pn.text(1148.0, 55.0, Align2::CENTER_CENTER, "SUB STEP", 15.0, BLACK);
    // PANEL + transport + close in the free corner
    if hw_button(ui, pn, "epanel", 1216.0, 16.0, 84.0, 44.0, if view.panel_view { Some(STEP_4) } else { None }, "PANEL")
        .on_hover_text("Knobs: GAIN / PAN / TUNE")
        .clicked()
    {
        view.panel_view = !view.panel_view;
    }
    let lit = if snap.playing { Some(Color32::from_rgb(245, 245, 245)) } else { None };
    if hw_button(ui, pn, "estart", 1310.0, 16.0, 128.0, 44.0, lit, "START / STOP").clicked() {
        actions.push(Action::StartStop);
    }
    if hw_button(ui, pn, "eclose", 1448.0, 16.0, 104.0, 44.0, Some(STEP_4), "CLOSE").clicked() {
        view.edit_open = false;
    }
    // PLAY: choose what plays (variations A–H and the pattern) without leaving the edit window
    pn.text(548.0, 87.0, Align2::LEFT_CENTER, "PLAY", 14.0, INK);
    let blink_q = (ui.input(|i| i.time) * 3.0) as i64 % 2 == 0;
    for v in 0..VARS {
        let chosen = snap.play_vars.contains(&v);
        let queued = snap.queued_vars.as_ref().is_some_and(|q| q.contains(&v));
        let lit = if queued && blink_q {
            Some(VAR_GREEN)
        } else if chosen {
            Some(VAR_LIT)
        } else {
            None
        };
        let resp = hw_button(ui, pn, ("pvar", v), 590.0 + v as f32 * 38.0, 74.0, 33.0, 26.0, lit, ["A", "B", "C", "D", "E", "F", "G", "H"][v])
            .on_hover_text("Play this variation (Shift-click to chain several)");
        if resp.clicked() {
            let shift = ui.input(|i| i.modifiers.shift);
            let mut vars = snap.queued_vars.clone().unwrap_or_else(|| snap.play_vars.clone());
            if shift {
                if let Some(p) = vars.iter().position(|x| *x == v) {
                    if vars.len() > 1 {
                        vars.remove(p);
                    }
                } else {
                    vars.push(v);
                    vars.sort();
                }
            } else {
                vars = vec![v];
            }
            actions.push(Action::SelectVars(vars));
        }
    }
    let shown = snap.queued_pattern.unwrap_or(song.pattern);
    if hw_button(ui, pn, "epprev", 900.0, 74.0, 26.0, 26.0, None, "◀").on_hover_text("Previous pattern").clicked() {
        actions.push(Action::SelectPattern((shown + PATTERNS - 1) % PATTERNS));
    }
    let disp = pn.r(930.0, 74.0, 244.0, 26.0);
    pn.painter.rect_filled(disp, 3.0 * pn.s, Color32::from_rgb(8, 8, 8));
    if snap.queued_pattern.is_none() || blink_q {
        pn.text(938.0, 87.0, Align2::LEFT_CENTER, format!("{:02} {}", shown + 1, song.patterns[shown].name), 14.0, LCD_TEXT);
    }
    if ui.interact(disp, ui.id().with("epdisp"), Sense::click()).on_hover_text("Click to open the pattern list").clicked() {
        view.popup = Some(Popup::List);
        view.list_kit = false;
    }
    if hw_button(ui, pn, "epnext", 1178.0, 74.0, 26.0, 26.0, None, "▶").on_hover_text("Next pattern").clicked() {
        actions.push(Action::SelectPattern((shown + 1) % PATTERNS));
    }
    // OPTION / HELP / ABOUT are reachable while editing too
    for (i, (label, x)) in [("OPTION", 1216.0), ("HELP", 1328.0), ("ABOUT", 1440.0)].iter().enumerate() {
        if hw_button(ui, pn, ("emenu", i), *x, 70.0, 104.0, 34.0, None, label).clicked() {
            view.popup = Some(match i {
                0 => Popup::Option,
                1 => Popup::Help,
                _ => Popup::About,
            });
        }
    }

    // which variation is edited
    let ev = view.edit_var.unwrap_or(snap.now[ACCENT].0);
    // In AB mode the grid shows the pair: steps 1–16 = A (C, E, G), 17–32 = B (D, F, H).
    let base = if ab { ev & !1 } else { ev };
    let cols = if ab { 2 * STEPS } else { STEPS };
    let pitch = 63.9 * STEPS as f32 / cols as f32;
    let cell_w = pitch - 10.9;
    let steps_per_quarter = pat_scale.steps_per_beat() as usize;
    // step header
    for s in 0..cols {
        let x = 535.0 + s as f32 * pitch;
        let quarter = s % steps_per_quarter == 0;
        pn.fill(x, 118.0, pitch - 0.9, 440.0, 0.0, if quarter { Color32::from_rgb(92, 94, 94) } else { Color32::from_rgb(56, 57, 57) });
        pn.text(x + pitch / 2.0 - 1.0, 129.0, Align2::CENTER_CENTER, (s + 1).to_string(), if ab { 12.0 } else { 15.0 }, INK);
    }
    if ab {
        pn.line((535.0 + 16.0 * pitch - 1.0, 118.0), (535.0 + 16.0 * pitch - 1.0, 558.0), 3.0, STEP_2);
    }
    let parts: Vec<usize> = if ab { vec![base, base + 1] } else { vec![ev] };
    pn.text(475.0, 129.0, Align2::CENTER_CENTER, "SHUFFLE", 15.0, INK);
    let shift = ui.input(|i| i.modifiers.shift);
    for (row, &t) in EDIT_ROWS.iter().enumerate() {
        let y = 140.0 + row as f32 * 35.0;
        // name + variation indicator + mute/solo + shuffle
        let name_r = pn.r(46.0, y, 182.0, 26.0);
        let nresp = ui.interact(name_r, ui.id().with(("name", t)), Sense::click());
        pn.painter.rect_filled(name_r, 3.0 * pn.s, if t == ACCENT { GREY_DARK } else { Color32::from_rgb(10, 10, 10) });
        pn.text(56.0, y + 13.0, Align2::LEFT_CENTER, long_name(&song.kit, t), 14.0, if t == ACCENT { BLACK } else { INK });
        if t < INSTS && nresp.clicked() {
            actions.push(Action::Hit(t));
        }
        nresp.context_menu(|ui| {
            if ui.button("Copy").clicked() {
                view.clip_track = Some(parts.iter().map(|&v| song.patterns[pi].vars[v].tracks[t].clone()).collect());
                ui.close_menu();
            }
            if ui.add_enabled(view.clip_track.is_some(), egui::Button::new("Paste")).clicked() {
                if let Some(c) = view.clip_track.clone() {
                    for (&v, tr) in parts.iter().zip(c.into_iter()) {
                        song.patterns[pi].vars[v].tracks[t] = tr;
                    }
                }
                ui.close_menu();
            }
            if ui.button("Clear").clicked() {
                for &v in &parts {
                    let last = song.patterns[pi].vars[v].tracks[t].last;
                    song.patterns[pi].vars[v].tracks[t] = Track { last, ..Track::default() };
                }
                ui.close_menu();
            }
            if ui.button("Invert").clicked() {
                for &v in &parts {
                    for st in song.patterns[pi].vars[v].tracks[t].steps.iter_mut() {
                        st.on = !st.on;
                    }
                }
                ui.close_menu();
            }
            if ui.button("All").clicked() {
                for &v in &parts {
                    for st in song.patterns[pi].vars[v].tracks[t].steps.iter_mut() {
                        st.on = true;
                    }
                }
                ui.close_menu();
            }
        });
        let ind_w = if view.plugin && t < INSTS { 60.0 } else { 122.0 };
        pn.fill(233.0, y, ind_w, 26.0, 3.0, Color32::from_rgb(10, 10, 10));
        let (pv, _) = snap.now[t];
        pn.text(233.0 + ind_w / 2.0, y + 13.0, Align2::CENTER_CENTER, ["A", "B", "C", "D", "E", "F", "G", "H"][pv], 15.0, if snap.playing { VAR_LIT } else { Color32::from_rgb(110, 40, 40) });
        if view.plugin && t < INSTS {
            // OUT: main mix or the instrument's own sub output (click to switch)
            let sub = song.options.sub(t);
            let label = out_label(song, t);
            let r = hw_button(ui, pn, ("out", t), 297.0, y + 1.0, 58.0, 24.0, if sub { Some(STEP_2) } else { None }, &label)
                .on_hover_text("Output: MIX = main output, SUB n = own output in the DAW (click to switch)");
            if r.clicked() {
                set_sub(song, t, !sub);
            }
            output_menu(&r, song, view, t);
        }
        if t < INSTS {
            let m = song.mute[t];
            if hw_button(ui, pn, ("m", t), 365.0, y + 1.0, 24.0, 24.0, if m { Some(STEP_2) } else { None }, "M").clicked() {
                song.mute[t] = !m;
            }
            let so = song.solo[t];
            if hw_button(ui, pn, ("s", t), 395.0, y + 1.0, 24.0, 24.0, if so { Some(STEP_3) } else { None }, "S").clicked() {
                song.solo[t] = !so;
            }
            // shuffle slider
            let sr = pn.r(437.0, y + 4.0, 80.0, 18.0);
            let resp = ui.interact(sr, ui.id().with(("shs", t)), Sense::click_and_drag());
            let v = &mut song.patterns[pi].inst_shuffle[t];
            if let Some(pos) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.clicked() {
                    *v = ((pos.x - sr.left()) / sr.width()).clamp(0.0, 1.0);
                }
            }
            pn.line((441.0, y + 13.0), (513.0, y + 13.0), 2.0, INK);
            for i in 0..=6 {
                let tx = 441.0 + i as f32 * 12.0;
                pn.line((tx, y + 18.0), (tx, y + 22.0), 1.0, INK);
            }
            pn.painter.circle_filled(pn.p(441.0 + *v * 72.0, y + 13.0), 6.0 * pn.s, INK);
        }
        // steps
        for col in 0..cols {
            let (cv, s) = (parts[col / STEPS], col % STEPS);
            let half_b = ab && col >= STEPS;
            let last = song.patterns[pi].vars[cv].tracks[t].last;
            let x = 535.0 + col as f32 * pitch + 5.0;
            let rect = pn.r(x, y, cell_w, 26.0);
            let resp = ui.interact(rect, ui.id().with(("cell", t, col)), Sense::click());
            let track = &mut song.patterns[pi].vars[cv].tracks[t];
            let st = track.steps[s];
            if resp.clicked() {
                let mode = if shift && view.mode == EditMode::Normal { EditMode::Weak } else { view.mode };
                match mode {
                    EditMode::Normal => {
                        track.steps[s] = if st.on { Step::default() } else { Step { on: true, ..Step::default() } };
                    }
                    // In AB mode the A half always plays all 16 steps: LAST STEP is 17–32.
                    EditMode::LastStep if ab && !half_b => {}
                    EditMode::LastStep => track.last = s + 1,
                    EditMode::Weak => {
                        track.steps[s].on = true;
                        track.steps[s].weak = !(st.on && st.weak);
                        if st.on && st.weak {
                            track.steps[s] = Step::default();
                        }
                    }
                    EditMode::Flam => {
                        track.steps[s].on = true;
                        track.steps[s].sub = 0;
                        track.steps[s].flam = !st.flam;
                    }
                    EditMode::Sub => {
                        track.steps[s].on = true;
                        track.steps[s].flam = false;
                        track.steps[s].sub = if st.sub == view.sub_type { 0 } else { view.sub_type };
                    }
                }
            }
            if resp.secondary_clicked() && t != ACCENT {
                // right-click: none → flam → sub step → none
                let cs = &mut track.steps[s];
                cs.on = true;
                if cs.flam {
                    cs.flam = false;
                    cs.sub = view.sub_type;
                } else if cs.sub > 0 {
                    cs.sub = 0;
                } else {
                    cs.flam = true;
                }
            }
            let st = track.steps[s];
            let beyond = s >= last && (!ab || half_b);
            let fill = if beyond {
                Color32::from_rgb(28, 28, 30)
            } else if st.on {
                let base = if t == ACCENT { STEP_4 } else { STEP_1 };
                if st.weak { base.linear_multiply(0.45) } else { base }
            } else {
                BLACK
            };
            pn.painter.rect_filled(rect.expand(1.5 * pn.s), 4.0 * pn.s, Color32::from_rgb(4, 4, 4));
            pn.painter.rect_filled(rect, 3.0 * pn.s, fill);
            if st.on && !beyond {
                pn.sheen(rect, 3.0, 0.8);
            }
            if st.on && st.flam {
                pn.fill(x + 3.0, y + 19.0, cell_w - 6.0, 5.0, 1.0, STEP_3);
            }
            if st.on && st.sub >= 2 {
                let c = match st.sub {
                    3 => SUB3,
                    4 => SUB4,
                    _ => SUB2,
                };
                let w = cell_w - 8.0;
                for i in 0..st.sub {
                    pn.fill(x + 4.0 + i as f32 * (w / st.sub as f32), y + 19.0, w / st.sub as f32 - 2.0, 5.0, 1.0, c);
                }
            }
            if s + 1 == last && (!ab || half_b) && (view.mode == EditMode::LastStep || last < STEPS) {
                let c = if view.mode == EditMode::LastStep && blink { PURPLE } else { PURPLE.linear_multiply(0.6) };
                pn.painter.rect_stroke(rect, 3.0 * pn.s, Stroke::new(2.0 * pn.s, c), StrokeKind::Outside);
            }
            let (pv, now) = snap.now[t];
            if snap.playing && pv == cv && now == Some(s) {
                pn.painter.rect_stroke(rect.expand(1.0 * pn.s), 3.0 * pn.s, Stroke::new(2.5 * pn.s, Color32::WHITE), StrokeKind::Outside);
            }
        }
    }
    for (x, y) in [(48.0, 570.0), (780.0, 570.0), (1550.0, 570.0)] {
        pn.screw(x, y);
    }
    pn.text(46.0, 585.0, Align2::LEFT_CENTER, "Click: step on/off · Shift-click: weak beat · Right-click a step: flam / sub step · Right-click a name or A–H: copy, paste, clear", 14.0, GREY_DARK);
}

fn popups(ctx: &egui::Context, song: &mut Song, snap: &Snap, view: &mut View, host: Host, actions: &mut Vec<Action>) {
    let Some(p) = view.popup else { return };
    let mut open = true;
    let title = match p {
        Popup::List => "Memory Select",
        Popup::Option => "Option",
        Popup::Help => "Help",
        Popup::About => "About",
        Popup::SubOut => "Sub Output",
        Popup::Trig => "Accent Trigger",
    };
    let (subtitle, width) = match p {
        Popup::List => ("Patterns, kits and banks", 720.0),
        Popup::Option => ("Settings for the sound, the outputs and your DAW", 880.0),
        Popup::Help => ("Keys, mouse and MIDI", 640.0),
        Popup::About => ("", 420.0),
        Popup::SubOut => ("Send each sound to its own output", 960.0),
        Popup::Trig => ("The ACCENT trigger pulse as a sound and as a MIDI note", 520.0),
    };
    popup_frame(ctx, title, subtitle, width, &mut open, |ui| match p {
        Popup::List => {
            let cur = snap.queued_pattern.unwrap_or(song.pattern);
            bank_row(ui, song, view);
            ui.separator();
            // PATTERN / KIT pages (the original's list switches between patterns and kits)
            ui.horizontal(|ui| {
                if ui.selectable_label(!view.list_kit, egui::RichText::new(format!("PATTERN ({PATTERNS})")).strong()).clicked() {
                    view.list_kit = false;
                }
                if ui.selectable_label(view.list_kit, egui::RichText::new(format!("KIT ({KITS})")).strong()).clicked() {
                    view.list_kit = true;
                }
                ui.weak(format!("Bank: {} — more banks under Load…", song.bank));
            });
            if song.kits.len() < KITS {
                song.normalize();
            }
            let cols = 4;
            egui::ScrollArea::vertical().id_salt("list-scroll").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 18.0;
                if !view.list_kit {
                    let rows = PATTERNS / cols;
                    egui::Grid::new("plist").num_columns(cols).spacing([10.0, 2.0]).show(ui, |ui| {
                        for row in 0..rows {
                            for c in 0..cols {
                                let i = row + c * rows;
                                let text = format!("{:02} {}", i + 1, song.patterns[i].name);
                                if ui.add_sized([158.0, 19.0], egui::SelectableLabel::new(cur == i, text)).clicked() {
                                    actions.push(Action::SelectPattern(i));
                                    view.rename = song.patterns[i].name.clone();
                                }
                            }
                            ui.end_row();
                        }
                    });
                } else {
                    let rows = KITS / cols;
                    egui::Grid::new("klist").num_columns(cols).spacing([10.0, 2.0]).show(ui, |ui| {
                        for row in 0..rows {
                            for c in 0..cols {
                                let i = row + c * rows;
                                let name = if i == song.kit_index { song.kit.name.clone() } else { song.kits[i].name.clone() };
                                let sel = song.kit_index == i;
                                if ui.add_sized([158.0, 19.0], egui::SelectableLabel::new(sel, format!("{:02} {}", i + 1, name))).clicked() {
                                    song.select_kit(i);
                                    view.rename = name;
                                }
                            }
                            ui.end_row();
                        }
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(if view.list_kit { "Kit name:" } else { "Pattern name:" });
                ui.add(egui::TextEdit::singleline(&mut view.rename).char_limit(16).desired_width(160.0));
                if ui.button("Rename").clicked() && !view.rename.trim().is_empty() {
                    if view.list_kit {
                        song.kit.name = view.rename.clone();
                    } else {
                        song.patterns[cur].name = view.rename.clone();
                    }
                }
            });
            // SAVE (as in the original's list): write the current pattern / kit into another slot
            ui.horizontal(|ui| {
                let (what, max) = if view.list_kit { ("kit", KITS) } else { ("pattern", PATTERNS) };
                ui.label(format!("Save the current {what} into slot"));
                let mut n = view.save_slot.min(max - 1) + 1;
                ui.add(egui::DragValue::new(&mut n).range(1..=max));
                view.save_slot = n - 1;
                let target = if view.list_kit { song.kits[view.save_slot].name.clone() } else { song.patterns[view.save_slot].name.clone() };
                if ui.button("Save").on_hover_text(format!("Replaces slot {n} ({target})")).clicked() {
                    let to = view.save_slot;
                    if view.list_kit {
                        song.kits[to] = song.kit.clone();
                        song.kit_index = to;
                    } else if to != cur {
                        song.patterns[to] = song.patterns[cur].clone();
                    }
                    view.say(ui, format!("Saved into {what} slot {n}"));
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Clear pattern").clicked() {
                    let name = song.patterns[cur].name.clone();
                    song.patterns[cur] = Pattern::new(&name);
                }
                if ui.button("Initialize kit").clicked() {
                    let name = song.kit.name.clone();
                    song.kit = Kit { name, ..Kit::default() };
                }
                if ui.button("Close").clicked() {
                    view.popup = None;
                }
            });
        }
        Popup::Option => {
            // Items as in the original's OPTION menu (manual p.12), grouped.
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                section(ui, "Sound", |ui| {
                    row(ui, "Engine", |ui| {
                        ui.radio_value(&mut song.options.circuit, false, "Tuned to Hardware")
                            .on_hover_text("Every voice matched to recordings of a real machine");
                        ui.radio_value(&mut song.options.circuit, true, "Circuit Simulation")
                            .on_hover_text("Every voice is computed part by part from the service-manual schematic: each resistor, capacitor, diode, transistor and op-amp");
                    });
                    row(ui, "Age", |ui| {
                        ui.spacing_mut().slider_width = 110.0;
                        ui.add(egui::Slider::new(&mut song.options.age, 0.0..=1.0).show_value(false))
                            .on_hover_text("Worn parts: tuning and decay off by a little, slow drift, dried-out supply capacitors. Fully left = as built");
                        ui.add_enabled_ui(song.options.age > 0.0, |ui| {
                            if ui.button("Another Machine").on_hover_text("A different set of worn parts").clicked() {
                                song.options.unit = (song.options.unit + 1) % 1000;
                            }
                            ui.weak(format!("no. {}", song.options.unit + 1));
                        });
                    });
                    row(ui, "CPU", |ui| {
                        ui.checkbox(&mut song.options.low_cpu, "Optimize for Lower CPU Usage").on_hover_text("The sounds are computed at half rate: less work, slightly duller cymbals and hi-hats");
                    });
                });
                section(ui, "Outputs", |ui| {
                    row(ui, "Sub outputs", |ui| {
                        if ui.button("Sub Output…").on_hover_text("Send each sound to its own output in your DAW").clicked() {
                            view.popup = Some(Popup::SubOut);
                        }
                        let n = (0..INSTS).filter(|&i| song.options.sub(i)).count();
                        ui.weak(if n == 0 { "all on main".to_string() } else { format!("{n} on their own") });
                    });
                    row(ui, "Accent trigger", |ui| {
                        if ui.button("Accent Trigger…").on_hover_text("The machine's ACCENT trigger pulse as a sound, and as a MIDI note").clicked() {
                            view.popup = Some(Popup::Trig);
                        }
                        ui.weak(match (song.options.trig.on, song.options.trig.midi) {
                            (false, false) => "off",
                            (true, false) => "sound",
                            (false, true) => "MIDI note",
                            (true, true) => "sound + MIDI",
                        });
                    });
                });
                section(ui, "Panel", |ui| {
                    row(ui, "Layout", |ui| {
                        ui.radio_value(&mut song.options.compact, false, "Original");
                        ui.radio_value(&mut song.options.compact, true, "Compact");
                    });
                    row(ui, "Mouse wheel", |ui| {
                        ui.checkbox(&mut song.options.flip_scroll, "Flip Scroll Direction").on_hover_text("The mouse wheel turns knobs the other way");
                    });
                });
                let ui = &mut cols[1];
                section(ui, "Patterns to your DAW", |ui| {
                    row(ui, "Export as", |ui| {
                        ui.radio_value(&mut song.options.export_audio, false, "MIDI");
                        ui.radio_value(&mut song.options.export_audio, true, "Audio");
                        if ui.button("Open folder").clicked() {
                            export::open_folder(&export::export_dir());
                        }
                    });
                    ui.weak("Right-click A–H, then drag the file into your DAW.");
                });
                if let Host::Plugin = host {
                    section(ui, "In your DAW", |ui| {
                        row(ui, "MIDI control", |ui| {
                            let mut input = !song.options.midi_ctrl_in_off;
                            if ui.checkbox(&mut input, "Input").on_hover_text("MIDI CCs from the DAW move the knobs").changed() {
                                song.options.midi_ctrl_in_off = !input;
                            }
                            ui.checkbox(&mut song.options.midi_ctrl_out, "Output").on_hover_text("Moving a knob sends its MIDI CC to the DAW (to record knob moves or drive other gear)");
                        });
                        row(ui, "CC mapping", |ui| {
                            if ui.button("Initialize").on_hover_text("Back to the standard CC numbers (see Help)").clicked() {
                                song.cc_map = default_cc_map();
                                view.say(ui, "MIDI control mapping initialized");
                            }
                            if ui.button("Clear").clicked() {
                                song.cc_map.clear();
                                view.say(ui, "MIDI control mapping cleared");
                            }
                        });
                        row(ui, "Sync", |ui| {
                            ui.checkbox(&mut song.daw_lock, "Position Lock to DAW").on_hover_text("Play and stop with the DAW and follow its position");
                        });
                        ui.weak("MIDI Learn: right-click a knob and choose Learn MIDI CC.");
                    });
                }
                if let Host::Standalone { sound } = host {
                    section(ui, "Stand-alone", |ui| {
                        row(ui, "Sound output", |ui| {
                            ui.label(sound.unwrap_or("none found"));
                        });
                        // Setup (as in the original stand-alone): sample rate, MIDI input
                        row(ui, "Sample rate", |ui| {
                            let cur = song.options.rate();
                            egui::ComboBox::from_id_salt("srate").selected_text(format!("{:.1} kHz", cur as f32 / 1000.0)).show_ui(ui, |ui| {
                                for r in crate::engine::SAMPLE_RATES {
                                    if ui.selectable_label(cur == r, format!("{:.1} kHz", r as f32 / 1000.0)).clicked() {
                                        song.options.sample_rate = r;
                                    }
                                }
                            });
                        });
                        row(ui, "MIDI input", |ui| {
                            let devices = MIDI_DEVICES.lock().map(|d| d.clone()).unwrap_or_default();
                            let shown = match song.options.midi_in.as_str() {
                                "" => "All MIDI devices".to_string(),
                                "none" => "None".to_string(),
                                d => d.to_string(),
                            };
                            egui::ComboBox::from_id_salt("midiin").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                                if ui.selectable_label(song.options.midi_in.is_empty(), "All MIDI devices").clicked() {
                                    song.options.midi_in.clear();
                                }
                                if ui.selectable_label(song.options.midi_in == "none", "None").clicked() {
                                    song.options.midi_in = "none".into();
                                }
                                for d in devices {
                                    if ui.selectable_label(song.options.midi_in == d, &d).clicked() {
                                        song.options.midi_in = d.clone();
                                    }
                                }
                            });
                        });
                        row(ui, "", |ui| {
                            let mut input = !song.options.midi_ctrl_in_off;
                            if ui.checkbox(&mut input, "MIDI CTRL Input").on_hover_text("MIDI CCs move the knobs").changed() {
                                song.options.midi_ctrl_in_off = !input;
                            }
                        });
                        ui.weak("MIDI notes play the sounds (36 BD, 38 SD …); 24–31 pick A–H, 32 start, 33 stop.");
                    });
                    // (on Windows the installer does this)
                    #[cfg(not(windows))]
                    section(ui, "Use it in your DAW", |ui| {
                        row(ui, "VST3 + CLAP", |ui| {
                            if ui.button("Install plug-in for my DAW").clicked() {
                                match install_plugin() {
                                    Ok(m) => view.say(ui, m),
                                    Err(e) => view.say(ui, format!("Could not install: {e}")),
                                }
                            }
                        });
                    });
                }
            });
            ui.add_space(6.0);
            ui.weak("Shift + drag on a knob: fine adjustment · Double-click: default value · Esc or a click outside: close");
        }
        Popup::Help => {
            let grid = |ui: &mut egui::Ui, id: &str, items: &[(&str, &str)]| {
                egui::Grid::new(id).num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                    for (k, v) in items {
                        ui.label(egui::RichText::new(*k).strong().color(INK));
                        ui.label(egui::RichText::new(*v).color(GREY_BOX));
                        ui.end_row();
                    }
                });
            };
            section(ui, "Playing", |ui| {
                grid(ui, "h1", &[
                    ("Space", "START / STOP"),
                    ("TEMPO", "◀ ▶ (Shift: 0.1 BPM), TAP, drag or scroll the display, double-click to type"),
                    ("", "In a DAW, the DAW's tempo rules while Position Lock to DAW is ticked"),
                    ("A–H", "Choose the variation (Shift-click to chain several)"),
                    ("Pads BD–CH", "Play the sounds"),
                    ("INSTRUMENT SELECT", "Which instrument the 16 lights show while playing"),
                ]);
            });
            section(ui, "Editing", |ui| {
                grid(ui, "h2", &[
                    ("EDIT", "Open the step editor"),
                    ("PANEL", "Switch the knobs to GAIN / PAN / TUNE"),
                    ("AB", "A+B, C+D, E+F, G+H play as one 32-step sequence (edit window)"),
                    ("Right-click A–H", "Export the variation as a MIDI or audio file for your DAW"),
                    ("Right-click a knob", "Learn / Forget MIDI CC (in a DAW)"),
                ]);
            });
            section(ui, "MIDI", |ui| {
                grid(ui, "h3", &[
                    ("Notes", "24–31 A–H · 32 start · 33 stop · 35/36 BD · 37 RS · 38/40 SD · 39 CP"),
                    ("", "41/43 LT · 42/44 CH · 45/47 MT · 46 OH · 48/50 HT · 49 CY · 51/56 CB"),
                    ("", "62 HC · 63 MC · 64 LC · 70 MA · 75 CL"),
                    ("CC", "7 volume · 9 shuffle · 71 accent · 20–29 BD/SD · 46–63 toms/RS/CP/CH · 81–88 OH/CY/CB"),
                ]);
            });
        }
        Popup::SubOut => sub_out_panel(ui, song, host),
        Popup::Trig => trig_panel(ui, song, host),
        Popup::About => {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("LINUX-8080").size(34.0).color(WORDMARK));
                ui.label(egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(GREY_BOX));
                ui.add_space(10.0);
                ui.label("Analog-style rhythm machine: VST3 / CLAP plug-in and stand-alone app.");
                ui.label("Every sound is synthesised in real time; no samples.");
                ui.add_space(8.0);
                ui.weak("Free software under the GNU GPL, version 3 or later. It comes with no warranty.");
                ui.weak("Not made by, or connected with, Roland Corporation.");
                ui.add_space(6.0);
                ui.hyperlink_to("github.com/cp1975-byte/linux-808", "https://github.com/cp1975-byte/linux-808");
            });
        }
    });
    if !open {
        view.popup = None;
    }
}

/// The look of the pop-up windows and their widgets (the panel's greys, its orange as accent).
fn popup_style(ctx: &egui::Context) {
    ctx.style_mut(|st| {
        let v = &mut st.visuals;
        v.window_fill = Color32::from_rgb(30, 31, 32);
        v.panel_fill = Color32::from_rgb(30, 31, 32);
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(78, 80, 82));
        v.window_corner_radius = egui::CornerRadius::same(12);
        v.window_shadow = egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(150) };
        v.popup_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(120) };
        v.selection.bg_fill = CAP.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.0, WORDMARK);
        v.hyperlink_color = WORDMARK;
        v.extreme_bg_color = Color32::from_rgb(14, 14, 14);
        v.override_text_color = None;
        let r = egui::CornerRadius::same(3);
        v.widgets.noninteractive.corner_radius = r;
        v.widgets.inactive.corner_radius = r;
        v.widgets.hovered.corner_radius = r;
        v.widgets.active.corner_radius = r;
        v.widgets.open.corner_radius = r;
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(54, 56, 57);
        v.widgets.inactive.bg_fill = Color32::from_rgb(54, 56, 57);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(70, 72, 73);
        v.widgets.hovered.bg_fill = Color32::from_rgb(70, 72, 73);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, CAP.gamma_multiply(0.8));
        v.widgets.active.weak_bg_fill = CAP.gamma_multiply(0.6);
        v.widgets.active.bg_fill = CAP.gamma_multiply(0.6);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, INK);
        st.spacing.item_spacing = Vec2::new(8.0, 7.0);
        st.spacing.button_padding = Vec2::new(10.0, 4.0);
        st.spacing.interact_size.y = 24.0;
    });
}

/// A pop-up window: the panel dims behind it, it sits in the middle with its own header and close
/// button; Esc or a click outside closes it.
fn popup_frame(ctx: &egui::Context, title: &str, subtitle: &str, width: f32, open: &mut bool, add: impl FnOnce(&mut egui::Ui)) {
    popup_style(ctx);
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("popup-backdrop")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let r = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(130));
        if r.clicked() {
            *open = false;
        }
    });
    let width = width.min(screen.width() - 40.0);
    egui::Window::new(title)
        .id(egui::Id::new(("popup", title)))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .auto_sized()
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(18)))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).size(21.0).strong().color(INK));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, close) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let bg = if close.hovered() { Color32::from_rgb(200, 40, 40) } else { Color32::from_rgb(84, 86, 88) };
                    ui.painter().rect_filled(r, 6.0, bg);
                    let c = r.center();
                    let k = 6.0;
                    let st = Stroke::new(2.0, Color32::from_rgb(240, 240, 240));
                    ui.painter().line_segment([c + Vec2::new(-k, -k), c + Vec2::new(k, k)], st);
                    ui.painter().line_segment([c + Vec2::new(-k, k), c + Vec2::new(k, -k)], st);
                    let close = close.on_hover_text("Close (Esc)");
                    if close.clicked() {
                        *open = false;
                    }
                });
            });
            if !subtitle.is_empty() {
                ui.label(egui::RichText::new(subtitle).color(GREY_DARK));
            }
            let y = ui.cursor().top() + 2.0;
            let x = ui.max_rect().x_range();
            ui.painter().hline(x, y, Stroke::new(2.0, CAP));
            ui.add_space(12.0);
            egui::ScrollArea::vertical().id_salt("popup-scroll").max_height((screen.height() - 150.0).max(200.0)).auto_shrink([false, true]).show(ui, |ui| {
                add(ui);
            });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
    }
}

/// A titled group inside a pop-up window.
fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(title.to_uppercase()).size(11.5).strong().color(WORDMARK));
    egui::Frame::new().fill(Color32::from_rgb(40, 41, 42)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(6.0);
}

/// One line in a section: a name on the left, its controls after it, all lined up.
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(96.0, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(96.0);
            ui.label(egui::RichText::new(label).color(GREY_BOX));
        });
        add(ui);
    });
}

/// ACCENT TRIGGER panel: the machine's accent trigger pulse as a sound and as a MIDI note.
fn trig_panel(ui: &mut egui::Ui, song: &mut Song, host: Host) {
    let t = &mut song.options.trig;
    ui.label("Plays on every step that is lit in the TOTAL ACCENT row (EDIT window).");
    ui.add_space(4.0);
    ui.checkbox(&mut t.on, "Play the trigger pulse as a sound");
    ui.add_enabled_ui(t.on, |ui| {
        ui.horizontal(|ui| {
            ui.label("Level");
            ui.add(egui::Slider::new(&mut t.level, 0.0..=1.0).show_value(false));
            ui.add_space(12.0);
            ui.label("Tone: click");
            ui.add(egui::Slider::new(&mut t.tone, 0.0..=1.0).show_value(false));
            ui.label("zap");
        });
        if let Host::Plugin = host {
            ui.checkbox(&mut t.sub, "Play from its own output (Sub 12) instead of the main mix");
        }
    });
    if let Host::Plugin = host {
        ui.separator();
        ui.checkbox(&mut t.midi, "Send a MIDI note on every accent").on_hover_text("Route the plug-in's MIDI output to another instrument in your DAW");
        ui.add_enabled_ui(t.midi, |ui| {
            ui.horizontal(|ui| {
                ui.label("Note number");
                ui.add(egui::DragValue::new(&mut t.note).range(0..=127));
            });
        });
    }
    ui.separator();
    ui.weak("To hear the trigger without louder drums, light the ACCENT steps and turn the ACCENT knob down.");
}

/// SUB OUTPUT panel (as in the original): one button per instrument, in output order. A lit button
/// takes the sound off the main output and plays it from its own stereo output (Sub 1–11).
fn sub_out_panel(ui: &mut egui::Ui, song: &mut Song, host: Host) {
    let plugin = matches!(host, Host::Plugin);
    if song.options.sub_out.len() < INSTS {
        song.options.sub_out.resize(INSTS, false);
    }
    let mut order: Vec<usize> = (0..INSTS).collect();
    order.sort_by_key(|&i| SUB_OF[i]);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for &i in &order {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(78.0, 92.0), if plugin { Sense::click() } else { Sense::hover() });
            let on = song.options.sub(i);
            let p = ui.painter();
            p.rect_filled(rect, 4.0, Color32::from_gray(0x20));
            p.text(rect.center_top() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, long_name(&song.kit, i), FontId::proportional(10.5), Color32::from_gray(210));
            let b = Rect::from_center_size(rect.center(), Vec2::new(48.0, 44.0));
            let (fill, edge) = if on { (Color32::from_rgb(232, 48, 64), Color32::from_rgb(255, 120, 130)) } else { (Color32::from_gray(150), Color32::from_gray(200)) };
            let fill = if resp.hovered() && plugin { fill.gamma_multiply(1.12) } else { fill };
            p.rect_filled(b, 4.0, fill);
            p.rect_stroke(b, 4.0, Stroke::new(1.5_f32, edge), StrokeKind::Inside);
            let out = if on { format!("SUB {}", SUB_OF[i] + 1) } else { "MAIN".to_string() };
            p.text(rect.center_bottom() - Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, out, FontId::proportional(11.0), if on { Color32::from_rgb(255, 120, 110) } else { Color32::from_gray(170) });
            if resp.clicked() {
                song.options.sub_out[i] = !on;
            }
            resp.on_hover_text(format!("{}: {}", long_name(&song.kit, i), if on { format!("own output Sub {} (click for the main output)", SUB_OF[i] + 1) } else { format!("main output (click for its own output Sub {})", SUB_OF[i] + 1) }));
        }
    });
    ui.add_space(4.0);
    if plugin {
        ui.horizontal(|ui| {
            if ui.button("All to their own outputs").clicked() {
                song.options.sub_out = vec![true; INSTS];
            }
            if ui.button("All to the main output").clicked() {
                song.options.sub_out = vec![false; INSTS];
            }
        });
        ui.label("Lit = the sound leaves the main output and plays from its own stereo output.");
        ui.label("In your DAW: outputs 1-2 are the main mix, Sub 1 is outputs 3-4, Sub 2 is 5-6 … Sub 11 is 23-24. Sub 12 (25-26) is the Accent Trigger.");
        ui.weak("The DAW must load the plug-in with its \"Multi-out\" layout (most do this by themselves).");
    } else {
        ui.label("Separate outputs only exist when LINUX-8080 runs inside your DAW (VST3 or CLAP).");
        ui.label("The stand-alone app plays every sound through the main output.");
    }
}

/// Put a bank (loaded, imported or built in) into memory.
fn apply_bank(song: &mut Song, b: export::Bank) {
    song.patterns = b.patterns;
    song.kits = b.kits;
    song.normalize();
    song.kit_index = 0;
    song.kit = song.kits[0].clone();
    song.pattern = 0;
    song.bank = b.name;
    song.pattern_settings();
}

/// Every bank BANK ◀ ▶ steps through: the built-in ones, then the saved ones.
#[derive(Clone, Copy)]
enum BankSrc {
    Factory(usize),
    Own(usize),
    Saved,
}

fn bank_choices() -> Vec<(String, BankSrc)> {
    let mut v: Vec<(String, BankSrc)> = crate::engine::FACTORY_BANKS.iter().enumerate().map(|(i, (n, _))| (n.to_string(), BankSrc::Factory(i))).collect();
    v.extend(crate::engine::OWN_BANKS.iter().enumerate().map(|(i, (n, _))| (n.to_string(), BankSrc::Own(i))));
    v.extend(export::list_banks().into_iter().map(|n| (n, BankSrc::Saved)));
    v
}

/// Load a bank by its place in [`bank_choices`].
fn load_choice(song: &mut Song, choice: &(String, BankSrc)) -> Result<(), String> {
    match choice.1 {
        BankSrc::Factory(0) => {
            // the preset bank as it starts: with LINUX-8080's own patterns and kits after it
            let f = Song::default();
            apply_bank(song, export::Bank { name: choice.0.clone(), patterns: f.patterns, kits: f.kits });
        }
        BankSrc::Factory(i) => song.load_factory_bank(i),
        BankSrc::Own(i) => song.load_own_bank(i),
        BankSrc::Saved => apply_bank(song, export::load_bank(&choice.0)?),
    }
    Ok(())
}

/// Start the desktop's file chooser for BANK Import (export = false) or Export (export = true).
fn start_picker(view: &mut View, export: bool, suggested: String) {
    if view.picker.is_some() {
        return;
    }
    let slot = Arc::new(Mutex::new(None));
    let out = slot.clone();
    std::thread::spawn(move || {
        let r = export::pick_file(export, &suggested);
        if let Ok(mut o) = out.lock() {
            *o = Some(r);
        }
    });
    view.picker = Some((export, slot));
}

/// When the file chooser answers: import or export the bank.
fn picker_result(ctx: &egui::Context, song: &mut Song, view: &mut View) {
    let Some((export_mode, slot)) = view.picker.clone() else { return };
    let answer = slot.lock().ok().and_then(|mut o| o.take());
    let Some(answer) = answer else {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        return;
    };
    view.picker = None;
    let now = ctx.input(|i| i.time);
    let text = match answer {
        Err(_) => {
            export::open_folder(&export::bank_dir());
            "No file chooser on this computer: put bank files (.bin from the original, or .l808bank) in the Banks folder that just opened; they appear under Load…".to_string()
        }
        Ok(None) => return,
        Ok(Some(path)) if export_mode => {
            let path = if path.extension().is_none() { path.with_extension("l808bank") } else { path };
            let name = if view.bank_name.trim().is_empty() { song.bank.clone() } else { view.bank_name.trim().to_string() };
            match export::export_bank_file(song, &name, &path) {
                Ok(()) => format!("Bank exported: {}", path.display()),
                Err(e) => format!("Could not export the bank: {e}"),
            }
        }
        Ok(Some(path)) => match export::import_bank_file(&path) {
            Ok(b) => {
                let n = b.patterns.iter().filter(|p| !p.name.starts_with("Pattern ")).count();
                let k = b.kits.iter().filter(|k| !k.name.starts_with("Kit ")).count();
                apply_bank(song, b);
                view.bank_name = song.bank.clone();
                format!("Bank \"{}\" imported: {n} patterns, {k} kits (Save keeps it in your banks)", song.bank)
            }
            Err(e) => format!("Could not import {}: {e}", path.display()),
        },
    };
    view.msg = Some((text, now));
}

/// BANK: all patterns and kits as one file in ~/LINUX-8080/Banks (manual p.9–10: NEW / LOAD / SAVE / DELETE).
fn bank_row(ui: &mut egui::Ui, song: &mut Song, view: &mut View) {
    if view.bank_name.is_empty() {
        view.bank_name = song.bank.clone();
    }
    ui.horizontal(|ui| {
        ui.strong("BANK");
        // ◀ ▶: step through the banks (as the original's BANK arrows)
        for (label, step) in [("◀", -1i32), ("▶", 1)] {
            if ui.small_button(label).on_hover_text(if step < 0 { "Previous bank" } else { "Next bank" }).clicked() {
                let all = bank_choices();
                if !all.is_empty() {
                    let cur = all.iter().position(|(n, _)| *n == song.bank);
                    let next = match cur {
                        Some(c) => (c as i32 + step).rem_euclid(all.len() as i32) as usize,
                        None => 0,
                    };
                    match load_choice(song, &all[next]) {
                        Ok(()) => {
                            song.bank = all[next].0.clone();
                            view.bank_name = song.bank.clone();
                            view.say(ui, format!("Bank \"{}\"", song.bank));
                        }
                        Err(e) => view.say(ui, format!("Could not load the bank: {e}")),
                    }
                }
            }
            if step < 0 {
                ui.add(egui::TextEdit::singleline(&mut view.bank_name).char_limit(24).desired_width(140.0));
            }
        }
        if ui.button("Save").on_hover_text("Save all patterns and kits as a bank file").clicked() {
            let name = view.bank_name.trim().to_string();
            if name.is_empty() {
                view.say(ui, "Type a bank name first");
            } else {
                match export::save_bank(song, &name) {
                    Ok(p) => {
                        song.bank = name;
                        view.say(ui, format!("Bank saved: {}", p.display()));
                    }
                    Err(e) => view.say(ui, format!("Could not save the bank: {e}")),
                }
            }
        }
        egui::ComboBox::from_id_salt("loadbank").selected_text("Load…").width(90.0).height(420.0).show_ui(ui, |ui| {
            if !crate::engine::FACTORY_BANKS.is_empty() {
                ui.weak("The original's banks:");
            }
            for (i, (name, _)) in crate::engine::FACTORY_BANKS.iter().enumerate() {
                if ui.selectable_label(song.bank == *name, *name).clicked() {
                    if i == 0 {
                        // the preset bank as it starts: with LINUX-8080's own patterns and kits after it
                        let f = Song::default();
                        song.patterns = f.patterns;
                        song.kits = f.kits;
                        song.kit_index = 0;
                        song.kit = song.kits[0].clone();
                        song.pattern = 0;
                        song.bank = name.to_string();
                        song.pattern_settings();
                    } else {
                        song.load_factory_bank(i);
                    }
                    view.bank_name = song.bank.clone();
                    view.say(ui, format!("Bank \"{name}\" loaded: {} patterns, {} kits", song.patterns.iter().filter(|p| p.tempo.is_some()).count(), song.kits.iter().filter(|k| !k.name.starts_with("Kit ")).count()));
                }
            }
            if !crate::engine::FACTORY_BANKS.is_empty() {
                ui.separator();
            }
            ui.weak("LINUX-8080's own banks:");
            for (i, (name, _)) in crate::engine::OWN_BANKS.iter().enumerate() {
                if ui.selectable_label(song.bank == *name, *name).clicked() {
                    song.load_own_bank(i);
                    view.bank_name = song.bank.clone();
                    view.say(ui, format!("Bank \"{name}\" loaded"));
                }
            }
            ui.separator();
            let bins = export::list_original_bank_files();
            if !bins.is_empty() {
                ui.weak("Bank files from the original (in the Banks folder):");
                for path in bins {
                    let label = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?").trim_start_matches('~').to_string();
                    if ui.selectable_label(song.bank == label, &label).clicked() {
                        match export::import_bank_file(&path) {
                            Ok(b) => {
                                apply_bank(song, b);
                                view.bank_name = song.bank.clone();
                                view.say(ui, format!("Bank \"{}\" loaded", song.bank));
                            }
                            Err(e) => view.say(ui, format!("Could not load {label}: {e}")),
                        }
                    }
                }
                ui.separator();
            }
            ui.weak("Your saved banks:");
            let banks = export::list_banks();
            if banks.is_empty() {
                ui.label("No saved banks yet");
            }
            for name in banks {
                if ui.selectable_label(false, &name).clicked() {
                    match export::load_bank(&name) {
                        Ok(b) => {
                            song.patterns = b.patterns;
                            song.kits = b.kits;
                            song.normalize();
                            song.kit = song.kits[song.kit_index].clone();
                            song.bank = b.name.clone();
                            view.bank_name = b.name;
                            view.say(ui, "Bank loaded");
                        }
                        Err(e) => view.say(ui, format!("Could not load the bank: {e}")),
                    }
                }
            }
        });
        if ui.button("New").on_hover_text("Start a new, empty bank").clicked() {
            view.confirm = Some("new");
        }
        if ui.button("Delete").on_hover_text("Delete the saved bank file with this name").clicked() {
            view.confirm = Some("delete");
        }
        if ui.button("Import…").on_hover_text("Load a bank file from anywhere: one exported from LINUX-8080, or a .bin bank saved by the original plug-in").clicked() {
            start_picker(view, false, String::new());
        }
        if ui.button("Export…").on_hover_text("Save the current patterns and kits as a bank file anywhere (to share or back up)").clicked() {
            let name = if view.bank_name.trim().is_empty() { song.bank.clone() } else { view.bank_name.trim().to_string() };
            start_picker(view, true, format!("{name}.l808bank"));
        }
        if ui.button("Folder").clicked() {
            export::open_folder(&export::bank_dir());
        }
    });
    if let Some(what) = view.confirm {
        ui.horizontal(|ui| {
            let q = if what == "new" {
                "Start a new empty bank? Unsaved patterns and kits are lost.".to_string()
            } else {
                format!("Delete the bank file \"{}\"?", view.bank_name.trim())
            };
            ui.colored_label(STEP_2, q);
            if ui.button("OK").clicked() {
                if what == "new" {
                    song.patterns = (0..PATTERNS).map(|i| Pattern::new(&format!("Pattern {:02}", i + 1))).collect();
                    song.kits = preset_kits();
                    song.kit_index = 0;
                    song.kit = song.kits[0].clone();
                    song.pattern = 0;
                    song.bank = "New Bank".into();
                    view.bank_name = song.bank.clone();
                    view.say(ui, "New bank");
                } else {
                    match export::delete_bank(view.bank_name.trim()) {
                        Ok(()) => view.say(ui, "Bank file deleted"),
                        Err(e) => view.say(ui, format!("Could not delete: {e}")),
                    }
                }
                view.confirm = None;
            }
            if ui.button("Cancel").clicked() {
                view.confirm = None;
            }
        });
    }
}

/// Copy the plug-in next to this program into the standard Linux plug-in folders
/// (~/.vst3 and ~/.clap), where DAWs look for them.
#[cfg(not(windows))]
pub fn install_plugin() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("no program folder")?;
    let mut so = dir.join("liblinux808.so");
    if !so.exists() {
        so = dir.join("LINUX-8080.clap");
    }
    if !so.exists() {
        return Err(format!("the plug-in file {} was not found", so.display()));
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").ok_or("no home folder")?);
    let clap_dir = home.join(".clap");
    std::fs::create_dir_all(&clap_dir).map_err(|e| e.to_string())?;
    std::fs::copy(&so, clap_dir.join("LINUX-8080.clap")).map_err(|e| e.to_string())?;
    let vst_dir = home.join(".vst3").join("LINUX-8080.vst3").join("Contents").join("x86_64-linux");
    std::fs::create_dir_all(&vst_dir).map_err(|e| e.to_string())?;
    std::fs::copy(&so, vst_dir.join("LINUX-8080.so")).map_err(|e| e.to_string())?;
    // Earlier copies of this plug-in, under its old names (RITMO-80, then LINUX-808 before 0.10.6):
    // take those out so the DAW doesn't list it twice. The plug-in IDs are unchanged, so projects
    // saved with the old name open with this one.
    for old in ["RITMO-80", "LINUX-808"] {
        let _ = std::fs::remove_file(clap_dir.join(format!("{old}.clap")));
        let _ = std::fs::remove_dir_all(home.join(".vst3").join(format!("{old}.vst3")));
    }
    Ok("Installed. Rescan plug-ins in your DAW and look for LINUX-8080.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Song;

    /// Click at a point given in panel units (main window, 1200×705 points ⇒ scale 0.75).
    fn click(ctx: &egui::Context, engine: &Arc<Mutex<Engine>>, view: &mut View, x: f32, y: f32) {
        let pos = Pos2::new(x * 0.75, y * 0.75);
        // the edit window is taller (1214 units), at the same 0.75 scale
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, if view.edit_open { 910.5 } else { 705.0 }));
        let frames: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
            vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
            vec![],
        ];
        for events in frames {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| draw(ctx, engine, view, Host::Plugin));
        }
    }

    /// Run frames with the given events (stand-alone, own tempo).
    fn frames(ctx: &egui::Context, engine: &Arc<Mutex<Engine>>, view: &mut View, frames: Vec<Vec<egui::Event>>) {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 705.0));
        for events in frames {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| draw(ctx, engine, view, Host::Standalone { sound: None }));
        }
    }

    fn key(k: egui::Key) -> egui::Event {
        egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
    }

    /// The typed-tempo box closes with Enter, with ✓, by clicking elsewhere (keeping the value) and
    /// with Esc (cancelling); a word that isn't a number closes it and leaves the tempo alone.
    #[test]
    fn tempo_box_always_closes() {
        let away = Pos2::new(900.0 * 0.75, 600.0 * 0.75);
        let ok = Pos2::new(291.0 * 0.75, 165.0 * 0.75);
        let press = |p: Pos2| vec![
            vec![egui::Event::PointerMoved(p)],
            vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
            vec![egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
            vec![],
        ];
        let cases: Vec<(&str, Vec<Vec<egui::Event>>, f32)> = vec![
            ("133", vec![vec![], vec![key(egui::Key::Enter)], vec![]], 133.0),
            ("140.5", press(away), 140.5),
            ("98", press(ok), 98.0),
            ("150", vec![vec![], vec![key(egui::Key::Escape)], vec![]], 120.0),
            ("fast", vec![vec![], vec![key(egui::Key::Enter)], vec![]], 120.0),
        ];
        for (typed, events, expect) in cases {
            let ctx = egui::Context::default();
            let mut song = Song::default();
            song.tempo = 120.0;
            let engine = Arc::new(Mutex::new(Engine::new(song, 44_100.0)));
            let mut view = View::default();
            view.tempo_text = Some(typed.to_string());
            view.tempo_focus = true;
            frames(&ctx, &engine, &mut view, events);
            assert!(view.tempo_text.is_none(), "box still open after typing {typed}");
            assert_eq!(engine.lock().unwrap().song.tempo, expect, "typed {typed}");
        }
    }

    #[test]
    fn list_button_opens_the_list() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        click(&ctx, &engine, &mut view, 84.5, 156.0);
        assert!(view.popup == Some(Popup::List), "LIST did not open the list");
    }

    #[test]
    fn label_and_displays_open_the_list() {
        for (x, y) in [(85.0, 177.0), (250.0, 219.0), (250.0, 264.0)] {
            let ctx = egui::Context::default();
            let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
            let mut view = View::default();
            click(&ctx, &engine, &mut view, x, y);
            assert!(view.popup == Some(Popup::List), "click at {x},{y} did not open the list");
        }
    }

    #[test]
    fn kit_arrows_change_kit() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        click(&ctx, &engine, &mut view, 430.0, 259.0);
        let e = engine.lock().unwrap();
        assert_eq!(e.song.kit_index, 1);
        assert_eq!(e.song.kit.name, e.song.kits[1].name);
    }

    /// TEMPO ▶ / ◀ change the BPM when LINUX-8080 keeps its own tempo; with Position Lock to DAW on,
    /// the DAW's tempo rules and the buttons leave it alone.
    #[test]
    fn tempo_buttons() {
        for (lock, expect) in [(false, 121.0), (true, 120.0)] {
            let ctx = egui::Context::default();
            let mut song = Song::default();
            song.tempo = 120.0;
            song.daw_lock = lock;
            let engine = Arc::new(Mutex::new(Engine::new(song, 44_100.0)));
            let mut view = View::default();
            click(&ctx, &engine, &mut view, 430.0, 155.0);
            assert_eq!(engine.lock().unwrap().song.tempo, expect, "lock {lock}");
            click(&ctx, &engine, &mut view, 401.0, 155.0);
            assert_eq!(engine.lock().unwrap().song.tempo, 120.0, "◀ back, lock {lock}");
        }
    }

    /// SUB OUTPUT panel: in a DAW the first button (BASS DRUM, Sub 1) switches the bass drum to its own
    /// output and back; the stand-alone app has no sub outputs, so nothing changes there.
    #[test]
    fn sub_out_panel_buttons() {
        for (host, expect) in [(Host::Plugin, true), (Host::Standalone { sound: None }, false)] {
            let ctx = egui::Context::default();
            let mut song = Song::default();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 400.0));
            let pos = Pos2::new(47.0, 80.0);
            let frames = vec![
                vec![egui::Event::PointerMoved(pos)],
                vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
                vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }],
                vec![],
            ];
            for events in frames {
                let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| sub_out_panel(ui, &mut song, host));
                });
            }
            assert_eq!(song.options.sub(0), expect, "BD sub output after a click");
            assert!((1..INSTS).all(|i| !song.options.sub(i)), "only BD should change");
        }
    }

    /// Drag vertically from (x, y) in panel units.
    fn drag(ctx: &egui::Context, engine: &Arc<Mutex<Engine>>, view: &mut View, x: f32, y: f32, dy: f32) {
        let pos = Pos2::new(x * 0.75, y * 0.75);
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 705.0));
        let mut frames: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(pos)],
            vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }],
        ];
        for i in 1..=6 {
            frames.push(vec![egui::Event::PointerMoved(pos + Vec2::new(0.0, dy * i as f32 / 6.0))]);
        }
        let end = pos + Vec2::new(0.0, dy);
        frames.push(vec![egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
        frames.push(vec![]);
        for events in frames {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| draw(ctx, engine, view, Host::Plugin));
        }
    }

    /// Every knob turns, in the normal view and in the PANEL (GAIN / PAN / TUNE) view.
    #[test]
    fn every_knob_turns_in_both_views() {
        for panel in [false, true] {
            for col in 1..12 {
                let t = col - 1;
                let rows = if panel { 3 } else { 1 + main_knobs(t).len() };
                for i in 0..rows {
                    let ctx = egui::Context::default();
                    let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
                    let mut view = View::default();
                    view.panel_view = panel;
                    let before = engine.lock().unwrap().song.kit.params[t];
                    let cx = 458.0 + col as f32 * 91.0 + 46.0;
                    let cy = 148.0 + i as f32 * 104.0 + 42.0;
                    drag(&ctx, &engine, &mut view, cx, cy, -60.0);
                    let after = engine.lock().unwrap().song.kit.params[t];
                    assert!(before != after, "panel={panel} column {col} row {i} did not turn");
                }
            }
        }
    }

    /// PANEL view: the TUNE knobs of LT/MT/HT/RS/CP turn over their whole area
    /// (the sound switches used to sit on top of them and catch the mouse).
    #[test]
    fn panel_tune_knobs_are_not_covered() {
        for t in 2..=6 {
            let cx = 458.0 + (t + 1) as f32 * 91.0 + 46.0;
            for dy in [0.0, 15.0, 25.0] {
                let ctx = egui::Context::default();
                let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
                let mut view = View::default();
                view.panel_view = true;
                let before = engine.lock().unwrap().song.clone();
                drag(&ctx, &engine, &mut view, cx, 398.0 + dy, -80.0);
                let e = engine.lock().unwrap();
                assert!(e.song.kit.params[t].tune > before.kit.params[t].tune, "TUNE {t} at +{dy} did not turn");
                assert_eq!(e.song.kit.conga, before.kit.conga);
                assert_eq!(e.song.kit.claves, before.kit.claves);
                assert_eq!(e.song.kit.maracas, before.kit.maracas);
            }
        }
    }

    #[test]
    fn panel_button_works_in_the_edit_window() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        view.edit_open = true;
        click(&ctx, &engine, &mut view, 1258.0, 610.0 + 38.0);
        assert!(view.panel_view, "PANEL in the edit window did not switch");
        click(&ctx, &engine, &mut view, 1258.0, 610.0 + 38.0);
        assert!(!view.panel_view);
    }

    #[test]
    fn ab_button_pairs_the_variations() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        view.edit_open = true;
        click(&ctx, &engine, &mut view, 353.0, 610.0 + 82.0);
        {
            let e = engine.lock().unwrap();
            assert!(e.song.patterns[0].ab, "AB did not switch on");
            assert_eq!(e.play_vars, vec![0, 1]);
        }
        // the 32-step grid: step 17 of BASS DRUM is step 1 of variation B
        let pitch = 63.9 / 2.0;
        let x = 535.0 + 16.0 * pitch + 5.0 + 5.0;
        let y = 610.0 + 140.0 + 11.0 * 35.0 + 13.0;
        let was = engine.lock().unwrap().song.patterns[0].vars[1].tracks[0].steps[0].on;
        click(&ctx, &engine, &mut view, x, y);
        let e = engine.lock().unwrap();
        assert_ne!(e.song.patterns[0].vars[1].tracks[0].steps[0].on, was, "step 17 did not toggle B step 1");
    }

    /// The plug-in's Option menu (MIDI mapping, sub outputs) draws without trouble, in both layouts.
    #[test]
    fn option_menu_and_compact_layout() {
        for compact in [false, true] {
            let ctx = egui::Context::default();
            let mut song = Song::default();
            song.options.compact = compact;
            let engine = Arc::new(Mutex::new(Engine::new(song, 44_100.0)));
            let mut view = View::default();
            view.open_options();
            click(&ctx, &engine, &mut view, 5.0, 5.0);
            assert!(view.popup == Some(Popup::Option));
        }
    }

    #[test]
    fn option_button_works_in_the_edit_window() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        view.edit_open = true;
        click(&ctx, &engine, &mut view, 1268.0, 610.0 + 87.0);
        assert!(view.popup == Some(Popup::Option), "OPTION in the edit window did not open the menu");
    }

    /// In the plug-in, the OUT button of a row sends that instrument to its own output and back.
    #[test]
    fn out_button_routes_an_instrument() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        view.edit_open = true;
        // BASS DRUM row is the last one
        let y = 610.0 + 140.0 + 11.0 * 35.0 + 13.0;
        click(&ctx, &engine, &mut view, 326.0, y);
        assert!(engine.lock().unwrap().song.options.sub(0), "BD did not go to its own output");
        click(&ctx, &engine, &mut view, 326.0, y);
        assert!(!engine.lock().unwrap().song.options.sub(0));
    }

    #[test]
    fn readouts_match_the_original() {
        assert_eq!(readout("GAIN", 128.0 / 255.0), "0");
        assert_eq!(readout("GAIN", 1.0), "127");
        assert_eq!(readout("GAIN", 0.0), "-128");
        assert_eq!(readout("PAN", 0.0), "L128");
        assert_eq!(readout("PAN", 128.0 / 255.0), "0");
        assert_eq!(readout("PAN", 1.0), "127R");
    }

    /// The PLAY strip of the edit window changes the playing variation and the pattern.
    #[test]
    fn play_strip_in_the_edit_window() {
        let ctx = egui::Context::default();
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        let mut view = View::default();
        view.edit_open = true;
        // C
        click(&ctx, &engine, &mut view, 590.0 + 2.0 * 38.0 + 16.0, 610.0 + 87.0);
        assert_eq!(engine.lock().unwrap().play_vars, vec![2]);
        // next pattern
        click(&ctx, &engine, &mut view, 1191.0, 610.0 + 87.0);
        assert_eq!(engine.lock().unwrap().song.pattern, 1);
    }
}

