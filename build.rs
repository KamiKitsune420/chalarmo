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

    // Embed a Windows application manifest declaring Common Controls v6. Without
    // it wxWidgets pops a "no correct manifest" warning and widgets aren't
    // themed. Merged into the binary's manifest by the MSVC linker.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("assets")
            .join("chalarmo.manifest");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }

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

    // Link the PRISM import library (prism.lib -> prism.dll).
    println!("cargo:rustc-link-lib=prism");

    // Delay-load prism.dll so it isn't resolved at process start. That lets the
    // program call SetDllDirectory("libs") before the first PRISM call, so the
    // shipped DLLs can live in a `libs/` folder next to the exe (not strewn
    // beside it). prism.dll's own dependencies resolve via the same search path.
    println!("cargo:rustc-link-arg=/DELAYLOAD:prism.dll");
    println!("cargo:rustc-link-lib=delayimp");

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
