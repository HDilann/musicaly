use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::error::{MusicalyError, Result};

pub const APP_DIR_NAME: &str = "musicaly";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WasapiMode {
    #[default]
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    AdaptiveCoverDark,
    DeepMidnight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EqConfig {
    pub enabled: bool,
    pub preamp_db: f32,
    /// 10-band ISO graphic EQ gains in dB:
    /// 31, 62, 125, 250, 500, 1k, 2k, 4k, 8k, 16k Hz
    pub bands_db: [f32; 10],
    pub replay_gain: bool,
}

impl Default for EqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preamp_db: 0.0,
            bands_db: [0.0; 10],
            replay_gain: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowBounds {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub maximized: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            width: 1120.0,
            height: 760.0,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub music_folders: Vec<PathBuf>,
    pub audio_device: Option<String>,
    pub wasapi_mode: WasapiMode,
    pub crossfade_secs: f32,
    pub gapless: bool,
    pub fade_on_pause: bool,
    pub fade_on_track_switch: bool,
    pub fade_duration_ms: u32,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub eq: EqConfig,
    pub theme: ThemeMode,
    pub glass_intensity: f32,
    pub reduce_motion: bool,
    pub lyrics_blur: bool,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
    pub ffmpeg_path: Option<PathBuf>,
    pub last_track_path: Option<PathBuf>,
    pub last_position_secs: f64,
    pub last_queue: Vec<PathBuf>,
    pub window: WindowBounds,
    pub mini_always_on_top: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            music_folders: Vec::new(),
            audio_device: None,
            wasapi_mode: WasapiMode::Shared,
            crossfade_secs: 0.0,
            gapless: true,
            fade_on_pause: true,
            fade_on_track_switch: true,
            fade_duration_ms: 200,
            volume: 0.80,
            muted: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            eq: EqConfig::default(),
            theme: ThemeMode::AdaptiveCoverDark,
            glass_intensity: 0.72,
            reduce_motion: false,
            lyrics_blur: true,
            minimize_to_tray: false,
            start_minimized: false,
            ffmpeg_path: None,
            last_track_path: None,
            last_position_secs: 0.0,
            last_queue: Vec::new(),
            window: WindowBounds::default(),
            mini_always_on_top: true,
        }
    }
}

impl AppConfig {
    pub fn app_data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_DIR_NAME)
    }

    pub fn config_path() -> PathBuf {
        Self::app_data_dir().join("config.toml")
    }

    pub fn db_path() -> PathBuf {
        Self::app_data_dir().join("library.db")
    }

    pub fn cache_dir() -> PathBuf {
        Self::app_data_dir().join("cache")
    }

    pub fn logs_dir() -> PathBuf {
        Self::app_data_dir().join("logs")
    }

    pub fn ensure_dirs() -> Result<()> {
        fs::create_dir_all(Self::app_data_dir())?;
        fs::create_dir_all(Self::cache_dir())?;
        fs::create_dir_all(Self::logs_dir())?;
        Ok(())
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            match toml::from_str::<AppConfig>(&raw) {
                Ok(mut cfg) => {
                    cfg.volume = cfg.volume.clamp(0.0, 1.0);
                    cfg.crossfade_secs = cfg.crossfade_secs.clamp(0.0, 8.0);
                    cfg.fade_duration_ms = cfg.fade_duration_ms.clamp(20, 1000);
                    cfg.glass_intensity = cfg.glass_intensity.clamp(0.1, 1.0);
                    return cfg;
                }
                Err(err) => {
                    tracing::warn!("Failed to parse config.toml ({err}); using defaults");
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<()> {
        Self::ensure_dirs()?;
        let raw = toml::to_string_pretty(self)
            .map_err(|e| MusicalyError::Config(format!("serialize failed: {e}")))?;
        let path = Self::config_path();
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, raw)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }
}
