# musicaly

A lightweight, offline-first **Windows 10/11 (64-bit)** desktop music player built in **100% Pure Rust** with **Apple Liquid Glass** styling and high-refresh-rate smooth motion.

- **No Electron, no WebView, no HTML/CSS/JavaScript.**
- **Zero streaming, accounts, ads, or telemetry.**
- **Target:** `x86_64-pc-windows-msvc` only.

## Features

- **Now Playing View:** Frameless Windows 11 window with DWM rounded corners & shadow, animated multi-orb ambient mesh WGSL shader extracted from album art, floating Liquid Glass pill control dock, edge-to-edge bottom seekbar, and minimalist top header (`⌄` | `••• | − □ ×`).
- **Library View:** Tabs (*All Tracks, Albums, Artists, Folders, Playlists, Favorites*), instant search, sorting, SQLite index, recursive scanner, live folder watcher.
- **Synced Lyrics Overlay:** `.lrc` / `.elrc` / `.txt` and embedded lyrics with click-to-seek.
- **Queue Drawer:** Slide-over Up Next drawer with reorder, remove, and *Save Playlist*.
- **Settings & 10-Band EQ:** Local music folders, WASAPI output device switcher, 10-band graphic EQ + preamp + ReplayGain, glass intensity slider, theme modes, Reduce Motion, minimize-to-tray.
- **Compact Mini Player:** Always-on-top capsule mode.
- **Windows Integration:** Single-instance named mutex + IPC *Open With* forwarding, SMTC media keys via `HWND`, optional tray icon, reveal in Windows Explorer, drag-and-drop files/folders.

## Supported Audio Formats

- **Native Pure Rust (`symphonia`):** `.flac`, `.wav`, `.wave`, `.alac`, `.m4a` (ALAC/AAC), `.aif`, `.aiff`, `.aifc`, `.caf`, `.mp3`, `.aac`, `.ogg`, `.oga`, `.webm`, `.mka`, `.mkv`, `.mp4`, `.3gp`
- **Optional Local `ffmpeg.exe` Fallback:** `.wv`, `.ape`, `.dsf`, `.dff`, `.wma`, `.tta`, `.tak`, `.amr`, `.ac3`, `.dts`, `.mpc`, `.spx`

## Data Layout (`%LOCALAPPDATA%\musicaly\`)

- `config.toml` — settings, audio device, EQ, window bounds, session recovery
- `library.db` — SQLite track index, favorites, playlists
- `cache\` — compressed album art thumbnails
- `logs\` — diagnostics directory

## Keyboard Shortcuts

- `Space` — Play / Pause
- `←` / `→` — Seek ±5s (`Shift+←` / `Shift+→` for Previous / Next)
- `↑` / `↓` — Volume ±5%
- `M` — Mute
- `L` — Lyrics overlay
- `Q` — Queue drawer
- `S` — Shuffle
- `R` — Repeat mode (Off → All → One)
- `F` — Favorite current track
- `Tab` — Toggle Now Playing / Library
- `Esc` — Close open overlays

## Cloud Build (GitHub Actions)

This repository includes `.github/workflows/build.yml` targeting **`windows-latest`** (`x86_64-pc-windows-msvc`):
- Runs `cargo check --all-targets`, `cargo test`, and `cargo build --release` with Cargo caching.
- Compiles the Windows Inno Setup installer (`dist\musicaly-setup.exe`) with version synced from `Cargo.toml`.
- Uploads `dist\musicaly-setup.exe` as the `musicaly-installer-windows-x64` workflow artifact on every push/PR to `main`.
- Automatically publishes a GitHub Release with `musicaly-setup.exe` attached when pushing a `v*` tag (e.g., `v0.1.0`).
- Zero external CLI tools required during the Rust build (`build.rs` generates `musicaly.ico` from `assets/app_icon.svg` in pure Rust using `resvg`, `tiny-skia`, and `ico`).

## Installing on Windows

Download `musicaly-setup.exe` from the latest GitHub Release or the `musicaly-installer-windows-x64` workflow artifact and run it.

- Installs per-user by default (no admin prompt required), with an optional dialog to install for all users.
- Includes optional Desktop shortcut and *Open With / Audio File Associations* for common lossless and lossy audio formats.
- Runtime diagnostics and panic logs are written to `%LOCALAPPDATA%\musicaly\logs\`.

## License

MIT
