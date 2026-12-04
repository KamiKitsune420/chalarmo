//! Build script — links the PRISM C library when the `speech` feature is on.
//!
//! PRISM is not built from source here; we link the prebuilt SDK. Download
//! `prism-windows-x64.zip` from https://github.com/ethindp/prism/releases,
//! extract it, and point `PRISM_SDK_DIR` at the folder that contains the
//! `include/` and `lib/` directories (see README -> Speech output).
//!
//! When `speech` is off this script does nothing, so the GUI + audio build
//! needs no SDK.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=PRISM_SDK_DIR");

    if env::var("CARGO_FEATURE_SPEECH").is_err() {
        return; // speech feature disabled — nothing to link
    }

    let sdk = env::var("PRISM_SDK_DIR").unwrap_or_else(|_| {
        panic!(
            "the `speech` feature is enabled but PRISM_SDK_DIR is not set.\n\
             Download prism-windows-x64.zip from the PRISM releases page, extract it,\n\
             and set PRISM_SDK_DIR to the folder containing include/ and lib/."
        )
    });
    let sdk = PathBuf::from(sdk);

    let lib_dir = sdk.join("lib");
    println!("cargo:rustc-link-search=native={}", lib_dir.display());

    // Link the PRISM library. TODO: confirm the exact library name once the
    // SDK is extracted (e.g. `prism` -> prism.lib, or a differently named .lib).
    println!("cargo:rustc-link-lib=prism");

    // Delay-loading: PRISM's screen-reader backends import vendor DLLs that are
    // not present on every machine (e.g. a controller client that only exists
    // when that screen reader is installed). If PRISM imports them directly
    // rather than loading them lazily itself, those DLLs must be delay-loaded or
    // the exe will fail to start on machines without them. On MSVC that is:
    //
    //   println!("cargo:rustc-link-arg=/DELAYLOAD:<vendor>.dll");
    //   println!("cargo:rustc-link-lib=delayimp");
    //
    // Confirm which (if any) imports need this after inspecting the SDK; leave
    // it out if PRISM resolves backends dynamically on its own.
}
