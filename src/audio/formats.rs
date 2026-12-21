use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatSupport {
    /// Decoded 100% natively in pure Rust via `symphonia`.
    NativePureRust,
    /// Requires an optional user-installed `ffmpeg.exe` on PATH or configured path.
    OptionalFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedFormat {
    Flac,
    Wav,
    Aiff,
    Mp3,
    Aac,
    AlacOrMp4,
    Ogg,
    Opus,
    MkvOrWebm,
    Caf,
    Wv,
    Ape,
    Dsf,
    Dff,
    Wma,
    Tta,
    Tak,
    Amr,
    Ac3,
    Dts,
    Mpc,
    Spx,
    Unknown,
}

pub const LOSSLESS_EXTENSIONS: &[&str] = &[
    "flac", "wav", "wave", "alac", "m4a", "aif", "aiff", "aifc", "wv", "ape", "dsf", "dff", "caf",
    "tta", "tak",
];

pub const LOSSY_EXTENSIONS: &[&str] = &[
    "mp3", "aac", "ogg", "oga", "opus", "wma", "webm", "mka", "mkv", "mp4", "3gp", "amr", "ac3",
    "dts", "mpc", "spx",
];

pub const ALL_SUPPORTED_EXTENSIONS: &[&str] = &[
    "flac", "wav", "wave", "alac", "m4a", "aif", "aiff", "aifc", "wv", "ape", "dsf", "dff", "caf",
    "tta", "tak", "mp3", "aac", "ogg", "oga", "opus", "wma", "webm", "mka", "mkv", "mp4", "3gp",
    "amr", "ac3", "dts", "mpc", "spx",
];

pub fn is_supported_audio_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    ALL_SUPPORTED_EXTENSIONS.contains(&lower.as_str())
}

pub fn support_tier_for_extension(ext: &str) -> FormatSupport {
    match ext.to_ascii_lowercase().as_str() {
        "flac" | "wav" | "wave" | "alac" | "m4a" | "aif" | "aiff" | "aifc" | "caf" | "mp3"
        | "aac" | "ogg" | "oga" | "webm" | "mka" | "mkv" | "mp4" | "3gp" => {
            FormatSupport::NativePureRust
        }
        _ => FormatSupport::OptionalFallback,
    }
}

/// Sniff audio container format using magic bytes, falling back to extension.
pub fn sniff_format(path: &Path) -> DetectedFormat {
    if let Ok(mut file) = File::open(path) {
        let mut header = [0u8; 32];
        if let Ok(n) = file.read(&mut header) {
            let detected = sniff_magic_bytes(&header[..n]);
            if detected != DetectedFormat::Unknown {
                return detected;
            }
        }
    }

    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("flac") => DetectedFormat::Flac,
        Some("wav" | "wave") => DetectedFormat::Wav,
        Some("aif" | "aiff" | "aifc") => DetectedFormat::Aiff,
        Some("mp3") => DetectedFormat::Mp3,
        Some("aac") => DetectedFormat::Aac,
        Some("alac" | "m4a" | "mp4" | "3gp") => DetectedFormat::AlacOrMp4,
        Some("ogg" | "oga") => DetectedFormat::Ogg,
        Some("opus") => DetectedFormat::Opus,
        Some("mkv" | "mka" | "webm") => DetectedFormat::MkvOrWebm,
        Some("caf") => DetectedFormat::Caf,
        Some("wv") => DetectedFormat::Wv,
        Some("ape") => DetectedFormat::Ape,
        Some("dsf") => DetectedFormat::Dsf,
        Some("dff") => DetectedFormat::Dff,
        Some("wma") => DetectedFormat::Wma,
        Some("tta") => DetectedFormat::Tta,
        Some("tak") => DetectedFormat::Tak,
        Some("amr") => DetectedFormat::Amr,
        Some("ac3") => DetectedFormat::Ac3,
        Some("dts") => DetectedFormat::Dts,
        Some("mpc") => DetectedFormat::Mpc,
        Some("spx") => DetectedFormat::Spx,
        _ => DetectedFormat::Unknown,
    }
}

pub fn sniff_magic_bytes(bytes: &[u8]) -> DetectedFormat {
    if bytes.len() >= 4 {
        if &bytes[0..4] == b"fLaC" {
            return DetectedFormat::Flac;
        }
        if &bytes[0..4] == b"OggS" {
            return DetectedFormat::Ogg;
        }
        if &bytes[0..4] == b"caff" {
            return DetectedFormat::Caf;
        }
        if &bytes[0..4] == b"wvpk" {
            return DetectedFormat::Wv;
        }
        if &bytes[0..4] == b"MAC " {
            return DetectedFormat::Ape;
        }
        if &bytes[0..4] == b"DSD " {
            return DetectedFormat::Dsf;
        }
        if &bytes[0..4] == b"FRM8" {
            return DetectedFormat::Dff;
        }
        if &bytes[0..4] == b"TTA1" {
            return DetectedFormat::Tta;
        }
        if &bytes[0..4] == b"tBaK" {
            return DetectedFormat::Tak;
        }
        if &bytes[0..4] == b"MPCK" || &bytes[0..3] == b"MP+" {
            return DetectedFormat::Mpc;
        }
        if bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
            return DetectedFormat::MkvOrWebm;
        }
        if bytes[0..4] == [0x30, 0x26, 0xB2, 0x75] {
            return DetectedFormat::Wma;
        }
        if &bytes[0..3] == b"ID3" {
            return DetectedFormat::Mp3;
        }
        if bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0 {
            return DetectedFormat::Mp3;
        }
        if bytes[0] == 0x0B && bytes[1] == 0x77 {
            return DetectedFormat::Ac3;
        }
        if bytes[0..4] == [0x7F, 0xFE, 0x80, 0x01] {
            return DetectedFormat::Dts;
        }
    }
    if bytes.len() >= 12 {
        if &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
            return DetectedFormat::Wav;
        }
        if &bytes[0..4] == b"FORM" && (&bytes[8..12] == b"AIFF" || &bytes[8..12] == b"AIFC") {
            return DetectedFormat::Aiff;
        }
        if &bytes[4..8] == b"ftyp" {
            return DetectedFormat::AlacOrMp4;
        }
    }
    if bytes.len() >= 6 && &bytes[0..6] == b"#!AMR\n" {
        return DetectedFormat::Amr;
    }
    DetectedFormat::Unknown
}

/// Detect whether an optional user-installed `ffmpeg.exe` is available.
pub fn locate_ffmpeg(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = configured {
        if p.exists() && p.is_file() {
            return Some(p.to_path_buf());
        }
    }

    let ok = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if ok {
        Some(PathBuf::from("ffmpeg"))
    } else {
        None
    }
}

/// Format a minimalist audio badge like `FLAC • 24-bit / 96 kHz` or `MP3 • 320 kbps`.
pub fn format_audio_badge(
    codec_label: &str,
    bit_depth: Option<u32>,
    sample_rate: Option<u32>,
    bitrate_kbps: Option<u32>,
) -> String {
    let codec = if codec_label.is_empty() {
        "AUDIO"
    } else {
        codec_label
    };

    if let (Some(bits), Some(sr)) = (bit_depth, sample_rate) {
        if bits > 0 && sr > 0 {
            let khz = if sr % 1000 == 0 {
                format!("{} kHz", sr / 1000)
            } else {
                format!("{:.1} kHz", sr as f32 / 1000.0)
            };
            return format!("{codec} • {bits}-bit / {khz}");
        }
    }

    if let Some(kbps) = bitrate_kbps {
        if kbps > 0 {
            return format!("{codec} • {kbps} kbps");
        }
    }

    if let Some(sr) = sample_rate {
        if sr > 0 {
            let khz = format!("{:.1} kHz", sr as f32 / 1000.0);
            return format!("{codec} • {khz}");
        }
    }

    codec.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_flac_and_wav_magic_bytes() {
        assert_eq!(sniff_magic_bytes(b"fLaC\x00\x00\x00\x22"), DetectedFormat::Flac);
        assert_eq!(
            sniff_magic_bytes(b"RIFF\x00\x00\x00\x00WAVEfmt "),
            DetectedFormat::Wav
        );
        assert_eq!(
            sniff_magic_bytes(b"FORM\x00\x00\x00\x00AIFFCOMM"),
            DetectedFormat::Aiff
        );
        assert_eq!(sniff_magic_bytes(b"ID3\x04\x00\x00\x00"), DetectedFormat::Mp3);
        assert_eq!(sniff_magic_bytes(b"OggS\x00\x02\x00\x00"), DetectedFormat::Ogg);
        assert_eq!(sniff_magic_bytes(b"wvpk\x00\x00\x00\x00"), DetectedFormat::Wv);
    }

    #[test]
    fn badge_formats_lossless_and_lossy() {
        assert_eq!(
            format_audio_badge("FLAC", Some(24), Some(96000), None),
            "FLAC • 24-bit / 96 kHz"
        );
        assert_eq!(
            format_audio_badge("MP3", None, Some(44100), Some(320)),
            "MP3 • 320 kbps"
        );
    }
}
