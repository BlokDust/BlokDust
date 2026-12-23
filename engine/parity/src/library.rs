//! The two engines, as dynamic libraries with the same C functions.
#![allow(unsafe_code)]
use std::ffi::{CStr, CString, c_char, c_int, c_void};

pub enum Host {}
pub enum Instrument {}

#[repr(C)]
pub struct InstrumentConfig {
    pub struct_size: u32,
    pub sample_rate: u32,
    pub max_block: u32,
    pub polyphony: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MidiEvent {
    pub offset: u32,
    pub data: [u8; 3],
    pub size: u8,
}

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

const RTLD_NOW_LOCAL: c_int = 2 | if cfg!(target_os = "macos") { 4 } else { 0 };

fn open(path: &str) -> Result<*mut c_void, String> {
    let name = CString::new(path).map_err(|error| error.to_string())?;
    // SAFETY: a valid C string; the libraries' initialisers are our own engines'.
    let library = unsafe { dlopen(name.as_ptr(), RTLD_NOW_LOCAL) };
    if library.is_null() {
        // SAFETY: dlerror describes the failure just above.
        let reason = unsafe { CStr::from_ptr(dlerror()) };
        return Err(reason.to_string_lossy().into_owned());
    }
    Ok(library)
}

fn find(libraries: &[*mut c_void], name: &CStr) -> Result<*mut c_void, String> {
    // SAFETY: open libraries and a valid C string.
    let mut symbols = libraries.iter().map(|&library| unsafe { dlsym(library, name.as_ptr()) });
    symbols.find(|symbol| !symbol.is_null()).ok_or_else(|| format!("no {}", name.to_string_lossy()))
}

macro_rules! api {
    ($($name:ident: fn($($arg:ty),*) $(-> $result:ty)?;)*) => {
        /// One engine's functions. Every one of them trusts its pointers, as its header says.
        #[derive(Clone, Copy)]
        pub struct Api { $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $result)?,)* }

        impl Api {
            /// `paths`: comma-separated libraries that hold the functions between them.
            pub fn load(paths: &str) -> Result<Self, String> {
                let libraries = paths.split(',').map(open).collect::<Result<Vec<_>, _>>()?;
                $(
                    let name = CString::new(concat!("bd_", stringify!($name)))
                        .map_err(|error| error.to_string())?;
                    let $name = find(&libraries, &name)?;
                )*
                // SAFETY: both engines export these names with these signatures: wasm/src and
                // sdk/include/blokdust.h.
                Ok(unsafe { Self { $($name: std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn($($arg),*) $(-> $result)?,
                >($name),)* } })
            }
        }
    };
}

api! {
    create: fn(i32, u32, u32) -> *mut Host;
    destroy: fn(*mut Host);
    push: fn(*mut Host, i32, u32, i32, f64, f64, i32, f64, f64) -> i32;
    apply_now: fn(*mut Host, i32, u32, i32, f64, f64, i32, f64);
    push_stage: fn(*mut Host, u32, i32, u32, i32, f64, f64, i32, f64, f64) -> i32;
    view: fn(*mut Host, u32);
    process: fn(*mut Host, i32);
    process_input: fn(*mut Host, i32);
    fill_test_sine: fn(*mut Host, f64, i32, i32, f64, f64);
    left: fn(*mut Host) -> *const f32;
    right: fn(*mut Host) -> *const f32;
    event_count: fn(*mut Host) -> i32;
    event_field: fn(*mut Host, i32, i32) -> f64;
    clear_events: fn(*mut Host);
    pack_particles: fn(*mut Host) -> i32;
    particles: fn(*mut Host) -> *const f32;
    pack_connections: fn(*mut Host) -> i32;
    pairs: fn(*mut Host) -> *const u32;
    pack_powered: fn(*mut Host) -> i32;
    powered: fn(*mut Host) -> *const u32;
    pack_beams: fn(*mut Host) -> i32;
    beams: fn(*mut Host) -> *const f32;
    pack_playheads: fn(*mut Host) -> i32;
    playheads: fn(*mut Host) -> *const f32;
    pack_monitors: fn(*mut Host) -> i32;
    monitors: fn(*mut Host) -> *const f32;
    block_gate: fn(*mut Host, u32) -> i32;
    block_param: fn(*mut Host, u32, i32) -> f64;
    default_impulse: fn(*mut f32, *mut f32, i32, i32);
    table_picture: fn(*mut f32, i32, f64, i32, f64);
    table_period: fn(i32) -> i32;
    preview_play: fn(*mut Host, *const f32, *const f32, u32, f64);
    preview_ready: fn(*mut Host, u32, i32);
    preview_stop: fn(*mut Host);
    preview_mix: fn(*mut Host, i32);
    preview_state: fn(*mut Host) -> i32;
    preview_seconds: fn(*mut Host) -> f64;
    attach_sample: fn(*mut Host, u32, *const f32, *const f32, u32, f64) -> i32;
    attach_sample_stage: fn(*mut Host, u32, u32, *const f32, *const f32, u32, f64) -> i32;
    instrument_create: fn(*const InstrumentConfig) -> *mut Instrument;
    instrument_load: fn(*mut Instrument, *const u8, usize, *mut u8, usize) -> i32;
    instrument_process: fn(*mut Instrument, *const MidiEvent, u32, *mut f32, *mut f32, u32);
    instrument_all_notes_off: fn(*mut Instrument);
    instrument_destroy: fn(*mut Instrument);
}
