//! Screen-reader / TTS output via PRISM (https://github.com/ethindp/prism).
//!
//! PRISM ("Platform-agnostic Reader Interface for Speech and Messages") routes
//! text to whatever is available on the system — the user's running screen
//! reader (NVDA, JAWS, VoiceOver, Orca…) if there is one, otherwise a speech
//! engine (SAPI, etc.).
//!
//! PRISM is a C library; these are hand-written FFI declarations over its C
//! API, so we do not need bindgen / libclang at build time. Linking is set up
//! in `build.rs`.
//!
//! SCAFFOLD: the exact signatures below are transcribed from PRISM's C
//! quick-start. Verify them against `prism.h` in the SDK before shipping.

#![cfg(feature = "speech")]

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};

#[repr(C)]
pub struct PrismContext {
    _private: [u8; 0],
}

#[repr(C)]
pub struct PrismBackend {
    _private: [u8; 0],
}

extern "C" {
    fn prism_init(options: *const c_void) -> *mut PrismContext;
    fn prism_registry_create_best(ctx: *mut PrismContext) -> *mut PrismBackend;
    fn prism_backend_speak(backend: *mut PrismBackend, text: *const c_char, interrupt: bool) -> c_int;
    fn prism_backend_free(backend: *mut PrismBackend);
    fn prism_shutdown(ctx: *mut PrismContext);
}

/// A live PRISM session bound to the best available backend.
pub struct Speaker {
    ctx: *mut PrismContext,
    backend: *mut PrismBackend,
}

impl Speaker {
    /// Initialise PRISM and pick the best backend, or `None` if speech is
    /// unavailable on this system.
    pub fn new() -> Option<Self> {
        // SAFETY: FFI into PRISM; pointers are checked for null before use.
        unsafe {
            let ctx = prism_init(std::ptr::null());
            if ctx.is_null() {
                return None;
            }
            let backend = prism_registry_create_best(ctx);
            if backend.is_null() {
                prism_shutdown(ctx);
                return None;
            }
            Some(Speaker { ctx, backend })
        }
    }

    /// Speak `text`. When `interrupt` is true, cut off any current speech.
    pub fn speak(&self, text: &str, interrupt: bool) {
        if let Ok(c) = CString::new(text) {
            // SAFETY: `backend` is non-null (checked in `new`), `c` outlives the call.
            unsafe {
                prism_backend_speak(self.backend, c.as_ptr(), interrupt);
            }
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        // SAFETY: both pointers were non-null when the Speaker was built.
        unsafe {
            prism_backend_free(self.backend);
            prism_shutdown(self.ctx);
        }
    }
}

/// Fire-and-forget convenience: speak one message through a throwaway speaker.
/// Does nothing if speech is unavailable.
pub fn announce(text: &str, interrupt: bool) {
    if let Some(speaker) = Speaker::new() {
        speaker.speak(text, interrupt);
    }
}
