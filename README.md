# Image Reader

Fast, dark, no-nonsense reader for comics stored as folders of images.

- Pick a folder (or paste its path): every subfolder is a book. A book's
  images are its pages; if it holds subfolders instead (`Ch.001`, `Chapter 2`,
  `c3`, `Vol 1/Ch 4` …) those are chapters, ordered by their numbers whatever
  the prefix. Pages sort naturally, so `1, 2, 10` and `001, 002, 010` both work.
- Formats: jpg, jpeg, png, webp, gif, bmp, avif — mixed freely.
- Reading modes: scroll, single page, double page. Zoom: fit width / height /
  page, original, and free zoom.
- Tags are saved in `.image-reader-tags.json` inside the library folder, so they
  travel with your comics.
- History (last library, page per book) is on by default. Settings lets you
  pause it, clear it, or turn it off (which deletes it).
- Incognito window (`Ctrl+Shift+N`): never reads or writes history.

## Install

From this folder, as your normal user:

```bash
./install.sh
```

It installs the build dependencies (asks for sudo), Rust if missing, builds the
app and installs the resulting `.deb`. Needs WebKitGTK 4.1: Ubuntu 22.04+,
Debian 12+, Linux Mint 21+, Pop!_OS 22.04+.

Already have the `.deb`? `sudo apt install ./image-reader_0.2.0_amd64.deb`
pulls its runtime dependencies by itself.

Uninstall: `sudo apt remove image-reader`.

## Keys

| Key | Action |
| --- | --- |
| `←` `→` / click left or right half | previous / next page |
| `Space` / `Shift+Space`, `PgUp` / `PgDn` | scroll a screen (turns the page at the edge) |
| `Home` / `End` | first / last page of the chapter |
| `]` / `[` | next / previous chapter (turning past the last page also moves on) |
| `1` `2` `3` | scroll / single / double mode |
| `W` `H` `P` `O` | fit width / height / page / original |
| `+` `-` `0`, `Ctrl+wheel` | zoom in / out / reset |
| `F` or `F11` | fullscreen |
| `Esc` | leave fullscreen, else back to library |
| `Ctrl+Shift+N` | new incognito window |

Right-click a cover (or its **Tags** button) to edit its tags.

## Build

One-time build dependencies:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Then:

```bash
npm install
npm run tauri build -- --bundles deb
```

The package lands in `target/release/bundle/deb/`.

Tests (no WebKit needed): `cargo test -p reader-core`.

Change the icon: replace `icon-source.png`, then `npx tauri icon icon-source.png -o src-tauri/icons`.
