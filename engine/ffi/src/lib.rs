//! One native library for every host: the SDK (`blokdust.h`), and what the plugins' C++ headers
//! (`engine/include/blokdust`) wrap. `native.h` declares everything here but the SDK.
//!
//! A panic would be undefined behaviour in the C++ that called, so each function that runs the
//! engine catches it: the audio thread goes silent, and nothing else is lost.
#![allow(unsafe_code)]
#[cfg(test)]
mod boundary_tests;
mod engine;
mod layout;
mod midi;
mod patch;
mod preview;

pub use blokdust_sdk as sdk;

use std::panic::{AssertUnwindSafe, catch_unwind};

/// What `run` returns, or `otherwise` if it panics.
fn guard<T>(otherwise: T, run: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or(otherwise)
}
