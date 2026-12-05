# CLAUDE.md

Guidance for Claude Code (and humans) working in this repo.

## What chalarmo is

A small, fast native **Windows** alarm app, in **Rust** with **wxDragon**
(wxWidgets bindings). Goal: ship as a single `chalarmo.exe` plus a `libs/`
folder of DLLs and a `docs/` folder. Built for accessibility — it speaks via
PRISM (screen reader or SAPI).

## Layout

```
src/
  main.rs         entry point; creates alarms/ on launch, loads settings,
                  kicks off the update check, hands off to ui::run
  alarm.rs        Alarm model + the `.alrm` text format; RuntimeState
                  (state/pause_target/snooze_until) persisted in the same file
  scheduler.rs    pure, unit-tested fire logic (is_due, snooze_due,
                  next_fire_after)
  audio.rs        embedded sounds (include_bytes!) + rodio playback (one-shot,
                  looping, blocking)
  sounds.rs       sound choices: 2 built-ins + scanned OS system sounds
  clock.rs        local time for the create-alarm pickers
  settings.rs     settings.cfg (close_to_tray, check_updates)
  updater.rs      background GitHub "latest release" check
  paths.rs        exe_dir / alarms_dir / settings_path
  speech.rs       PRISM FFI (feature `speech`)
  ui/
    main_window.rs   list, menus, context menu, 1s scheduler timer, tray,
                     ring/exit/expired/update/settings dialogs
    alarm_dialog.rs  create + edit alarm window
assets/sounds/    alrm01/alrm02 (alarm), alrmset (set), error  (all embedded)
assets/chalarmo.manifest   Common Controls v6 (embedded via build.rs)
docs/             readme.txt (the user manual, by ALS-softwhere) + changelog.txt;
                  these .txt files ship in the release and changelog.txt is the
                  release-notes source
```

## Build & run

wxDragon compiles wxWidgets 3.3.4 from source on a clean build (CMake +
bindgen), so a build needs the MSVC dev env, CMake on PATH, and `LIBCLANG_PATH`.
On this machine the toolchain is at `D:\VisualStudio\BuildTools` (vswhere needs
`-products *` to see BuildTools).

- `dev-build.ps1` (git-ignored, local) wraps all of that: `.\dev-build.ps1 run`,
  `.\dev-build.ps1 build --release`, `.\dev-build.ps1 test`,
  `.\dev-build.ps1 run --features speech`.
- The GUI is not easily auto-testable; **verify logic with `cargo test`** (the
  scheduler/alarm/updater units) and smoke-test by launching the exe.
- Commit `Cargo.lock` (binary app).

## Speech (`speech` feature)

PRISM is a C library; `src/speech.rs` is hand-written FFI (no bindgen needed for
it — `PRISM_CALL` is `__cdecl`). Build links `prism.lib` from the SDK's
`dynamic/release/lib`; set `PRISM_SDK_DIR` to that folder. `prism.dll` is
**delay-loaded** so `main` can `SetDllDirectory("libs")` first; the 5 DLLs
(`prism`, `SpeechCore`, `SRAL`, `tolk`, `UniversalSpeech`) ship in `libs/`.
Download the SDK (`prism-windows-x64.zip`) into `vendor/prism/` (git-ignored).

## Releasing

`release.ps1` builds release+speech, stages `dist/chalarmo-v<ver>/` (exe +
`libs/` + `docs/`), zips it, and `gh release create`s it. `-NoUpload` to stop
before publishing.

## Conventions / cautions

- The `.alrm` and `settings.cfg` formats are simple `key = value`; unknown keys
  are ignored for forward-compatibility.
- GUI state lives in `Rc<RefCell<AppState>>`; **never hold a `borrow()` across a
  `show_modal()`** (a nested event loop can re-enter and double-borrow). Clone
  what you need out first.
- `TaskBarIcon` is not `Clone` — it's shared via `Rc`. The scheduler `Timer` is
  leaked so it outlives setup.
- Widgets are `Copy`; move/clone them into `move` closures. Event closures are
  `'static`.
- Keep the binary small: the release profile is size-optimized; don't add heavy
  deps without reason.
