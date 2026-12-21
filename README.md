# musicaly

A lightweight, offline-first **Windows 10/11 (64-bit)** desktop music player built in **100% Pure Rust** with **Apple Liquid Glass** styling and high-refresh-rate smooth motion.

- **No Electron, no WebView, no HTML/CSS/JavaScript.**
- **Zero streaming, accounts, ads, or telemetry.**
- **Target:** `x86_64-pc-windows-msvc` only.

## Project Status

Phase 0 (repository setup & crate plan) complete.

## Planned Audio Formats

- **Lossless / Hi-Res:** `.flac`, `.wav`, `.wave`, `.alac`, `.m4a` (ALAC/AAC), `.aif`, `.aiff`, `.aifc`, `.wv`, `.ape`, `.dsf`, `.dff`, `.caf`, `.tta`, `.tak`
- **Lossy / Containers:** `.mp3`, `.aac`, `.ogg`, `.oga`, `.opus`, `.wma`, `.webm`, `.mka`, `.mkv` (audio), `.mp4` (audio), `.3gp`, `.amr`, `.ac3`, `.dts`, `.mpc`, `.spx`

## Windows Prerequisites

- Windows 10/11 (64-bit)
- Rust toolchain (`x86_64-pc-windows-msvc`) + Visual Studio C++ Build Tools
- GitHub CLI (`gh`) for repository creation and releases

## Build

```powershell
cargo build --release
```

The portable binary is output to `target\release\musicaly.exe`.

## License

TBD
