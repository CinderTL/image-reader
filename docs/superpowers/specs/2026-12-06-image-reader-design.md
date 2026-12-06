# Image Reader — Design

Date: 2026-12-06

## Intent

A small, fast, dark-mode Linux desktop app for reading comics stored as folders of
images. The UI exists only to get out of the way: the user looks at images, not
chrome. It installs as a proper `.deb` with a name and icon, and runs with one
command.

## Goals

- Opens to an empty workspace with a single **Select folder** button (first run,
  or history off/paused-empty, or incognito).
- Selected folder = **library**. Each direct subfolder = **book**. Images inside a
  book = **pages**.
- Library view shows every book as a cover (first page image) with its name.
- Pages ordered by natural sort: `1, 2, 10` / `01, 02` / `001, 002` all order
  correctly; mixed formats inside a book are fine.
- Supported formats: jpg, jpeg, png, webp, gif, bmp, avif (case-insensitive).
- Reading modes: **Scroll** (continuous vertical), **Single page**, **Double page**.
- Zoom options like online readers: **Fit width**, **Fit height**, **Fit page**,
  **Original (100%)**, plus free zoom in/out (Ctrl+wheel, `+`/`-`, `0` reset).
- **Tags** per book, saved in one file in the library root so tag data travels with
  the comics. Library can be filtered by tag and searched by name.
- **History, normal by default**: the app remembers everything — last library,
  last-opened book, page position per book, reading mode and zoom, recently read.
  Reopening the app restores the last library.
- **Settings**:
  - History **On/Off**. Turning off wipes all history immediately and stops
    recording. Turning back on starts fresh; wiped data never returns.
  - History **Pause**: keeps existing history, records nothing new until resumed.
  - **Clear history** button: wipes now, recording continues.
- **Incognito window**: opened from the main window. Starts empty, reads no
  history, writes no history. Closing it leaves no trace. Normal and incognito
  windows can be open at the same time.
- Fast and responsive on libraries of hundreds of books.

## Non-goals

- No archive formats (cbz/cbr/zip/pdf). Folders of images only.
- No thumbnail cache, no database, no metadata scraping, no editing images.
- No right-to-left / manga mode in v1.
- No pretty UI work beyond dark, clean and readable.

## Anti-goals (failure even if it "works")

- Incognito window leaking anything into history.
- History surviving an Off toggle or Clear.
- Heavy footprint (Electron-sized install or RAM).
- Sluggish page turns or scroll stutter on large images.

## Constraints

- Linux only, packaged as `.deb`, installed with
  `sudo apt install ./image-reader_<version>_amd64.deb`.
- Runtime depends on WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`), present on
  Ubuntu 22.04+, Debian 12+, Linux Mint 21+, Pop!_OS 22.04+ and derivatives.
  Older distros are not supported. apt pulls dependencies automatically.
- Build machine needs once: `sudo apt install libwebkit2gtk-4.1-dev
  build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev`.

## Approaches considered

1. **Tauri v2 (Rust + system WebKit, HTML/JS UI)** — ~5–10 MB, low RAM, native
   decoding of every listed format, built-in `.deb` bundler and multi-window.
   Cost: one-time apt install of WebKit dev libraries on the build machine.
2. **Electron** — easiest, no extra deps, but ~100 MB+ install and 150 MB+ idle
   RAM; contradicts "extremely lightweight".
3. **Python + GTK4** — light and native, but smooth zoom/scroll reading is a lot of
   hand work, webp depends on system loaders, `.deb` packaging is manual.

**Picked: Tauri v2.** User asked for stable, fast, any `.deb` environment, simple
install command. Tauri is the only option meeting all of these at once.

## Design decisions

### Architecture

- **Rust backend** (Tauri commands) owns all disk access:
  - `scan_library(path)` → list of books `{name, path, cover, pageCount}`,
    books natural-sorted by name, cover = first page.
  - `list_pages(bookPath)` → natural-sorted absolute page paths.
  - `read_tags(libraryPath)` / `write_tags(libraryPath, tags)`.
  - `load_state()` / `save_state(state)` / `clear_history()` for history and
    settings.
  - `open_incognito_window()`.
- **Frontend**: plain HTML/CSS/JS, no framework, no bundler. Tauri's global API
  (`withGlobalTauri`) used directly. Keeps the app tiny and startup instant.
- **Images** load via Tauri's asset protocol (`convertFileSrc`), so the WebView
  streams files straight from disk with native decoding. Asset scope allows
  reading files the user picks (any path).
- Covers and scroll-mode pages use `loading="lazy"` + `decoding="async"` so big
  libraries/books don't decode everything at once. Single/double mode preloads
  the next 2 pages.

### Tags file

- Path: `<library>/.image-reader-tags.json` (hidden so it doesn't show up as a
  book or clutter the folder).
- Format: `{"version": 1, "books": {"<folder name>": ["tag", ...]}}`. Keyed by
  folder name (relative), so moving the whole library keeps tags.
- Written atomically (temp file + rename). Read fresh every time a library is
  opened, in both normal and incognito windows.
- Tags are library data, not history: incognito windows **can** edit tags, and
  those edits are saved to the file. (Incognito only means no history.)
- If the library folder is read-only, tag editing shows an error and the app keeps
  working.

### History and settings

- Stored in the app's config dir: `~/.config/com.imagereader.reader/`
  - `settings.json`: `{historyEnabled: true, historyPaused: false}`.
  - `history.json`: `{lastLibrary, lastBook, books: {"<absolute book path>":
    {page, mode, zoom, lastRead}}, recent: [...]}`.
- Recording rule: write only when `historyEnabled && !historyPaused && window is
  not incognito`.
- Off → delete `history.json`, set `historyEnabled=false`. On → just flip the flag.
- Clear → delete `history.json`.
- On launch of a normal window with history: reopen `lastLibrary` if it still
  exists; book covers show a "continue at page N" badge; a **Continue** button
  opens `lastBook` at its saved page. If the folder is gone, show the empty
  workspace.
- Multiple normal windows: last write wins. Acceptable.

### UI

- Dark background (`#111`), light text, minimal top bar.
- **Empty workspace**: centered **Select folder** button. Top-right: settings
  gear, incognito button.
- **Library view**: top bar with library name, change-folder, search box, tag
  filter, settings, incognito. Grid of covers (fixed aspect, `object-fit: cover`)
  with name; right-click/tag icon on a cover → tag editor (add/remove, autocomplete
  from existing tags).
- **Reader view**: thin top bar (back, book name, page `N / M`, mode picker, zoom
  picker); auto-hides after inactivity, shows on mouse move.
- **Incognito window**: title "Image Reader — Incognito", subtle purple accent bar
  so it is obvious which window is which.
- Keyboard:
  - `←`/`→`, `PgUp`/`PgDn`, `Space`/`Shift+Space`: prev/next page (in scroll mode:
    scroll by a screen).
  - `Home`/`End`: first/last page.
  - `+`/`-`/`0`, Ctrl+wheel: zoom in/out/reset.
  - `1`/`2`/`3`: scroll / single / double mode.
  - `W`/`H`/`P`/`O`: fit width / height / page / original.
  - `F` or `F11`: fullscreen. `Esc`: exit fullscreen, else back to library.
  - `Ctrl+Shift+N`: new incognito window.
- Click left/right half of the page in single/double mode: prev/next.

### Packaging

- App name **Image Reader** (binary `image-reader`, identifier
  `com.imagereader.reader`). Desktop entry under Graphics/Viewer.
- `npm run tauri build -- --bundles deb` → `src-tauri/target/release/bundle/deb/
  image-reader_0.1.0_amd64.deb`.
- Icon: a placeholder icon ships until the user provides a generated one; then
  `npx tauri icon icon.png` regenerates all sizes.

### Testing

- Rust unit tests: natural sort, library scan (books, non-image files ignored,
  hidden files ignored, empty folders skipped), tags read/write round-trip and
  atomic write, history recording rules (off wipes, pause keeps, incognito never
  writes).
- Manual check of the built `.deb`: install, launch, open a sample library,
  both modes, zoom, tags, settings, incognito.

## Calls made by Claude (user can override)

- Name "Image Reader" and identifier `com.imagereader.reader`.
- Tags file name `.image-reader-tags.json`, hidden.
- Incognito windows can still edit tags (tags are library data).
- Double-page mode included; manga RTL excluded.
- Book folders with no images are hidden from the library.
- On launch, restore library view (not jump straight into the last book);
  a Continue button resumes the last book.

## Left to the builder

- Exact CSS, top-bar layout, auto-hide timing.
- Zoom step size and min/max.
- Natural sort implementation details (crate or hand-written).

## Update 2026-12-06: chapters, path entry, icon

- A book may hold chapter subfolders (any depth up to 4, e.g. `Vol 1/Ch 3`).
  Chapters sort by the sequence of numbers in their names (`c1 < Chapter 2 <
  Ch.10 < Ch.10.5`), names without numbers first. Images directly in a book with
  chapter folders become a first chapter and the cover.
- Reader: chapter picker, `[`/`]`, page-turn past the end moves chapter, scroll
  mode ends with a "Next chapter" button. History stores the chapter path.
- Folder path can be typed/pasted on the empty screen and in the library bar
  (`~` and `file://` accepted). The picker uses the desktop portal (native KDE
  dialog), falling back to zenity.
- Packaging: `productName` is `image-reader` so the desktop file
  `image-reader.desktop` matches the Wayland app id; the entry uses an absolute
  icon path so icon themes cannot shadow it.
