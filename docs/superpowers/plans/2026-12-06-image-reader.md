# Image Reader Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tauri v2 comic/image-folder reader for Linux, shipped as a `.deb`.

**Architecture:** Pure-Rust `reader-core` crate holds all disk logic (scan, natural sort, tags file, settings/history) with unit tests that build without WebKit. `src-tauri` is a thin shell exposing core functions as Tauri commands plus window management. UI is plain HTML/CSS/JS in `ui/`, no bundler, using `window.__TAURI__`.

**Tech Stack:** Rust 1.97, Tauri 2, tauri-plugin-dialog 2, serde/serde_json, tempfile (dev), Node 22 + `@tauri-apps/cli` 2.

**Spec:** `docs/superpowers/specs/2026-12-06-image-reader-design.md`

## Global Constraints

- App name `Image Reader`, binary `image-reader`, identifier `com.imagereader.reader`, version `0.1.0`.
- Tags file `<library>/.image-reader-tags.json`, format `{"version":1,"books":{"<folder name>":["tag"]}}`, atomic write.
- Config dir files: `settings.json` `{historyEnabled, historyPaused}`, `history.json` `{lastLibrary, lastBook, books:{<abs book path>:{page,mode,zoom,lastRead}}, recent:[]}`.
- Image extensions (case-insensitive): jpg jpeg png webp gif bmp avif.
- Only direct subfolders are books; only direct image files are pages; hidden entries (leading `.`) ignored; books without images hidden.
- Incognito windows never read or write history; they may edit tags.
- Dark UI. Commits go straight to `main`.

## Review Focus

- Paths with spaces/unicode (user's disk is `/run/media/.../Local Disk/...`) must load images → core test scans a dir with spaces; UI uses `convertFileSrc`.
- Corrupt or foreign tags JSON → app treats as empty and backs the bad file up to `.image-reader-tags.json.bak` before the first overwrite (test in Task 2).
- `.DS_Store`, `Thumbs.db`, `.txt`, nested folders inside a book → ignored (test in Task 1).
- Last library/book deleted between sessions → empty workspace / library, no crash (test in Task 3: `load_history` with missing file returns default; UI checks existence via `scan_library` error).
- Image that fails to decode → reader shows a dark "can't load" box sized like a page and keeps navigating (Task 6).

---

### Task 1: Workspace + natural sort + library scan

**Files:** Create `Cargo.toml` (workspace: `crates/reader-core`, `src-tauri`), `crates/reader-core/Cargo.toml`, `crates/reader-core/src/lib.rs`, `src/natsort.rs`, `src/library.rs`, `.gitignore` (`target/`, `node_modules/`).

**Interfaces — Produces:**
- `natsort::natural_cmp(a: &str, b: &str) -> Ordering` — digit runs compared numerically (leading zeros ignored, ties broken by length), text case-insensitive.
- `library::Book { name: String, path: String, cover: String, page_count: usize }` (serde, camelCase).
- `library::scan_library(root: &Path) -> io::Result<Vec<Book>>` sorted by `natural_cmp` on name.
- `library::list_pages(book: &Path) -> io::Result<Vec<String>>` absolute paths sorted by `natural_cmp`.

- [ ] Tests: `natural_cmp` orders `["10","2","1"]`→`1,2,10`; `["010","002","001"]`→`001,002,010`; `["page10.png","Page2.jpg"]`→`Page2,page10`. `scan_library` on tempdir `Lib With Space/{Comic 10, Comic 2, empty, .hidden}` + root `cover.jpg` returns names `["Comic 2","Comic 10"]`, cover = first page. `list_pages` ignores `.DS_Store`, `Thumbs.db`, `notes.txt`, subdir `extras/`, accepts `3.WEBP`, `1.jpg`, `02.png` → order `1.jpg, 02.png, 3.WEBP`.
- [ ] Run `cargo test -p reader-core` → fail; implement; → pass.
- [ ] Commit.

### Task 2: Tags file

**Files:** Create `crates/reader-core/src/tags.rs`.

**Interfaces — Produces:**
- `tags::TagFile { version: u32, books: BTreeMap<String, Vec<String>> }`.
- `tags::read_tags(library: &Path) -> TagFile` (missing/corrupt → default; never errors).
- `tags::write_tags(library: &Path, tags: &TagFile) -> io::Result<()>` — tags trimmed, deduped, sorted; empty lists dropped; write `<file>.tmp` then rename; if existing file is unparseable, copy it to `.bak` first.

- [ ] Tests: round-trip; missing → empty; corrupt `{nope` → empty and after write `.bak` contains `{nope`; dedupe `[" a","a","b"]`→`["a","b"]`; no `.tmp` left behind.
- [ ] Fail → implement → pass. Commit.

### Task 3: Settings + history

**Files:** Create `crates/reader-core/src/state.rs`.

**Interfaces — Produces:**
- `Settings { history_enabled: bool (default true), history_paused: bool }`, `BookProgress { page: usize, mode: String, zoom: String, last_read: u64 }`, `History { last_library: Option<String>, last_book: Option<String>, books: BTreeMap<String,BookProgress>, recent: Vec<String> }` (serde camelCase, `#[serde(default)]`).
- `Store::new(dir: PathBuf)`; `load_settings() -> Settings`; `save_settings(&Settings) -> io::Result<()>`; `load_history() -> History` (returns default when disabled or file missing); `record(&History, incognito: bool) -> io::Result<bool>` (writes only if enabled && !paused && !incognito; returns whether written; `recent` capped at 20); `clear_history() -> io::Result<()>`; `set_enabled(bool)` — false deletes `history.json`.

- [ ] Tests: default settings enabled; `record` writes when enabled; not when paused (existing file untouched); not when incognito; `set_enabled(false)` deletes file and `load_history` is default; re-enable does not restore; `clear_history` deletes; recent capped at 20.
- [ ] Fail → implement → pass. Commit.

### Task 4: Tauri shell

**Files:** `package.json` (devDep `@tauri-apps/cli@^2`, script `tauri`), `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,src/main.rs,icons/*}`.

**Interfaces — Produces (Tauri commands, JS `invoke` names):**
`scan_library(path) -> Book[]`, `list_pages(path) -> string[]`, `read_tags(library) -> TagFile`, `write_tags(library, tags)`, `get_settings() -> Settings`, `set_settings(settings)` (calls `set_enabled` semantics), `load_history(incognito) -> History`, `record_history(history, incognito)`, `clear_history()`, `open_incognito()`.

- `tauri.conf.json`: `frontendDist: "../ui"`, `withGlobalTauri: true`, window label `main` 1280x860 title `Image Reader`, `security.assetProtocol.enable: true` scope `["**"]`, CSP allowing `img-src 'self' asset: http://asset.localhost`, bundle targets `["deb"]`, deb category `Graphics`.
- `open_incognito` creates `WebviewWindow` label `incognito-<n>`, url `index.html?incognito=1`, title `Image Reader — Incognito`.
- Capability grants `core:default`, `dialog:allow-open` to `main` and `incognito-*`.
- Placeholder icon generated with `npx tauri icon` from a generated 1024px PNG.

- [ ] `cargo build -p image-reader` succeeds (requires WebKit dev libs).
- [ ] Commit.

### Task 5: UI — empty workspace, library, tags, settings

**Files:** `ui/index.html`, `ui/style.css`, `ui/app.js` (state + views), `ui/library.js`.

- Views: `empty` (Select folder, gear, incognito), `library` (top bar: name, change folder, search, tag filter, Continue, gear, incognito; cover grid with `loading=lazy`, resume badge, tag button → tag editor with datalist autocomplete), settings modal (History on/off, Pause, Clear).
- Incognito: purple top border, never calls `record_history`; `load_history(true)` returns empty.
- Startup (normal): if `lastLibrary` scans OK → library view, else empty.

- [ ] Manual check in `npm run tauri dev`. Commit.

### Task 6: UI — reader

**Files:** `ui/reader.js`, additions to `style.css`.

- Modes `scroll|single|double`; zoom `width|height|page|original` + numeric factor (step 0.1, range 0.25–5).
- Keys per spec; click halves; auto-hide bar after 2s idle; page counter tracks the page nearest viewport top in scroll mode (IntersectionObserver).
- Preload next 2 pages in single/double. Broken image → `.broken` placeholder.
- On page/mode/zoom change, debounce 500 ms → `record_history` (normal windows only).

- [ ] Manual check. Commit.

### Task 7: Package

**Files:** `README.md` (build deps, build cmd, install cmd, icon replacement).

- [ ] `npm run tauri build -- --bundles deb` → `target/release/bundle/deb/image-reader_0.1.0_amd64.deb`.
- [ ] `dpkg-deb -I` shows `Depends` with `libwebkit2gtk-4.1-0`; `dpkg-deb -c` lists `/usr/bin/image-reader`, `.desktop`, icons.
- [ ] Commit.
