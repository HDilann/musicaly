use std::path::Path;

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};

use crate::library::db::TrackRecord;

pub struct ExtractedMetadata {
    pub record: TrackRecord,
    pub cover_art: Option<Vec<u8>>,
    pub embedded_lyrics: Option<String>,
}

/// Read tags, audio properties, embedded cover art, and embedded lyrics via `lofty`.
/// Gracefully falls back to filename-derived fields if tags are missing or unreadable.
pub fn extract_metadata(path: &Path) -> ExtractedMetadata {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let codec = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| "AUDIO".into());

    let mut record = TrackRecord {
        id: 0,
        path: path.to_path_buf(),
        title: fallback_title,
        artist: String::new(),
        album: String::new(),
        track_no: None,
        year: None,
        duration_secs: 0.0,
        codec,
        sample_rate: None,
        bit_depth: None,
        bitrate_kbps: None,
        replay_gain_db: 0.0,
        favorite: false,
        hidden: false,
        date_added: 0,
    };

    let mut cover_art = None;
    let mut embedded_lyrics = None;

    match Probe::open(path).and_then(|p| p.read()) {
        Ok(tagged) => {
            let props = tagged.properties();
            record.duration_secs = props.duration().as_secs_f64();
            record.sample_rate = props.sample_rate();
            record.bit_depth = props.bit_depth().map(|b| b as u32);
            record.bitrate_kbps = props.overall_bitrate();

            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(title) = tag.title() {
                    let t = title.trim();
                    if !t.is_empty() {
                        record.title = t.to_string();
                    }
                }
                if let Some(artist) = tag.artist() {
                    record.artist = artist.trim().to_string();
                }
                if let Some(album) = tag.album() {
                    record.album = album.trim().to_string();
                }
                record.track_no = tag.track();
                record.year = tag.year();

                if let Some(rg) = tag.get_string(&ItemKey::ReplayGainTrackGain) {
                    record.replay_gain_db = parse_replay_gain_db(rg);
                }

                if let Some(lyr) = tag.get_string(&ItemKey::Lyrics) {
                    let trimmed = lyr.trim();
                    if !trimmed.is_empty() {
                        embedded_lyrics = Some(trimmed.to_string());
                    }
                }

                if let Some(pic) = tag.pictures().first() {
                    cover_art = Some(pic.data().to_vec());
                }
            }
        }
        Err(err) => {
            tracing::debug!("lofty metadata read failed for '{}': {err}", path.display());
        }
    }

    ExtractedMetadata {
        record,
        cover_art,
        embedded_lyrics,
    }
}

fn parse_replay_gain_db(raw: &str) -> f32 {
    raw.split_whitespace()
        .next()
        .and_then(|tok| tok.parse::<f32>().ok())
        .unwrap_or(0.0)
        .clamp(-18.0, 12.0)
}
