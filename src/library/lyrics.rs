use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub timestamp_secs: Option<f64>,
    pub text: String,
    /// Optional secondary / translation line sharing the same `.lrc` timestamp.
    pub secondary: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct LyricsDocument {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

impl LyricsDocument {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Find the index of the currently active synced lyric line for `position_secs`.
    pub fn active_index(&self, position_secs: f64) -> Option<usize> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let mut active = None;
        for (i, line) in self.lines.iter().enumerate() {
            if let Some(ts) = line.timestamp_secs {
                if ts <= position_secs + 0.05 {
                    active = Some(i);
                } else {
                    break;
                }
            }
        }
        active
    }
}

/// Load sidecar `.lrc`, `.elrc`, or `.txt` lyrics beside `audio_path`,
/// falling back to embedded lyrics text.
pub fn load_lyrics_for_track(audio_path: &Path, embedded: Option<&str>) -> LyricsDocument {
    for ext in ["lrc", "elrc", "txt"] {
        let sidecar = audio_path.with_extension(ext);
        if sidecar.exists() {
            if let Ok(content) = fs::read_to_string(&sidecar) {
                let doc = parse_lyrics(&content);
                if !doc.lines.is_empty() {
                    return doc;
                }
            }
        }
    }

    if let Some(raw) = embedded {
        return parse_lyrics(raw);
    }

    LyricsDocument::empty()
}

pub fn parse_lyrics(raw: &str) -> LyricsDocument {
    let mut synced_lines = Vec::new();
    let mut plain_lines = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut rest = trimmed;
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ts) = parse_lrc_timestamp(tag) {
                    timestamps.push(ts);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }

        let cleaned = strip_inline_elrc_tags(rest).trim().to_string();

        if !timestamps.is_empty() {
            for ts in timestamps {
                synced_lines.push(LyricLine {
                    timestamp_secs: Some(ts),
                    text: cleaned.clone(),
                    secondary: None,
                });
            }
        } else if !trimmed.starts_with('[') {
            plain_lines.push(LyricLine {
                timestamp_secs: None,
                text: cleaned,
                secondary: None,
            });
        }
    }

    if !synced_lines.is_empty() {
        synced_lines.sort_by(|a, b| {
            a.timestamp_secs
                .unwrap_or(0.0)
                .partial_cmp(&b.timestamp_secs.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Merge consecutive lines sharing the exact same timestamp into primary + secondary.
        let mut merged: Vec<LyricLine> = Vec::with_capacity(synced_lines.len());
        for line in synced_lines {
            if let Some(prev) = merged.last_mut() {
                if let (Some(t1), Some(t2)) = (prev.timestamp_secs, line.timestamp_secs) {
                    if (t1 - t2).abs() < 0.02 && prev.secondary.is_none() && !line.text.is_empty() {
                        prev.secondary = Some(line.text);
                        continue;
                    }
                }
            }
            merged.push(line);
        }

        LyricsDocument {
            synced: true,
            lines: merged,
        }
    } else {
        LyricsDocument {
            synced: false,
            lines: plain_lines,
        }
    }
}

fn parse_lrc_timestamp(tag: &str) -> Option<f64> {
    let (min_str, sec_str) = tag.split_once(':')?;
    let mins: f64 = min_str.trim().parse().ok()?;
    let secs: f64 = sec_str.trim().parse().ok()?;
    if mins < 0.0 || secs < 0.0 {
        return None;
    }
    Some(mins * 60.0 + secs)
}

fn strip_inline_elrc_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_angle = false;
    for ch in text.chars() {
        match ch {
            '<' => in_angle = true,
            '>' => in_angle = false,
            _ if !in_angle => out.push(ch),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lrc_and_finds_active_line() {
        let raw = "\
[ar:Demo Artist]
[00:05.00]First line
[00:12.50]Second line
[00:20.00]Third line
";
        let doc = parse_lyrics(raw);
        assert!(doc.synced);
        assert_eq!(doc.lines.len(), 3);
        assert_eq!(doc.active_index(4.0), None);
        assert_eq!(doc.active_index(6.0), Some(0));
        assert_eq!(doc.active_index(13.0), Some(1));
        assert_eq!(doc.active_index(25.0), Some(2));
    }

    #[test]
    fn strips_elrc_word_tags() {
        let raw = "[00:01.00]<00:01.20>Hello <00:01.50>world";
        let doc = parse_lyrics(raw);
        assert!(doc.synced);
        assert_eq!(doc.lines[0].text, "Hello world");
    }

    #[test]
    fn merges_bilingual_same_timestamp_lines() {
        let raw = "[00:05.00]I wanna get better\n[00:05.00]Aku ingin menjadi lebih baik\n";
        let doc = parse_lyrics(raw);
        assert_eq!(doc.lines.len(), 1);
        assert_eq!(doc.lines[0].text, "I wanna get better");
        assert_eq!(
            doc.lines[0].secondary.as_deref(),
            Some("Aku ingin menjadi lebih baik")
        );
    }
}
