# chalarmo

A small, fast, accessible alarm app for Windows.

chalarmo lets you set as many alarms as you like — to the **second** — and keeps
them running quietly in the system tray. It's built to be fully usable with a
screen reader: every control is labelled, and it speaks through whatever you
have (NVDA, JAWS, SAPI, …). It ships as a single small executable with its DLLs
in a `libs/` folder — no installer, no runtime to set up.

## Features

- Alarms set to the hour, **minute, and second**, AM/PM.
- Repeat **once**, **daily**, or on **specific days** of the week.
- Choose a sound: two built-in tones, any of your **Windows system sounds**, or
  your **own audio file** — previewed as you scroll through the list.
- A ringing alarm **jumps to the foreground** (even from the tray) and can be
  **Snoozed** (5 minutes, with a live countdown), **Stopped**, or **Paused**.
- Lives in the **system tray**; closing the window just tucks it away so your
  alarms keep working.
- Remembers each alarm's state across restarts, and resumes paused alarms when
  you reopen it.
- **Spoken** feedback and alarms for screen-reader users.
- Checks for updates on startup (optional).

## Install

1. Download `chalarmo-vX.Y.Z.zip` from the
   [Releases page](https://github.com/KamiKitsune420/chalarmo/releases).
2. Extract it somewhere (e.g. a folder in your Documents).
3. Run **`chalarmo.exe`**.

> Keep `chalarmo.exe`, the `libs/` folder, and `docs/` together — the app loads
> its sound/speech libraries from `libs/`. chalarmo is portable: it stores your
> alarms in an `alarms/` folder and your settings in `settings.cfg`, both
> created next to the exe. Move the folder anywhere and your alarms come along.

## Using chalarmo

### The main window

A list of your alarms showing each one's **Name**, **Time**, **Repeat**, and
**State** (Running, Paused, Stopped, or a Snooze countdown).

### Create an alarm

Press **Ctrl+N** (or **File → New Alarm**). The window has:

- **Name** — optional; left blank, one is filled in for you.
- **Hour / Minute / Second / AM-PM** — default to the current time; change any.
- **Alarm sound** — the two built-ins, then your Windows system sounds. Each one
  plays as you move onto it so you can hear it. Or click **Select a custom alarm
  sound…** to pick your own file.
- **Daily**, or tick **specific days** of the week. (Neither = rings once.)
- **Create Alarm** — writes the alarm, plays a confirmation, and announces it.

### Manage an alarm

Select it and press the **Applications/Menu key** (or right-click) for:

- **Start** — arm it.
- **Pause** — turn it off, but resumable with Start.
- **Stop** — disarm it.
- **Edit…** — reopen the window with all its settings to change them.
- **Delete** — remove it.

### When an alarm goes off

The window comes to the front and the sound loops until you choose:

- **Snooze** — silence now, ring again in 5 minutes (shown counting down).
- **Stop** — silence; a repeating alarm still rings at its next scheduled time,
  a one-time alarm is done.
- **Pause** — silence and switch the alarm off until you Start it again.

### System tray

Closing the window (the **X** or **Alt+F4**) hides chalarmo to the tray, where
the tooltip reads **"chalarmo, N alarms running"**. Double-click the tray icon to
bring it back; use the tray menu's **Quit** to exit for real. If alarms are
running when you quit, chalarmo asks whether to **Stop all** or **Pause all**.
Paused alarms resume automatically next time you open chalarmo — or, if their
time slipped past while it was closed, it offers to restart them.

### Settings

**File → Settings…**:

- **Minimize to tray when closing** (on by default — turn off to make closing
  exit instead).
- **Check for updates at startup**.

## Build from source

See **[CLAUDE.md](CLAUDE.md)** for the full developer guide. In short:

- Install **Rust** (stable) and **Visual Studio Build Tools** with the
  **Desktop development with C++** workload (which provides the MSVC compiler,
  **CMake**, and **LLVM/libclang** — wxWidgets is compiled from source on the
  first build).
- `cargo build --release` for the app; add `--features speech` and point
  `PRISM_SDK_DIR` at the [PRISM](https://github.com/ethindp/prism) SDK for
  spoken output.
- `release.ps1` builds, packages (exe + `libs/` + `docs/`), and publishes a
  release.

## Built with

- [wxDragon](https://github.com/AllenDang/wxDragon) — native wxWidgets GUI.
- [rodio](https://crates.io/crates/rodio) — audio playback.
- [PRISM](https://github.com/ethindp/prism) — speech / screen-reader output.

## License

[MIT](LICENSE).
