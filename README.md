# chalarmo

A small, fast app for setting up and managing alarms.

chalarmo is a native desktop alarm app built in Rust with native widgets. It is
designed to ship tiny: a single self-contained executable — no runtime to
install, and the built-in sounds are embedded right in the binary.

## Status

Early scaffold. The project layout, build setup, embedded-sound mechanism, and
speech-output plumbing are in place; the GUI and alarm logic are next.

## Built with

- **[wxDragon](https://github.com/AllenDang/wxDragon)** — Rust bindings to
  wxWidgets, giving native widgets. It vendors and statically links wxWidgets,
  so the result is a single exe with no GUI DLLs to ship.
- **[rodio](https://crates.io/crates/rodio)** — audio playback.
- **[PRISM](https://github.com/ethindp/prism)** — platform-agnostic speech /
  screen-reader output (NVDA, JAWS, SAPI, VoiceOver, …), behind the optional
  `speech` feature.

## Building

### Prerequisites

- A recent **Rust** toolchain (`rustup`, stable).
- A **C++ compiler** — wxDragon compiles vendored wxWidgets on the first build.
  On Windows install the **"Desktop development with C++"** workload from the
  Visual Studio Build Tools. (The first build is slow for this reason;
  later builds are incremental.)

### Build and run

```sh
cargo run              # debug build, GUI + audio (no speech)
cargo build --release  # size-optimized single exe in target/release/
```

### Speech output (optional)

Speech is behind the `speech` feature and links the prebuilt PRISM library:

1. Download `prism-windows-x64.zip` from the
   [PRISM releases page](https://github.com/ethindp/prism/releases) and extract it.
2. Point an environment variable at the extracted SDK (the folder containing
   `include/` and `lib/`):

   ```powershell
   $env:PRISM_SDK_DIR = "C:\path\to\prism-windows-x64"
   ```

3. Build with the feature on:

   ```sh
   cargo run --features speech
   ```

> Note: PRISM's screen-reader backends load vendor DLLs that are not present on
> every machine. If those imports need delay-loading, that is configured in
> `build.rs` — see the comments there.

## Sounds

Built-in alarm sounds live in `assets/sounds/` and are compiled into the exe
with `include_bytes!` (see `src/audio.rs`). To add one, drop the file there and
add a `pub const` in `src/audio.rs`. The current default is a short two-tone
beep (`default_alarm.wav`).

## License

[MIT](LICENSE).
