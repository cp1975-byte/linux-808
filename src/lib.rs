//! LINUX-8080 as a VST3 / CLAP instrument plug-in.

pub mod bankfile;
pub mod circuit;
pub mod engine;
pub mod export;
pub mod synth;
pub mod trig;
pub mod ui;

use engine::{Engine, Song};
use nih_plug::params::persist::PersistentField;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, resizable_window::ResizableWindow, EguiState};
use std::sync::{Arc, Mutex};

/// MIDI note → instrument (from the original's note table).
pub fn note_to_inst(note: u8) -> Option<usize> {
    Some(match note {
        35 | 36 => 0,
        38 | 40 => 1,
        41 | 43 | 64 => 2,
        45 | 47 | 63 => 3,
        48 | 50 | 62 => 4,
        37 | 75 => 5,
        39 | 70 => 6,
        51 | 56 => 7,
        49 => 8,
        46 => 9,
        42 | 44 => 10,
        _ => return None,
    })
}

/// A MIDI note-on, the same in the plug-in and the stand-alone app: 24–31 pick variation A–H,
/// 32 starts, 33 stops, the drum notes play the instruments.
pub fn midi_note_on(e: &mut Engine, note: u8, velocity: f32) {
    match note {
        24..=31 => e.select_vars(vec![(note - 24) as usize], true),
        32 => e.start(),
        33 => e.stop(),
        _ => {
            if let Some(i) = note_to_inst(note) {
                // velocity 100 ≈ a normal step; louder notes push towards accent
                e.hit(i, (velocity * 127.0 / 100.0).clamp(0.05, 1.5));
            }
        }
    }
}

/// MIDI CC → knob, through the song's CC map (default: the original's CC table).
pub use engine::apply_cc;

/// Saves the patterns and kit inside the DAW project.
pub struct SongStore(Arc<Mutex<Engine>>);

impl<'a> PersistentField<'a, Song> for SongStore {
    fn set(&self, new_value: Song) {
        if let Ok(mut e) = self.0.lock() {
            let mut s = new_value;
            s.normalize();
            e.song = s;
        }
    }
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Song) -> R,
    {
        let e = self.0.lock().unwrap();
        f(&e.song)
    }
}

#[derive(Params)]
pub struct RitmoParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
    #[persist = "song"]
    song: SongStore,
}

pub struct Ritmo80 {
    params: Arc<RitmoParams>,
    engine: Arc<Mutex<Engine>>,
    /// MIDI CTRL Output: the last value sent on each CC.
    cc_sent: [u8; 128],
}

impl Default for Ritmo80 {
    fn default() -> Self {
        let engine = Arc::new(Mutex::new(Engine::new(Song::default(), 44_100.0)));
        Self {
            params: Arc::new(RitmoParams { editor_state: EguiState::from_size(1200, 705), song: SongStore(engine.clone()) }),
            engine,
            cc_sent: [255; 128],
        }
    }
}

impl Plugin for Ritmo80 {
    const NAME: &'static str = "LINUX-8080";
    const VENDOR: &'static str = "Craft Anything";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    // First layout: main mix + 11 stereo sub outputs (manual p.8, DAW multi-out). Second: main mix only.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            aux_output_ports: &[new_nonzero_u32(2); 12],
            names: PortNames {
                layout: Some("Multi-out"),
                main_input: None,
                main_output: Some("Main Out (Mix)"),
                aux_inputs: &[],
                aux_outputs: &[
                    "Sub 1 Bass Drum",
                    "Sub 2 Snare Drum",
                    "Sub 3 Low Tom-Conga",
                    "Sub 4 Mid Tom-Conga",
                    "Sub 5 Hi Tom-Conga",
                    "Sub 6 Rim Shot-Claves",
                    "Sub 7 Hand Clap-Maracas",
                    "Sub 8 Closed Hihat",
                    "Sub 9 Open Hihat",
                    "Sub 10 Cymbal",
                    "Sub 11 Cowbell",
                    "Sub 12 Accent Trigger",
                ],
            },
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: None,
            main_output_channels: NonZeroU32::new(2),
            names: PortNames {
                layout: Some("Stereo"),
                main_input: None,
                main_output: Some("Main Out (Mix)"),
                aux_inputs: &[],
                aux_outputs: &[],
            },
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        let engine = self.engine.clone();
        let state = self.params.editor_state.clone();
        create_egui_editor(
            self.params.editor_state.clone(),
            ui::View::default(),
            |ctx, _| {
                let mut style = (*ctx.style()).clone();
                style.visuals = nih_plug_egui::egui::Visuals::dark();
                ctx.set_style(style);
            },
            move |ctx, _setter, view| {
                ResizableWindow::new("linux808").min_size([600.0, 360.0]).show(ctx, state.as_ref(), |ui| {
                    ui::draw_in(ui, &engine, view, ui::Host::Plugin);
                });
            },
        )
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        if let Ok(mut e) = self.engine.lock() {
            e.set_sample_rate(config.sample_rate);
        }
        true
    }

    fn process(&mut self, buffer: &mut Buffer, aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let t = context.transport();
        let host = if t.playing { t.pos_beats().zip(t.tempo) } else { None };
        let tempo = t.tempo;
        let n = buffer.samples();
        let out = buffer.as_slice();
        let (left, rest) = out.split_at_mut(1);
        let left = &mut *left[0];
        let right = &mut *rest[0];

        let mut e = match self.engine.lock() {
            Ok(e) => e,
            Err(_) => return ProcessStatus::Normal,
        };
        e.set_host(host, tempo);
        // knob CCs carry timing 0, so they go out before any trigger note of this block
        if e.song.options.midi_ctrl_out {
            let sent = &mut self.cc_sent;
            engine::cc_out(&mut e.song, sent, |cc, v| {
                context.send_event(NoteEvent::MidiCC { timing: 0, channel: 0, cc, value: v as f32 / 127.0 });
            });
        }

        let mut pos = 0usize;
        let mut next = context.next_event();
        while pos < n {
            // handle events due now
            while let Some(ev) = next {
                if (ev.timing() as usize) > pos {
                    break;
                }
                match ev {
                    NoteEvent::NoteOn { note, velocity, .. } => midi_note_on(&mut e, note, velocity),
                    NoteEvent::MidiCC { cc, value, .. } => {
                        if let Some(key) = e.learn.take() {
                            // MIDI Learn: one CC per knob, and this CC now drives only this knob
                            e.song.cc_map.retain(|l| l.ctl != key && l.cc != cc);
                            e.song.cc_map.push(engine::CcLink { cc, ctl: key });
                        }
                        if !e.song.options.midi_ctrl_in_off {
                            apply_cc(&mut e.song, cc, value);
                        }
                        // a knob moved by the DAW isn't echoed back by MIDI CTRL Output
                        self.cc_sent[(cc & 127) as usize] = (value.clamp(0.0, 1.0) * 127.0).round() as u8;
                    }
                    _ => {}
                }
                next = context.next_event();
            }
            let end = match next {
                Some(ev) => (ev.timing() as usize).clamp(pos + 1, n),
                None => n,
            };
            let multi = aux.outputs.len() >= 12 && aux.outputs.iter().all(|b| b.channels() >= 2 && b.samples() >= end);
            if multi {
                let mut it = aux.outputs.iter_mut();
                let mut subs: [(&mut [f32], &mut [f32]); 12] = std::array::from_fn(|_| {
                    let b = it.next().unwrap();
                    let ch = b.as_slice();
                    let (l, r) = ch.split_at_mut(1);
                    (&mut l[0][pos..end], &mut r[0][pos..end])
                });
                e.render(&mut left[pos..end], &mut right[pos..end], &mut subs);
            } else {
                e.render(&mut left[pos..end], &mut right[pos..end], &mut []);
            }
            // ACCENT trigger as MIDI notes, for other instruments
            for &(frame, note, on) in &e.trig_events {
                let timing = pos as u32 + frame;
                context.send_event(if on {
                    NoteEvent::NoteOn { timing, voice_id: None, channel: 0, note, velocity: 1.0 }
                } else {
                    NoteEvent::NoteOff { timing, voice_id: None, channel: 0, note, velocity: 0.0 }
                });
            }
            pos = end;
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Ritmo80 {
    const CLAP_ID: &'static str = "com.craft-anything.linux808";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Analog-style rhythm machine");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::DrumMachine, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for Ritmo80 {
    const VST3_CLASS_ID: [u8; 16] = *b"Linux808DrumMchn";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum];
}

nih_export_clap!(Ritmo80);
nih_export_vst3!(Ritmo80);
