use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MusicalyError {
    #[error("Audio device error: {0}")]
    AudioDevice(String),

    #[error("Decode error for '{path}': {reason}")]
    Decode { path: PathBuf, reason: String },

    #[error("Unsupported format for '{0}'")]
    UnsupportedFormat(PathBuf),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Metadata error: {0}")]
    Metadata(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, MusicalyError>;
