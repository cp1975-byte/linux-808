//! MIDI input for the stand-alone app (the original stand-alone's "MIDI Input" setting).
//! Uses the ALSA sequencer, loaded when the program starts (no build-time dependency). LINUX-8080
//! appears as a MIDI client with one input port and connects itself to the chosen device (or to
//! every device); devices plugged in later are picked up within two seconds.

use libloading::{Library, Symbol};
use linux808::engine::Engine;
use std::collections::BTreeSet;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seq = *mut c_void;

const OPEN_INPUT: c_int = 2;
const NONBLOCK: c_int = 1;
const CAP_READ: c_uint = 1 << 0;
const CAP_WRITE: c_uint = 1 << 1;
const CAP_SUBS_READ: c_uint = 1 << 5;
const CAP_SUBS_WRITE: c_uint = 1 << 6;
const TYPE_MIDI_GENERIC: c_uint = 1 << 1;
const TYPE_APPLICATION: c_uint = 1 << 20;
const EV_NOTEON: u8 = 6;
const EV_CONTROLLER: u8 = 10;

struct Alsa {
    _lib: Library,
    seq: Seq,
    me: c_int,
    port: c_int,
    event_input: unsafe extern "C" fn(Seq, *mut *mut u8) -> c_int,
    connect_from: unsafe extern "C" fn(Seq, c_int, c_int, c_int) -> c_int,
    disconnect_from: unsafe extern "C" fn(Seq, c_int, c_int, c_int) -> c_int,
    cinfo: *mut c_void,
    pinfo: *mut c_void,
    cinfo_set_client: unsafe extern "C" fn(*mut c_void, c_int),
    query_next_client: unsafe extern "C" fn(Seq, *mut c_void) -> c_int,
    cinfo_get_client: unsafe extern "C" fn(*const c_void) -> c_int,
    cinfo_get_name: unsafe extern "C" fn(*const c_void) -> *const c_char,
    pinfo_set_client: unsafe extern "C" fn(*mut c_void, c_int),
    pinfo_set_port: unsafe extern "C" fn(*mut c_void, c_int),
    query_next_port: unsafe extern "C" fn(Seq, *mut c_void) -> c_int,
    pinfo_get_port: unsafe extern "C" fn(*const c_void) -> c_int,
    pinfo_get_capability: unsafe extern "C" fn(*const c_void) -> c_uint,
    pinfo_get_name: unsafe extern "C" fn(*const c_void) -> *const c_char,
}

/// A MIDI device port: (client, port) and its name "Device: Port".
type Device = ((c_int, c_int), String);

impl Alsa {
    fn open() -> Option<Self> {
        unsafe {
            let lib = Library::new("libasound.so.2").ok()?;
            macro_rules! f {
                ($name:literal) => {
                    *lib.get($name).ok()?
                };
            }
            let seq_open: Symbol<unsafe extern "C" fn(*mut Seq, *const c_char, c_int, c_int) -> c_int> = lib.get(b"snd_seq_open\0").ok()?;
            let set_name: Symbol<unsafe extern "C" fn(Seq, *const c_char) -> c_int> = lib.get(b"snd_seq_set_client_name\0").ok()?;
            let simple_port: Symbol<unsafe extern "C" fn(Seq, *const c_char, c_uint, c_uint) -> c_int> = lib.get(b"snd_seq_create_simple_port\0").ok()?;
            let client_id: Symbol<unsafe extern "C" fn(Seq) -> c_int> = lib.get(b"snd_seq_client_id\0").ok()?;
            let cinfo_malloc: Symbol<unsafe extern "C" fn(*mut *mut c_void) -> c_int> = lib.get(b"snd_seq_client_info_malloc\0").ok()?;
            let pinfo_malloc: Symbol<unsafe extern "C" fn(*mut *mut c_void) -> c_int> = lib.get(b"snd_seq_port_info_malloc\0").ok()?;
            let default = CString::new("default").unwrap();
            let mut seq: Seq = std::ptr::null_mut();
            if seq_open(&mut seq, default.as_ptr(), OPEN_INPUT, NONBLOCK) < 0 || seq.is_null() {
                return None;
            }
            let name = CString::new("LINUX-8080").unwrap();
            set_name(seq, name.as_ptr());
            let pname = CString::new("MIDI In").unwrap();
            let port = simple_port(seq, pname.as_ptr(), CAP_WRITE | CAP_SUBS_WRITE, TYPE_MIDI_GENERIC | TYPE_APPLICATION);
            if port < 0 {
                return None;
            }
            let me = client_id(seq);
            let (mut cinfo, mut pinfo) = (std::ptr::null_mut(), std::ptr::null_mut());
            if cinfo_malloc(&mut cinfo) < 0 || pinfo_malloc(&mut pinfo) < 0 {
                return None;
            }
            Some(Self {
                event_input: f!(b"snd_seq_event_input\0"),
                connect_from: f!(b"snd_seq_connect_from\0"),
                disconnect_from: f!(b"snd_seq_disconnect_from\0"),
                cinfo_set_client: f!(b"snd_seq_client_info_set_client\0"),
                query_next_client: f!(b"snd_seq_query_next_client\0"),
                cinfo_get_client: f!(b"snd_seq_client_info_get_client\0"),
                cinfo_get_name: f!(b"snd_seq_client_info_get_name\0"),
                pinfo_set_client: f!(b"snd_seq_port_info_set_client\0"),
                pinfo_set_port: f!(b"snd_seq_port_info_set_port\0"),
                query_next_port: f!(b"snd_seq_query_next_port\0"),
                pinfo_get_port: f!(b"snd_seq_port_info_get_port\0"),
                pinfo_get_capability: f!(b"snd_seq_port_info_get_capability\0"),
                pinfo_get_name: f!(b"snd_seq_port_info_get_name\0"),
                _lib: lib,
                seq,
                me,
                port,
                cinfo,
                pinfo,
            })
        }
    }

    /// Every port that sends MIDI, except the system, the "Midi Through" loop and ourselves.
    fn devices(&self) -> Vec<Device> {
        let mut out = Vec::new();
        unsafe {
            (self.cinfo_set_client)(self.cinfo, -1);
            while (self.query_next_client)(self.seq, self.cinfo) >= 0 {
                let client = (self.cinfo_get_client)(self.cinfo);
                let cname = CStr::from_ptr((self.cinfo_get_name)(self.cinfo)).to_string_lossy().to_string();
                if client == 0 || client == self.me || cname == "Midi Through" {
                    continue;
                }
                (self.pinfo_set_client)(self.pinfo, client);
                (self.pinfo_set_port)(self.pinfo, -1);
                while (self.query_next_port)(self.seq, self.pinfo) >= 0 {
                    let caps = (self.pinfo_get_capability)(self.pinfo);
                    if caps & (CAP_READ | CAP_SUBS_READ) != (CAP_READ | CAP_SUBS_READ) {
                        continue;
                    }
                    let port = (self.pinfo_get_port)(self.pinfo);
                    let pname = CStr::from_ptr((self.pinfo_get_name)(self.pinfo)).to_string_lossy().to_string();
                    out.push(((client, port), format!("{cname}: {pname}")));
                }
            }
        }
        out
    }
}

/// Start the MIDI thread. Returns false when there's no ALSA sequencer.
pub fn start(engine: Arc<Mutex<Engine>>) -> bool {
    let Some(alsa) = Alsa::open() else { return false };
    let alsa = SendAlsa(alsa);
    std::thread::Builder::new()
        .name("midi".into())
        .spawn(move || {
            let alsa = alsa;
            let a = &alsa.0;
            let mut connected: BTreeSet<(c_int, c_int)> = BTreeSet::new();
            let mut last_scan = Instant::now() - Duration::from_secs(10);
            let mut last_choice = String::from("\u{0}");
            // LINUX808_MIDI_LOG=1: print what arrives (for checks)
            let log = std::env::var_os("LINUX808_MIDI_LOG").is_some();
            loop {
                // (re)connect: every 2 s, or at once when the choice changes
                let choice = engine.lock().map(|e| e.song.options.midi_in.clone()).unwrap_or_default();
                if choice != last_choice || last_scan.elapsed() > Duration::from_secs(2) {
                    let devices = a.devices();
                    if let Ok(mut d) = linux808::ui::MIDI_DEVICES.lock() {
                        *d = devices.iter().map(|(_, n)| n.clone()).collect();
                    }
                    let want: BTreeSet<(c_int, c_int)> = devices
                        .iter()
                        .filter(|(_, n)| match choice.as_str() {
                            "" => true,
                            "none" => false,
                            c => n == c,
                        })
                        .map(|(addr, _)| *addr)
                        .collect();
                    for &(c, p) in connected.difference(&want) {
                        unsafe { (a.disconnect_from)(a.seq, a.port, c, p) };
                    }
                    for &(c, p) in want.difference(&connected) {
                        unsafe { (a.connect_from)(a.seq, a.port, c, p) };
                    }
                    connected = want;
                    last_choice = choice;
                    last_scan = Instant::now();
                }
                // read what arrived
                let mut got = false;
                loop {
                    let mut ev: *mut u8 = std::ptr::null_mut();
                    let r = unsafe { (a.event_input)(a.seq, &mut ev) };
                    if r < 0 || ev.is_null() {
                        break;
                    }
                    got = true;
                    // snd_seq_event_t: type at 0, data at 16 (note: channel, note, velocity;
                    // control: channel, 3 unused, param u32 at 20, value i32 at 24)
                    let kind = unsafe { *ev };
                    let data = unsafe { std::slice::from_raw_parts(ev.add(16), 12) };
                    if log {
                        eprintln!("midi event {kind} {data:?}");
                    }
                    if let Ok(mut e) = engine.lock() {
                        match kind {
                            EV_NOTEON if data[2] > 0 => linux808::midi_note_on(&mut e, data[1], data[2] as f32 / 127.0),
                            EV_CONTROLLER => {
                                let cc = u32::from_ne_bytes([data[4], data[5], data[6], data[7]]);
                                let v = i32::from_ne_bytes([data[8], data[9], data[10], data[11]]);
                                if cc < 128 && !e.song.options.midi_ctrl_in_off {
                                    linux808::apply_cc(&mut e.song, cc as u8, v.clamp(0, 127) as f32 / 127.0);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !got {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        })
        .is_ok()
}

struct SendAlsa(Alsa);
unsafe impl Send for SendAlsa {}
