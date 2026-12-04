//! User settings, persisted next to the exe in `settings.cfg` (a simple
//! `key = value` file).

use crate::paths;

#[derive(Clone, Copy)]
pub struct Settings {
    /// Closing the window (X / Alt+F4) hides to the tray instead of exiting.
    pub close_to_tray: bool,
    /// Check GitHub for a newer release at startup.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            close_to_tray: true,
            check_updates: true,
        }
    }
}

impl Settings {
    /// Load from `settings.cfg`, falling back to defaults for anything missing.
    pub fn load() -> Self {
        let mut s = Settings::default();
        let Ok(text) = std::fs::read_to_string(paths::settings_path()) else {
            return s;
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "close_to_tray" => s.close_to_tray = parse_bool(v, s.close_to_tray),
                    "check_updates" => s.check_updates = parse_bool(v, s.check_updates),
                    _ => {}
                }
            }
        }
        s
    }

    /// Write to `settings.cfg` (best effort).
    pub fn save(&self) {
        let text = format!(
            "close_to_tray = {}\ncheck_updates = {}\n",
            self.close_to_tray, self.check_updates
        );
        let _ = std::fs::write(paths::settings_path(), text);
    }
}

fn parse_bool(v: &str, fallback: bool) -> bool {
    match v.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => fallback,
    }
}
