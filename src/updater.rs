//! Startup update check: ask GitHub for the latest release and, if it's newer
//! than this build, hand back the details for the UI to show.
//!
//! The check runs on a background thread and sends its result over a channel,
//! so a slow or offline network never delays startup. The GUI polls the channel
//! from its timer and shows the update window when the answer arrives.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const REPO: &str = "KamiKitsune420/chalarmo";
const USER_AGENT: &str = "chalarmo-updater";

#[derive(Clone)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub notes: String,
    /// Where "Download" sends the user (zip asset if present, else release page).
    pub url: String,
}

/// Spawn the check on a background thread; the receiver yields exactly one
/// message: `Some(info)` if a newer release exists, `None` otherwise or on error.
pub fn spawn_check() -> Receiver<Option<UpdateInfo>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check());
    });
    rx
}

fn check() -> Option<UpdateInfo> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .build();
    let resp = agent
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?; // non-2xx (e.g. no releases yet -> 404) lands here
    let json: serde_json::Value = resp.into_json().ok()?;

    let tag = json.get("tag_name")?.as_str()?.to_string();
    let latest = tag.trim_start_matches('v').to_string();
    let notes = json
        .get("body")
        .and_then(|b| b.as_str())
        .unwrap_or("(no release notes)")
        .to_string();
    let html_url = json
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
    let asset_url = json
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                if name.ends_with(".zip") {
                    a.get("browser_download_url")?.as_str().map(String::from)
                } else {
                    None
                }
            })
        });

    if is_newer(&latest, &current) {
        Some(UpdateInfo {
            current,
            latest,
            notes,
            url: if asset_url.as_deref().unwrap_or("").is_empty() {
                html_url
            } else {
                asset_url.unwrap()
            },
        })
    } else {
        None
    }
}

/// Parse a loose "a.b.c" version into a comparable tuple (extra parts ignored).
fn parse_ver(s: &str) -> (u64, u64, u64) {
    let mut it = s
        .trim()
        .trim_start_matches('v')
        .split(|c: char| c == '.' || c == '-' || c == '+');
    let n = |o: Option<&str>| o.and_then(|x| x.parse().ok()).unwrap_or(0);
    (n(it.next()), n(it.next()), n(it.next()))
}

fn is_newer(latest: &str, current: &str) -> bool {
    parse_ver(latest) > parse_ver(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_compare() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(is_newer("v1.2.3", "1.2.2")); // tolerates a leading v
    }
}
