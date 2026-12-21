use std::ffi::c_void;
use std::sync::mpsc;
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};

#[derive(Debug, Clone)]
pub enum SmtcEvent {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SetPosition(Duration),
}

pub struct SmtcController {
    controls: MediaControls,
}

impl SmtcController {
    pub fn new(hwnd_raw: isize) -> Option<(Self, mpsc::Receiver<SmtcEvent>)> {
        let config = PlatformConfig {
            dbus_name: "musicaly",
            display_name: "musicaly",
            hwnd: Some(hwnd_raw as *mut c_void),
        };

        let mut controls = match MediaControls::new(config) {
            Ok(c) => c,
            Err(err) => {
                tracing::warn!("Failed to initialize Windows SMTC: {err:?}");
                return None;
            }
        };

        let (tx, rx) = mpsc::channel::<SmtcEvent>();
        if let Err(err) = controls.attach(move |event: MediaControlEvent| {
            let mapped = match event {
                MediaControlEvent::Play => Some(SmtcEvent::Play),
                MediaControlEvent::Pause => Some(SmtcEvent::Pause),
                MediaControlEvent::Toggle => Some(SmtcEvent::Toggle),
                MediaControlEvent::Next => Some(SmtcEvent::Next),
                MediaControlEvent::Previous => Some(SmtcEvent::Previous),
                MediaControlEvent::Stop => Some(SmtcEvent::Stop),
                MediaControlEvent::SetPosition(MediaPosition(dur)) => {
                    Some(SmtcEvent::SetPosition(dur))
                }
                _ => None,
            };
            if let Some(ev) = mapped {
                let _ = tx.send(ev);
            }
        }) {
            tracing::warn!("Failed to attach SMTC handler: {err:?}");
            return None;
        }

        Some((Self { controls }, rx))
    }

    pub fn update_metadata(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
        cover_url: Option<&str>,
    ) {
        let metadata = MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: Some(album),
            duration: if duration_secs > 0.0 {
                Some(Duration::from_secs_f64(duration_secs))
            } else {
                None
            },
            cover_url,
        };
        if let Err(err) = self.controls.set_metadata(metadata) {
            tracing::debug!("SMTC set_metadata error: {err:?}");
        }
    }

    pub fn set_playback(&mut self, playing: bool, position_secs: f64) {
        let progress = Some(MediaPosition(Duration::from_secs_f64(
            position_secs.max(0.0),
        )));
        let state = if playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        if let Err(err) = self.controls.set_playback(state) {
            tracing::debug!("SMTC set_playback error: {err:?}");
        }
    }
}
