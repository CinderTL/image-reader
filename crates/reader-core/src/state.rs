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
    /// Path of the chapter being read; `None` for a flat book.
    pub chapter: Option<String>,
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

/// One reading event: the library is open, and optionally a book at a page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Visit {
    pub library: String,
    pub book: Option<String>,
    pub chapter: Option<String>,
    pub page: usize,
    pub mode: String,
    pub zoom: String,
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

    /// Merge one visit into the saved history, so a window holding stale
    /// history in memory can never write back what was cleared.
    pub fn record_visit(&self, visit: &Visit, incognito: bool, now: u64) -> io::Result<bool> {
        let mut h = self.load_history();
        h.last_library = Some(visit.library.clone());
        if let Some(book) = &visit.book {
            h.last_book = Some(book.clone());
            h.books.insert(
                book.clone(),
                BookProgress {
                    chapter: visit.chapter.clone(),
                    page: visit.page,
                    mode: visit.mode.clone(),
                    zoom: visit.zoom.clone(),
                    last_read: now,
                },
            );
            h.recent.retain(|b| b != book);
            h.recent.insert(0, book.clone());
        }
        self.record(&h, incognito)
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

    fn visit(book: &str, page: usize) -> Visit {
        Visit {
            library: "/lib".into(),
            book: Some(book.into()),
            chapter: None,
            page,
            mode: "single".into(),
            zoom: "page@1".into(),
        }
    }

    #[test]
    fn visits_merge_into_saved_history() {
        let (_d, s) = store();
        assert!(s.record_visit(&visit("/lib/A", 3), false, 10).unwrap());
        assert!(s.record_visit(&visit("/lib/B", 7), false, 20).unwrap());
        let h = s.load_history();
        assert_eq!(h.last_library.as_deref(), Some("/lib"));
        assert_eq!(h.last_book.as_deref(), Some("/lib/B"));
        assert_eq!(h.recent, vec!["/lib/B", "/lib/A"]);
        assert_eq!(h.books["/lib/A"].page, 3);
        assert_eq!(h.books["/lib/B"].last_read, 20);
        assert_eq!(h.books["/lib/B"].zoom, "page@1");
    }

    #[test]
    fn visit_saves_chapter() {
        let (_d, s) = store();
        let mut v = visit("/lib/A", 2);
        v.chapter = Some("/lib/A/Ch.005".into());
        s.record_visit(&v, false, 1).unwrap();
        assert_eq!(
            s.load_history().books["/lib/A"].chapter.as_deref(),
            Some("/lib/A/Ch.005")
        );
    }

    #[test]
    fn revisit_moves_book_to_front_once() {
        let (_d, s) = store();
        s.record_visit(&visit("/lib/A", 1), false, 1).unwrap();
        s.record_visit(&visit("/lib/B", 1), false, 2).unwrap();
        s.record_visit(&visit("/lib/A", 5), false, 3).unwrap();
        assert_eq!(s.load_history().recent, vec!["/lib/A", "/lib/B"]);
    }

    #[test]
    fn library_only_visit_keeps_last_book() {
        let (_d, s) = store();
        s.record_visit(&visit("/lib/A", 1), false, 1).unwrap();
        let lib_only = Visit {
            library: "/other".into(),
            ..Default::default()
        };
        s.record_visit(&lib_only, false, 2).unwrap();
        let h = s.load_history();
        assert_eq!(h.last_library.as_deref(), Some("/other"));
        assert_eq!(h.books.len(), 1);
    }

    #[test]
    fn visit_after_clear_does_not_resurrect_old_entries() {
        let (_d, s) = store();
        s.record_visit(&visit("/lib/A", 1), false, 1).unwrap();
        s.clear_history().unwrap();
        s.record_visit(&visit("/lib/B", 1), false, 2).unwrap();
        let h = s.load_history();
        assert_eq!(h.recent, vec!["/lib/B"]);
        assert!(!h.books.contains_key("/lib/A"));
    }

    #[test]
    fn visit_respects_incognito_pause_and_off() {
        let (_d, s) = store();
        assert!(!s.record_visit(&visit("/lib/A", 1), true, 1).unwrap());
        s.apply_settings(&Settings {
            history_enabled: true,
            history_paused: true,
        })
        .unwrap();
        assert!(!s.record_visit(&visit("/lib/A", 1), false, 1).unwrap());
        s.apply_settings(&Settings {
            history_enabled: false,
            history_paused: false,
        })
        .unwrap();
        assert!(!s.record_visit(&visit("/lib/A", 1), false, 1).unwrap());
        s.apply_settings(&Settings::default()).unwrap();
        assert_eq!(s.load_history(), History::default());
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
