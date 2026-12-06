use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

pub const TAGS_FILE: &str = ".image-reader-tags.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TagFile {
    pub version: u32,
    pub books: BTreeMap<String, Vec<String>>,
}

impl Default for TagFile {
    fn default() -> Self {
        TagFile {
            version: 1,
            books: BTreeMap::new(),
        }
    }
}

/// Tags stored in `library`. A missing or unreadable file reads as empty.
pub fn read_tags(library: &Path) -> TagFile {
    fs::read_to_string(library.join(TAGS_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Normalise and atomically write the tags file. An existing file that does
/// not parse is copied to `<file>.bak` before it is replaced.
pub fn write_tags(library: &Path, tags: &TagFile) -> io::Result<()> {
    let path = library.join(TAGS_FILE);
    if let Ok(existing) = fs::read_to_string(&path) {
        if serde_json::from_str::<TagFile>(&existing).is_err() {
            fs::copy(&path, library.join(format!("{TAGS_FILE}.bak")))?;
        }
    }
    let mut clean = TagFile::default();
    for (book, list) in &tags.books {
        let set: BTreeSet<String> = list
            .iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        if !set.is_empty() {
            clean.books.insert(book.clone(), set.into_iter().collect());
        }
    }
    crate::write_atomic(&path, &serde_json::to_vec_pretty(&clean)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(book: &str, tags: &[&str]) -> TagFile {
        let mut t = TagFile::default();
        t.books
            .insert(book.into(), tags.iter().map(|s| s.to_string()).collect());
        t
    }

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let t = one("Comic 1", &["action", "done"]);
        write_tags(dir.path(), &t).unwrap();
        assert_eq!(read_tags(dir.path()), t);
    }

    #[test]
    fn missing_file_reads_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_tags(dir.path()), TagFile::default());
    }

    #[test]
    fn corrupt_file_reads_empty_and_is_backed_up_on_write() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(TAGS_FILE), "{nope").unwrap();
        assert_eq!(read_tags(dir.path()), TagFile::default());
        write_tags(dir.path(), &one("A", &["x"])).unwrap();
        let bak = fs::read_to_string(dir.path().join(format!("{TAGS_FILE}.bak"))).unwrap();
        assert_eq!(bak, "{nope");
        assert_eq!(read_tags(dir.path()), one("A", &["x"]));
    }

    #[test]
    fn tags_are_trimmed_deduped_sorted_and_empty_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = one("A", &[" b", "a", "b ", "", "a"]);
        t.books.insert("B".into(), vec!["  ".into()]);
        write_tags(dir.path(), &t).unwrap();
        assert_eq!(read_tags(dir.path()), one("A", &["a", "b"]));
    }

    #[test]
    fn no_temp_file_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        write_tags(dir.path(), &one("A", &["x"])).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![TAGS_FILE.to_string()]);
    }
}
