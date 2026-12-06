use crate::natsort::{chapter_cmp, natural_cmp};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "avif"];

/// How many folder levels below a book are searched for chapters
/// (e.g. `Book/Volume/Chapter` is depth 2).
pub const MAX_DEPTH: usize = 4;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub name: String,
    pub path: String,
    pub cover: String,
    /// True when the pages live in chapter subfolders.
    pub chaptered: bool,
    /// Pages for a flat book, top-level subfolders for a chaptered one.
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    /// Path relative to the book, e.g. "Vol 1/Ch.003"; the book name for
    /// images that sit directly in the book folder.
    pub name: String,
    pub path: String,
}

/// Every direct, non-hidden subfolder of `root` that holds images, directly
/// or in chapter subfolders up to `MAX_DEPTH` levels down.
pub fn scan_library(root: &Path) -> io::Result<Vec<Book>> {
    let (_, dirs) = read_entries(root)?;
    let mut books: Vec<Book> = dirs
        .into_iter()
        .filter_map(|dir| {
            let (images, subdirs) = read_entries(&dir).ok()?;
            let first_leaf = || first_image(&subdirs, 1);
            let (cover, chaptered, count) = if subdirs.is_empty() || images.is_empty() {
                match images.first() {
                    Some(img) => (img.clone(), false, images.len()),
                    None => (first_leaf()?, true, subdirs.len()),
                }
            } else {
                match first_leaf() {
                    Some(_) => (images[0].clone(), true, subdirs.len()),
                    None => (images[0].clone(), false, images.len()),
                }
            };
            Some(Book {
                name: file_name(&dir),
                path: dir.to_string_lossy().into_owned(),
                cover,
                chaptered,
                count,
            })
        })
        .collect();
    books.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(books)
}

/// The book's chapters in reading order. A flat book is one chapter.
pub fn list_chapters(book: &Path) -> io::Result<Vec<Chapter>> {
    let book = fs::canonicalize(book)?;
    let (images, dirs) = read_entries(&book)?;
    let mut out = Vec::new();
    if !images.is_empty() {
        out.push(Chapter {
            name: file_name(&book),
            path: book.to_string_lossy().into_owned(),
        });
    }
    for dir in &dirs {
        collect_chapters(dir, file_name(dir), 1, &mut out);
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub path: String,
    /// Pixel size read from the file header; 0 when it cannot be read.
    pub width: usize,
    pub height: usize,
}

/// The pages of `dir` with their pixel sizes, so the reader can lay out
/// every page before any image is decoded.
pub fn list_pages_sized(dir: &Path) -> io::Result<Vec<Page>> {
    Ok(list_pages(dir)?
        .into_iter()
        .map(|path| {
            let (width, height) = imagesize::size(&path)
                .map(|s| (s.width, s.height))
                .unwrap_or((0, 0));
            Page {
                path,
                width,
                height,
            }
        })
        .collect())
}

/// Absolute paths of the images directly inside `dir`, in natural order.
pub fn list_pages(dir: &Path) -> io::Result<Vec<String>> {
    Ok(read_entries(&fs::canonicalize(dir)?)?.0)
}

fn collect_chapters(dir: &Path, name: String, depth: usize, out: &mut Vec<Chapter>) {
    let Ok((images, subdirs)) = read_entries(dir) else {
        return;
    };
    if !images.is_empty() {
        out.push(Chapter {
            name,
            path: dir.to_string_lossy().into_owned(),
        });
    } else if depth < MAX_DEPTH {
        for sub in &subdirs {
            collect_chapters(sub, format!("{name}/{}", file_name(sub)), depth + 1, out);
        }
    }
}

/// First page of the first chapter found under `dirs`, searching depth-first.
fn first_image(dirs: &[PathBuf], depth: usize) -> Option<String> {
    dirs.iter().find_map(|dir| {
        let (images, subdirs) = read_entries(dir).ok()?;
        match images.into_iter().next() {
            Some(img) => Some(img),
            None if depth < MAX_DEPTH => first_image(&subdirs, depth + 1),
            None => None,
        }
    })
}

/// Non-hidden images (natural order) and subfolders (chapter order) of `dir`.
fn read_entries(dir: &Path) -> io::Result<(Vec<String>, Vec<PathBuf>)> {
    let mut images: Vec<(String, String)> = Vec::new();
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            dirs.push((name, path));
        } else if is_image(&name) && path.is_file() {
            images.push((name, path.to_string_lossy().into_owned()));
        }
    }
    images.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    dirs.sort_by(|a, b| chapter_cmp(&a.0, &b.0));
    Ok((
        images.into_iter().map(|(_, p)| p).collect(),
        dirs.into_iter().map(|(_, p)| p).collect(),
    ))
}

fn is_image(name: &str) -> bool {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.as_str()))
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(p: PathBuf) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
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

    fn names(chapters: &[Chapter]) -> Vec<&str> {
        chapters.iter().map(|c| c.name.as_str()).collect()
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
        touch(book.join("extras").join("0.jpg"));

        let pages = list_pages(book).unwrap();
        assert_eq!(file_names(&pages), vec!["1.jpg", "02.png", "3.WEBP"]);
        assert!(Path::new(&pages[0]).is_absolute());
    }

    /// Smallest PNG header imagesize can read: signature + IHDR.
    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn sized_pages_report_header_dimensions() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("1.png"), png_header(800, 1200)).unwrap();
        fs::write(dir.path().join("2.png"), b"not an image").unwrap();
        let pages = list_pages_sized(dir.path()).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(pages[0].path.ends_with("1.png"));
        assert_eq!((pages[0].width, pages[0].height), (800, 1200));
        assert_eq!((pages[1].width, pages[1].height), (0, 0));
    }

    #[test]
    fn scan_library_lists_flat_books_in_natural_order() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Lib With Space");
        for b in ["empty", ".hidden"] {
            fs::create_dir_all(root.join(b)).unwrap();
        }
        touch(root.join("Comic 10").join("1.jpg"));
        touch(root.join("Comic 2").join("002.png"));
        touch(root.join("Comic 2").join("001.png"));
        touch(root.join(".hidden").join("1.jpg"));
        touch(root.join("cover.jpg"));

        let books = scan_library(&root).unwrap();
        let names: Vec<_> = books.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Comic 2", "Comic 10"]);
        assert!(!books[0].chaptered);
        assert_eq!(books[0].count, 2);
        assert!(books[0].cover.ends_with("001.png"));
        assert!(books[0].path.ends_with("Lib With Space/Comic 2"));
    }

    #[test]
    fn scan_library_finds_chaptered_books() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        touch(root.join("Series").join("Ch.10").join("01.jpg"));
        touch(root.join("Series").join("Ch.2").join("01.jpg"));
        touch(root.join("Series").join("Ch.2").join("02.jpg"));
        fs::create_dir_all(root.join("Hollow").join("Ch.1")).unwrap();

        let books = scan_library(root).unwrap();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].name, "Series");
        assert!(books[0].chaptered);
        assert_eq!(books[0].count, 2);
        assert!(books[0].cover.ends_with("Ch.2/01.jpg"));
    }

    #[test]
    fn root_image_is_cover_of_chaptered_book() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path().join("S").join("cover.png"));
        touch(dir.path().join("S").join("Chapter 1").join("1.jpg"));
        let books = scan_library(dir.path()).unwrap();
        assert!(books[0].chaptered);
        assert!(books[0].cover.ends_with("S/cover.png"));
    }

    #[test]
    fn scan_library_errors_on_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scan_library(&dir.path().join("gone")).is_err());
    }

    #[test]
    fn flat_book_is_one_chapter() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path().join("Comic");
        touch(book.join("1.jpg"));
        let ch = list_chapters(&book).unwrap();
        assert_eq!(names(&ch), vec!["Comic"]);
        assert!(ch[0].path.ends_with("/Comic"));
    }

    #[test]
    fn chapters_sorted_by_number_with_mixed_prefixes() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path();
        for c in ["Ch.10", "chapter 2", "c1", "Ch.10.5", "Ch.3"] {
            touch(book.join(c).join("1.jpg"));
        }
        fs::create_dir_all(book.join("Ch.4")).unwrap();
        touch(book.join(".hidden").join("1.jpg"));
        let ch = list_chapters(book).unwrap();
        assert_eq!(
            names(&ch),
            vec!["c1", "chapter 2", "Ch.3", "Ch.10", "Ch.10.5"]
        );
    }

    #[test]
    fn nested_volumes_flatten_into_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path();
        touch(book.join("Vol 2").join("Ch 3").join("1.jpg"));
        touch(book.join("Vol 1").join("Ch 2").join("1.jpg"));
        touch(book.join("Vol 1").join("Ch 1").join("1.jpg"));
        let ch = list_chapters(book).unwrap();
        assert_eq!(names(&ch), vec!["Vol 1/Ch 1", "Vol 1/Ch 2", "Vol 2/Ch 3"]);
    }

    #[test]
    fn root_images_come_before_chapter_folders() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path().join("S");
        touch(book.join("cover.jpg"));
        touch(book.join("Ch 1").join("1.jpg"));
        let ch = list_chapters(&book).unwrap();
        assert_eq!(names(&ch), vec!["S", "Ch 1"]);
    }

    #[test]
    fn folders_deeper_than_max_depth_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path();
        touch(book.join("a/b/c/d").join("1.jpg"));
        touch(book.join("x/y/z/w/v").join("1.jpg"));
        let ch = list_chapters(book).unwrap();
        assert_eq!(names(&ch), vec!["a/b/c/d"]);
    }
}
