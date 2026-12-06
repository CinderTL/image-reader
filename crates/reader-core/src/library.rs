use crate::natsort::natural_cmp;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;

pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "avif"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub name: String,
    pub path: String,
    pub cover: String,
    pub page_count: usize,
}

/// Every direct, non-hidden subfolder of `root` that holds at least one image.
pub fn scan_library(root: &Path) -> io::Result<Vec<Book>> {
    let mut books = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let pages = match list_pages(&path) {
            Ok(p) if !p.is_empty() => p,
            _ => continue,
        };
        books.push(Book {
            name,
            path: path.to_string_lossy().into_owned(),
            cover: pages[0].clone(),
            page_count: pages.len(),
        });
    }
    books.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(books)
}

/// Absolute paths of the images directly inside `book`, in natural order.
pub fn list_pages(book: &Path) -> io::Result<Vec<String>> {
    let book = fs::canonicalize(book)?;
    let mut pages: Vec<(String, String)> = Vec::new();
    for entry in fs::read_dir(&book)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !is_image(&name) || !entry.path().is_file() {
            continue;
        }
        pages.push((name, entry.path().to_string_lossy().into_owned()));
    }
    pages.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    Ok(pages.into_iter().map(|(_, p)| p).collect())
}

fn is_image(name: &str) -> bool {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;

    fn touch(p: PathBuf) {
        fs::write(p, b"x").unwrap();
    }

    fn file_names(pages: &[String]) -> Vec<String> {
        pages
            .iter()
            .map(|p| {
                Path::new(p)
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    #[test]
    fn list_pages_keeps_images_only_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path();
        for f in [
            "3.WEBP",
            "1.jpg",
            "02.png",
            ".DS_Store",
            "Thumbs.db",
            "notes.txt",
        ] {
            touch(book.join(f));
        }
        fs::create_dir(book.join("extras")).unwrap();
        touch(book.join("extras").join("0.jpg"));

        let pages = list_pages(book).unwrap();
        assert_eq!(file_names(&pages), vec!["1.jpg", "02.png", "3.WEBP"]);
        assert!(Path::new(&pages[0]).is_absolute());
    }

    #[test]
    fn scan_library_lists_books_with_images_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Lib With Space");
        fs::create_dir(&root).unwrap();
        for b in ["Comic 10", "Comic 2", "empty", ".hidden"] {
            fs::create_dir(root.join(b)).unwrap();
        }
        touch(root.join("Comic 10").join("1.jpg"));
        touch(root.join("Comic 2").join("002.png"));
        touch(root.join("Comic 2").join("001.png"));
        touch(root.join(".hidden").join("1.jpg"));
        touch(root.join("cover.jpg"));

        let books = scan_library(&root).unwrap();
        let names: Vec<_> = books.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Comic 2", "Comic 10"]);
        assert_eq!(books[0].page_count, 2);
        assert!(books[0].cover.ends_with("001.png"));
        assert!(books[0].path.ends_with("Lib With Space/Comic 2"));
    }

    #[test]
    fn scan_library_errors_on_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scan_library(&dir.path().join("gone")).is_err());
    }
}
