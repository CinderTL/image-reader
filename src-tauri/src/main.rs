#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use reader_core::library::{self, Book, Chapter, Page};
use reader_core::state::{History, Settings, Store, Visit};
use reader_core::tags::{self, TagFile};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static INCOGNITO_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Incognito is decided by the window label, never by the page.
fn is_incognito(window: &WebviewWindow) -> bool {
    window.label().starts_with("incognito-")
}

fn err(e: impl ToString) -> String {
    e.to_string()
}

/// Accept pasted paths like "~/Comics" or "file:///home/me/Comics".
fn expand(path: &str) -> PathBuf {
    let path = path.trim().trim_start_matches("file://");
    match path.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

#[tauri::command]
async fn scan_library(path: String) -> Result<(String, Vec<Book>), String> {
    let path = std::fs::canonicalize(expand(&path)).map_err(err)?;
    let books = library::scan_library(&path).map_err(err)?;
    Ok((path.to_string_lossy().into_owned(), books))
}

#[tauri::command]
async fn list_chapters(path: String) -> Result<Vec<Chapter>, String> {
    library::list_chapters(Path::new(&path)).map_err(err)
}

#[tauri::command]
async fn list_pages(path: String) -> Result<Vec<Page>, String> {
    library::list_pages_sized(Path::new(&path)).map_err(err)
}

#[tauri::command]
async fn read_tags(library: String) -> TagFile {
    tags::read_tags(Path::new(&library))
}

#[tauri::command]
async fn write_tags(library: String, tags: TagFile) -> Result<(), String> {
    tags::write_tags(Path::new(&library), &tags).map_err(err)
}

#[tauri::command]
fn get_settings(store: State<Store>) -> Settings {
    store.load_settings()
}

#[tauri::command]
fn set_settings(store: State<Store>, settings: Settings) -> Result<(), String> {
    store.apply_settings(&settings).map_err(err)
}

#[tauri::command]
fn is_incognito_window(window: WebviewWindow) -> bool {
    is_incognito(&window)
}

#[tauri::command]
fn load_history(window: WebviewWindow, store: State<Store>) -> History {
    if is_incognito(&window) {
        return History::default();
    }
    store.load_history()
}

#[tauri::command]
fn record_history(window: WebviewWindow, store: State<Store>, visit: Visit) -> Result<bool, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    store.record_visit(&visit, is_incognito(&window), now).map_err(err)
}

#[tauri::command]
fn clear_history(store: State<Store>) -> Result<(), String> {
    store.clear_history().map_err(err)
}

#[tauri::command]
async fn open_incognito(app: tauri::AppHandle) -> Result<(), String> {
    let n = INCOGNITO_COUNT.fetch_add(1, Ordering::SeqCst) + 1;
    WebviewWindowBuilder::new(&app, format!("incognito-{n}"), WebviewUrl::App("index.html".into()))
        .title("Image Reader — Incognito")
        .inner_size(1280.0, 860.0)
        .min_inner_size(480.0, 360.0)
        .background_color(tauri::window::Color(17, 17, 17, 255))
        .build()
        .map(|_| ())
        .map_err(err)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            app.manage(Store::new(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_library,
            list_chapters,
            list_pages,
            read_tags,
            write_tags,
            get_settings,
            set_settings,
            is_incognito_window,
            load_history,
            record_history,
            clear_history,
            open_incognito
        ])
        .run(tauri::generate_context!())
        .expect("error while running Image Reader");
}
