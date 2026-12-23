use crate::engine::NativeEngine;
use crate::guard;
use crate::layout::RawCommand;
use blokdust_engine::midi::MidiRouter;
use std::ffi::c_void;

type Sink = unsafe extern "C" fn(*mut c_void, *const RawCommand);

#[unsafe(no_mangle)]
pub extern "C" fn bde_router_create() -> Box<MidiRouter> {
    Box::default()
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_router_destroy(router: Option<Box<MidiRouter>>) {
    drop(router);
}

/// # Safety
/// The engine is in no other use.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_router_sync(router: &mut MidiRouter, engine: &NativeEngine) {
    // SAFETY: this function's own contract.
    let engine = unsafe { engine.engine() };
    guard((), || router.sync(engine.blocks()));
}

/// # Safety
/// `sink` accepts `context` and a command that lives as long as the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bde_router_message(
    router: &mut MidiRouter,
    status: u8,
    d1: u8,
    d2: u8,
    at: i64,
    sink: Sink,
    context: *mut c_void,
) {
    guard((), || {
        router.message([status, d1, d2], at, &mut |command| {
            // SAFETY: this function's own contract.
            unsafe { sink(context, &RawCommand::from(command)) };
        });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn bde_router_count(router: &MidiRouter) -> i32 {
    router.len() as i32
}
