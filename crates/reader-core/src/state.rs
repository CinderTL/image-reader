use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const RECENT_LIMIT: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub history_enabled: bool,
    pub history_paused: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            history_enabled: true,
            history_paused: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BookProgress {
    pub page: usize,
    pub mode: String,
    pub zoom: String,
    pub last_read: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct History {
    pub last_library: Option<String>,
    pub last_book: Option<String>,
    pub books: BTreeMap<String, BookProgress>,
    pub recent: Vec<String>,
}

/// Settings and history files in the app's config directory.
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir }
    }

    pub fn load_settings(&self) -> Settings {
        read_json(&self.dir.join(SETTINGS_FILE))
    }

    /// Save settings. Turning history off deletes the history file.
    pub fn apply_settings(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        if !settings.history_enabled {
            self.clear_history()?;
        }
        crate::write_atomic(
            &self.dir.join(SETTINGS_FILE),
            &serde_json::to_vec_pretty(settings)?,
        )
    }

    /// Saved history, or empty when history is off or nothing is saved.
    pub fn load_history(&self) -> History {
        if !self.load_settings().history_enabled {
            return History::default();
        }
        read_json(&self.dir.join(HISTORY_FILE))
    }

    /// Write history unless it is off, paused, or the caller is incognito.
    /// Returns whether anything was written.
    pub fn record(&self, history: &History, incognito: bool) -> io::Result<bool> {
        let s = self.load_settings();
        if incognito || !s.history_enabled || s.history_paused {
            return Ok(false);
        }
        let mut h = history.clone();
        h.recent.truncate(RECENT_LIMIT);
        fs::create_dir_all(&self.dir)?;
        crate::write_atomic(&self.dir.join(HISTORY_FILE), &serde_json::to_vec(&h)?)?;
        Ok(true)
    }

    pub fn clear_history(&self) -> io::Result<()> {
        match fs::remove_file(self.dir.join(HISTORY_FILE)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

const SETTINGS_FILE: &str = "settings.json";
const HISTORY_FILE: &str = "history.json";

fn read_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> T {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(dir.path().join("cfg"));
        (dir, s)
    }

    fn sample(lib: &str) -> History {
        History {
            last_library: Some(lib.into()),
            ..Default::default()
        }
    }

    #[test]
    fn defaults_to_history_on() {
        let (_d, s) = store();
        assert_eq!(
            s.load_settings(),
            Settings {
                history_enabled: true,
                history_paused: false
            }
        );
    }

    #[test]
    fn records_when_enabled() {
        let (_d, s) = store();
        assert!(s.record(&sample("/a"), false).unwrap());
        assert_eq!(s.load_history(), sample("/a"));
    }

    #[test]
    fn paused_keeps_old_history_and_records_nothing() {
        let (_d, s) = store();
        s.record(&sample("/a"), false).unwrap();
        s.apply_settings(&Settings {
            history_enabled: true,
            history_paused: true,
        })
        .unwrap();
        assert!(!s.record(&sample("/b"), false).unwrap());
        assert_eq!(s.load_history(), sample("/a"));
    }

    #[test]
    fn incognito_never_records() {
        let (_d, s) = store();
        assert!(!s.record(&sample("/a"), true).unwrap());
        assert_eq!(s.load_history(), History::default());
    }

    #[test]
    fn turning_off_wipes_and_turning_on_does_not_restore() {
        let (_d, s) = store();
        s.record(&sample("/a"), false).unwrap();
        s.apply_settings(&Settings {
            history_enabled: false,
            history_paused: false,
        })
        .unwrap();
        assert_eq!(s.load_history(), History::default());
        assert!(!s.record(&sample("/b"), false).unwrap());
        s.apply_settings(&Settings::default()).unwrap();
        assert_eq!(s.load_history(), History::default());
        assert_eq!(s.load_settings(), Settings::default());
    }

    #[test]
    fn clear_wipes_but_keeps_recording() {
        let (_d, s) = store();
        s.record(&sample("/a"), false).unwrap();
        s.clear_history().unwrap();
        assert_eq!(s.load_history(), History::default());
        assert!(s.record(&sample("/b"), false).unwrap());
    }

    #[test]
    fn recent_is_capped() {
        let (_d, s) = store();
        let mut h = History::default();
        h.recent = (0..30).map(|i| i.to_string()).collect();
        s.record(&h, false).unwrap();
        let got = s.load_history().recent;
        assert_eq!(got.len(), RECENT_LIMIT);
        assert_eq!(got[0], "0");
    }

    #[test]
    fn corrupt_history_reads_empty() {
        let (_d, s) = store();
        std::fs::create_dir_all(&s.dir).unwrap();
        std::fs::write(s.dir.join("history.json"), "garbage").unwrap();
        assert_eq!(s.load_history(), History::default());
    }
}
