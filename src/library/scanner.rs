use std::collections::HashSet;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::audio::formats::is_supported_audio_file;
use crate::library::db::TrackRecord;
use crate::library::metadata::extract_metadata;

/// Scan folders recursively for supported audio files, deduplicating canonical paths.
pub fn scan_folders(folders: &[PathBuf]) -> Vec<TrackRecord> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();

    for folder in folders {
        if !folder.exists() {
            continue;
        }
        for entry in WalkDir::new(folder).follow_links(false).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_supported_audio_file(path) {
                continue;
            }
            let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            if !seen.insert(key) {
                continue;
            }
            let meta = extract_metadata(path);
            tracks.push(meta.record);
        }
    }

    tracks
}

/// Collect audio files from a mix of dropped files and folders.
pub fn expand_dropped_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_file() && is_supported_audio_file(path) {
            out.push(path.clone());
        } else if path.is_dir() {
            for entry in WalkDir::new(path).follow_links(false).into_iter().flatten() {
                let p: &Path = entry.path();
                if entry.file_type().is_file() && is_supported_audio_file(p) {
                    out.push(p.to_path_buf());
                }
            }
        }
    }
    out
}
