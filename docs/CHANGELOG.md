# Changelog

## 0.1.0

First release.

- Native Windows alarm app (Rust + wxDragon), shipped as a single exe plus a
  `libs/` folder of DLLs.
- Create/edit alarms: name, hour/minute/**second** + AM/PM, repeat (once, daily,
  or specific weekdays), and a sound (two built-ins, any Windows system sound,
  or a custom file) previewed as you browse.
- Alarms ring in a window that jumps to the foreground, with **Snooze** (5 min,
  shown as a live countdown), **Stop**, and **Pause**.
- Run state (running / paused / stopped, snooze, pause target) persists across
  restarts; paused alarms resume on reopen or offer a restart if their time
  passed.
- System tray: closing hides to the tray ("chalarmo, N alarms running"); a real
  exit asks whether to stop or pause running alarms.
- Spoken feedback and alarms via PRISM (screen reader or SAPI).
- Settings: close-to-tray (default on) and check-for-updates-at-startup.
