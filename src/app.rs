use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{
    button, column, container, image, mouse_area, row, shader, slider, stack, text, Space,
};
use iced::window;
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};

use crate::audio::engine::{AudioEngine, EngineEvent};
use crate::audio::formats::is_supported_audio_file;
use crate::config::{AppConfig, RepeatMode, ThemeMode, WasapiMode};
use crate::library::artwork::{AmbientPalette, ArtworkCache};
use crate::library::db::{LibraryDb, PlaylistRecord, TrackRecord};
use crate::library::lyrics::{load_lyrics_for_track, LyricsDocument};
use crate::library::metadata::extract_metadata;
use crate::library::scanner::{expand_dropped_paths, scan_folders};
use crate::library::watcher::LibraryWatcher;
use crate::os::smtc::{SmtcController, SmtcEvent};
use crate::os::tray::{TrayAction, TrayController};
use crate::os::window as os_window;
use crate::ui::animation::{ease_out_cubic, Spring};
use crate::ui::shaders::AmbientMeshProgram;
use crate::ui::theme;
use crate::ui::views::library::{self, LibraryTab, SortOrder};
use crate::ui::views::lyrics_view::LyricsAnimState;
use crate::ui::views::{lyrics_view, mini_player, now_playing, queue_drawer, settings_eq};
use crate::ui::widgets::pill_dock::{self, PillDockProps};
use crate::ui::widgets::{icons, seekbar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveView {
    NowPlaying,
    Library,
    MiniPlayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePopover {
    None,
    HeaderMenu,
    DockMenu,
    Volume,
    AudioDevices,
}

#[derive(Debug, Clone)]
pub enum Message {
    Tick(Instant),
    WindowIdFetched(Option<window::Id>),
    WindowHandleReady(Option<isize>),
    MinimizeWindow,
    ToggleMaximize,
    CloseWindow,
    KeyPressed(Key, Modifiers),
    FileDropped(PathBuf),
    CursorMovedNormalized(f32, f32),
    WindowFocusChanged(bool),
    TrafficHover(bool),
    WindowResized(f32, f32),
    WindowMoved(f32, f32),
    WindowCloseRequested,

    // Navigation & panels
    SwitchToLibrary,
    SwitchToNowPlaying,
    ToggleMiniPlayer,
    ToggleLyrics,
    ToggleQueue,
    ToggleSettings,
    ToggleDeviceMenu,
    ToggleVolumePopup,
    ToggleTopMenu,
    ToggleDockMenu,
    ClosePopovers,
    CloseOverlays,
    CoverHovered(bool),
    MiniAreaPressed,
    ToggleMiniPin,

    // Playback
    TogglePlay,
    NextTrack,
    PrevTrack,
    SeekTo(f64),
    ToggleShuffle,
    CycleRepeat,
    SetVolume(f32),
    ToggleMute,
    ToggleFavoriteCurrent,
    HideCurrentTrack,
    RevealCurrentInExplorer,

    // Library
    LibraryTabSelected(LibraryTab),
    LibrarySearchChanged(String),
    LibrarySortSelected(SortOrder),
    PlayTrackById(i64),
    ToggleFavoriteById(i64),
    AddMusicFolder,
    FolderPicked(Option<PathBuf>),
    RemoveMusicFolder(usize),
    RescanFinished(Vec<TrackRecord>),

    // Queue
    PlayQueueIndex(usize),
    MoveQueueUp(usize),
    MoveQueueDown(usize),
    RemoveQueueIndex(usize),
    SaveQueueAsPlaylist,

    // Settings / Audio
    SelectAudioDevice(String),
    SetWasapiMode(WasapiMode),
    SetEqEnabled(bool),
    SetEqBand(usize, f32),
    SetPreamp(f32),
    SetReplayGain(bool),
    SetGlassIntensity(f32),
    SetTheme(ThemeMode),
    SetReduceMotion(bool),
    SetLyricsBlur(bool),
    LyricHovered(Option<usize>),
    LyricScrolled(f32),
    SetMinimizeToTray(bool),
    SetFadeOnPause(bool),
    SetFadeOnTrackSwitch(bool),
}

pub struct MusicalyApp {
    config: AppConfig,
    db: Option<LibraryDb>,
    engine: Option<AudioEngine>,
    artwork_cache: ArtworkCache,
    watcher: Option<LibraryWatcher>,
    smtc: Option<SmtcController>,
    smtc_rx: Option<mpsc::Receiver<SmtcEvent>>,
    tray: Option<TrayController>,
    ipc_rx: Option<mpsc::Receiver<String>>,
    window_id: Option<window::Id>,
    hwnd: Option<isize>,

    // State
    active_view: ActiveView,
    lyrics_open: bool,
    queue_open: bool,
    settings_open: bool,
    popover: ActivePopover,
    rendered_popover: ActivePopover,

    // Smooth UI motion springs (driven via window::frames only while unsettled)
    cover_hover_spring: Spring,
    queue_spring: Spring,
    popover_spring: Spring,
    view_switch_spring: Spring,
    traffic_hover_spring: Spring,
    lyrics_spring: Spring,
    lyrics_anim: LyricsAnimState,
    window_focused: bool,
    window_size: (f32, f32),
    bounds_dirty_since: Option<Instant>,
    last_frame_instant: Instant,
    last_mini_click: Option<Instant>,

    library_tab: LibraryTab,
    search_query: String,
    sort_order: SortOrder,
    tracks: Vec<TrackRecord>,
    playlists: Vec<PlaylistRecord>,
    queue: Vec<TrackRecord>,
    current_index: Option<usize>,

    current_cover: Option<image::Handle>,
    lyrics: LyricsDocument,
    position_secs: f64,
    duration_secs: f64,

    // Ambient shader animation
    start_instant: Instant,
    palette_from: AmbientPalette,
    palette_to: AmbientPalette,
    palette_progress: f32,
    pointer_norm: [f32; 2],

    // Devices & toast
    devices: Vec<String>,
    active_device: String,
    toast: Option<(String, Instant)>,
    last_save: Instant,
}

impl MusicalyApp {
    pub fn new(
        cli_path: Option<PathBuf>,
        ipc_rx: mpsc::Receiver<String>,
    ) -> (Self, Task<Message>) {
        let config = AppConfig::load();
        let db = LibraryDb::open(&AppConfig::db_path())
            .map_err(|e| tracing::error!("SQLite open failed: {e}"))
            .ok();
        crate::diagnostics::breadcrumb(&format!(
            "sqlite db initialized (ok={})",
            db.is_some()
        ));

        let tracks = db
            .as_ref()
            .and_then(|d| d.get_all_tracks().ok())
            .unwrap_or_default();
        let playlists = db
            .as_ref()
            .and_then(|d| d.list_playlists().ok())
            .unwrap_or_default();

        let devices = AudioEngine::list_output_devices();
        let active_device = config
            .audio_device
            .clone()
            .or_else(|| devices.first().cloned())
            .unwrap_or_else(|| "Default Output".into());

        let engine = AudioEngine::start(
            config.audio_device.clone(),
            config.wasapi_mode,
            config.volume,
            config.muted,
            config.eq.clone(),
            config.fade_on_pause,
            config.fade_on_track_switch,
            config.fade_duration_ms,
            config.ffmpeg_path.clone(),
        )
        .map_err(|e| tracing::error!("Audio engine start failed: {e}"))
        .ok();
        crate::diagnostics::breadcrumb(&format!(
            "audio engine initialized (ok={})",
            engine.is_some()
        ));

        let watcher = if config.music_folders.is_empty() {
            None
        } else {
            LibraryWatcher::start(&config.music_folders)
        };

        let tray = if config.minimize_to_tray {
            TrayController::new()
        } else {
            None
        };

        let initial_window_size = (
            config.window.width.max(720.0),
            config.window.height.max(520.0),
        );

        let mut app = Self {
            config,
            db,
            engine,
            artwork_cache: ArtworkCache::new(64),
            watcher,
            smtc: None,
            smtc_rx: None,
            tray,
            ipc_rx: Some(ipc_rx),
            window_id: None,
            hwnd: None,

            active_view: ActiveView::NowPlaying,
            lyrics_open: false,
            queue_open: false,
            settings_open: false,
            popover: ActivePopover::None,
            rendered_popover: ActivePopover::None,

            cover_hover_spring: Spring::new(0.0, 280.0, 26.0),
            queue_spring: Spring::new(0.0, 260.0, 26.0),
            popover_spring: Spring::new(0.0, 320.0, 28.0),
            view_switch_spring: Spring::new(1.0, 240.0, 24.0),
            traffic_hover_spring: Spring::new(0.0, 340.0, 28.0),
            lyrics_spring: Spring::new(0.0, 240.0, 24.0),
            lyrics_anim: LyricsAnimState::new(),
            window_focused: true,
            window_size: initial_window_size,
            bounds_dirty_since: None,
            last_frame_instant: Instant::now(),
            last_mini_click: None,

            library_tab: LibraryTab::AllTracks,
            search_query: String::new(),
            sort_order: SortOrder::Artist,
            tracks,
            playlists,
            queue: Vec::new(),
            current_index: None,

            current_cover: None,
            lyrics: LyricsDocument::empty(),
            position_secs: 0.0,
            duration_secs: 0.0,

            start_instant: Instant::now(),
            palette_from: AmbientPalette::neutral_dark(),
            palette_to: AmbientPalette::neutral_dark(),
            palette_progress: 1.0,
            pointer_norm: [0.5, 0.5],

            devices,
            active_device,
            toast: None,
            last_save: Instant::now(),
        };

        // Restore queue or load CLI track immediately.
        if let Some(open_path) = cli_path {
            if is_supported_audio_file(&open_path) {
                app.play_external_path(open_path, true);
            }
        } else if !app.tracks.is_empty() {
            app.queue = app.tracks.clone();
            if let Some(ref last) = app.config.last_track_path.clone() {
                if let Some(idx) = app.queue.iter().position(|t| &t.path == last) {
                    app.load_queue_index(idx, app.config.last_position_secs, false);
                }
            }
        }

        let init_task = window::get_latest().map(Message::WindowIdFetched);
        (app, init_task)
    }

    pub fn theme(&self) -> Theme {
        Theme::Dark
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let is_playing = self.engine.as_ref().map(|e| e.is_playing()).unwrap_or(false);
        let animating = self.has_active_animations();
        let ambient_live =
            is_playing && !self.config.reduce_motion && self.active_view != ActiveView::MiniPlayer;

        // Subscribe to monitor-Hz window::frames() while UI animations or live ambient
        // shader motion are active; drop to a light timer when idle to save CPU/GPU.
        let tick = if (animating && !self.config.reduce_motion) || ambient_live {
            window::frames().map(Message::Tick)
        } else {
            let interval_ms = if is_playing { 250 } else { 500 };
            iced::time::every(Duration::from_millis(interval_ms)).map(Message::Tick)
        };

        let keys = keyboard::on_key_press(|key, mods| Some(Message::KeyPressed(key, mods)));
        let win_events = iced::event::listen_with(|event, _status, _id| match event {
            iced::Event::Window(window::Event::FileDropped(path)) => {
                Some(Message::FileDropped(path))
            }
            iced::Event::Window(window::Event::Focused) => {
                Some(Message::WindowFocusChanged(true))
            }
            iced::Event::Window(window::Event::Unfocused) => {
                Some(Message::WindowFocusChanged(false))
            }
            iced::Event::Window(window::Event::Resized(size)) => {
                Some(Message::WindowResized(size.width, size.height))
            }
            iced::Event::Window(window::Event::Moved(pos)) => {
                Some(Message::WindowMoved(pos.x, pos.y))
            }
            iced::Event::Window(window::Event::CloseRequested) => {
                Some(Message::WindowCloseRequested)
            }
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Message::CursorMovedNormalized(
                    (position.x / 1120.0).clamp(0.0, 1.0),
                    (position.y / 760.0).clamp(0.0, 1.0),
                ))
            }
            _ => None,
        });

        Subscription::batch([tick, keys, win_events])
    }

    fn has_active_animations(&self) -> bool {
        self.palette_progress < 1.0
            || self.toast.is_some()
            || !self.cover_hover_spring.is_settled()
            || !self.queue_spring.is_settled()
            || !self.popover_spring.is_settled()
            || !self.view_switch_spring.is_settled()
            || !self.traffic_hover_spring.is_settled()
            || !self.lyrics_spring.is_settled()
            || (self.lyrics_open && !self.lyrics_anim.is_settled())
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Tick(now) => {
                let dt = now
                    .duration_since(self.last_frame_instant)
                    .as_secs_f32()
                    .clamp(0.0, 0.05);
                self.last_frame_instant = now;

                if self.config.reduce_motion {
                    self.cover_hover_spring.snap(self.cover_hover_spring.target);
                    self.queue_spring.snap(self.queue_spring.target);
                    self.popover_spring.snap(self.popover_spring.target);
                    self.view_switch_spring.snap(self.view_switch_spring.target);
                    self.traffic_hover_spring.snap(self.traffic_hover_spring.target);
                    self.lyrics_spring.snap(self.lyrics_spring.target);
                    self.palette_progress = 1.0;
                } else {
                    self.cover_hover_spring.tick(dt);
                    self.queue_spring.tick(dt);
                    self.popover_spring.tick(dt);
                    self.view_switch_spring.tick(dt);
                    self.traffic_hover_spring.tick(dt);
                    self.lyrics_spring.tick(dt);
                    if self.lyrics_open || self.lyrics_spring.value > 0.005 {
                        let active = self.lyrics.active_index(self.position_secs);
                        self.lyrics_anim.tick(
                            &self.lyrics,
                            active,
                            dt,
                            self.config.reduce_motion,
                            self.config.lyrics_blur,
                        );
                    }
                    if self.palette_progress < 1.0 {
                        self.palette_progress = (self.palette_progress + dt * 1.4).min(1.0);
                    }
                }
                if self.popover == ActivePopover::None && self.popover_spring.value <= 0.005 {
                    self.rendered_popover = ActivePopover::None;
                }
                if let Some((_, expires)) = &self.toast {
                    if now >= *expires {
                        self.toast = None;
                    }
                }
                let engine_events: Vec<EngineEvent> = if let Some(ref engine) = self.engine {
                    self.position_secs = engine.position_secs();
                    std::iter::from_fn(|| engine.try_recv_event()).collect()
                } else {
                    Vec::new()
                };
                for ev in engine_events {
                    match ev {
                        EngineEvent::TrackLoaded { duration_secs, .. } => {
                            if duration_secs > 0.0 {
                                self.duration_secs = duration_secs;
                            }
                        }
                        EngineEvent::TrackEnded => {
                            self.advance_after_track_end();
                        }
                        EngineEvent::PlaybackError(err) => {
                            self.show_toast(err);
                        }
                        EngineEvent::DeviceChanged(name) => {
                            self.active_device = name;
                        }
                    }
                }
                // Poll SMTC events.
                if let Some(rx) = &self.smtc_rx {
                    let events: Vec<SmtcEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
                    for ev in events {
                        match ev {
                            SmtcEvent::Play => {
                                if let Some(e) = &self.engine {
                                    e.play();
                                }
                            }
                            SmtcEvent::Pause => {
                                if let Some(e) = &self.engine {
                                    e.pause();
                                }
                            }
                            SmtcEvent::Toggle => self.toggle_play(),
                            SmtcEvent::Next => self.next_track(),
                            SmtcEvent::Previous => self.prev_track(),
                            SmtcEvent::Stop => {
                                if let Some(e) = &self.engine {
                                    e.stop();
                                }
                            }
                            SmtcEvent::SetPosition(dur) => {
                                if let Some(e) = &self.engine {
                                    e.seek(dur.as_secs_f64());
                                }
                            }
                        }
                    }
                }
                // Poll tray icon actions.
                let tray_actions: Vec<TrayAction> = if let Some(tray) = &self.tray {
                    std::iter::from_fn(|| tray.try_recv()).collect()
                } else {
                    Vec::new()
                };
                for action in tray_actions {
                    match action {
                        TrayAction::Show => {
                            if let Some(hwnd) = self.hwnd {
                                os_window::focus_window(hwnd);
                            }
                        }
                        TrayAction::TogglePlay => self.toggle_play(),
                        TrayAction::Next => self.next_track(),
                        TrayAction::Previous => self.prev_track(),
                        TrayAction::Quit => {
                            self.persist_session();
                            return iced::exit();
                        }
                    }
                }
                // Poll single-instance IPC messages.
                if let Some(rx) = &self.ipc_rx {
                    let msgs: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
                    for payload in msgs {
                        if payload == "__FOCUS__" {
                            if let Some(hwnd) = self.hwnd {
                                os_window::focus_window(hwnd);
                            }
                        } else {
                            let path = PathBuf::from(payload);
                            if is_supported_audio_file(&path) {
                                self.play_external_path(path, true);
                                if let Some(hwnd) = self.hwnd {
                                    os_window::focus_window(hwnd);
                                }
                            }
                        }
                    }
                }
                // Poll live library watcher.
                let mut changed = false;
                if let Some(watcher) = &self.watcher {
                    while let Some(path) = watcher.try_recv_change() {
                        if is_supported_audio_file(&path) {
                            changed = true;
                        }
                    }
                }
                if changed && !self.config.music_folders.is_empty() {
                    let folders = self.config.music_folders.clone();
                    return Task::perform(
                        async move { tokio::task::spawn_blocking(move || scan_folders(&folders)).await.unwrap_or_default() },
                        Message::RescanFinished,
                    );
                }

                // Debounced save ~400 ms after resize/move finishes.
                if let Some(dirty_at) = self.bounds_dirty_since {
                    if now.duration_since(dirty_at) >= Duration::from_millis(400) {
                        self.bounds_dirty_since = None;
                        self.persist_session();
                    }
                }

                // Periodically persist playback position.
                if now.duration_since(self.last_save) >= Duration::from_secs(10) {
                    self.persist_session();
                    self.last_save = now;
                }
                Task::none()
            }
            Message::WindowIdFetched(Some(id)) => {
                self.window_id = Some(id);
                window::run_with_handle(id, |handle| {
                    Message::WindowHandleReady(os_window::extract_hwnd(&handle))
                })
            }
            Message::WindowIdFetched(None) => Task::none(),
            Message::WindowHandleReady(Some(hwnd)) => {
                self.hwnd = Some(hwnd);
                os_window::apply_dwm_styling(hwnd);
                if let Some((ctrl, rx)) = SmtcController::new(hwnd) {
                    self.smtc = Some(ctrl);
                    self.smtc_rx = Some(rx);
                }
                crate::diagnostics::breadcrumb(&format!(
                    "DWM / SMTC / tray initialized (hwnd={hwnd}, smtc={}, tray={})",
                    self.smtc.is_some(),
                    self.tray.is_some()
                ));
                if self.config.window.maximized {
                    if let Some(id) = self.window_id {
                        return window::maximize(id, true);
                    }
                }
                Task::none()
            }
            Message::WindowHandleReady(None) => Task::none(),
            Message::MinimizeWindow => {
                if let Some(id) = self.window_id {
                    window::minimize(id, true)
                } else {
                    Task::none()
                }
            }
            Message::ToggleMaximize => {
                self.config.window.maximized = !self.config.window.maximized;
                self.persist_session();
                if let Some(id) = self.window_id {
                    window::toggle_maximize(id)
                } else {
                    Task::none()
                }
            }
            Message::WindowResized(w, h) => {
                // Reset transient lyrics hover state on resize so highlights never stick.
                self.lyrics_anim.set_hovered(None);
                // Only record main-window logical bounds when not in Mini Player and not maximized.
                if self.active_view != ActiveView::MiniPlayer && !self.config.window.maximized {
                    let cw = w.max(720.0);
                    let ch = h.max(520.0);
                    self.window_size = (cw, ch);
                    self.config.window.width = cw;
                    self.config.window.height = ch;
                    self.bounds_dirty_since = Some(Instant::now());
                } else if self.active_view != ActiveView::MiniPlayer {
                    self.window_size = (w, h);
                }
                Task::none()
            }
            Message::WindowMoved(x, y) => {
                if self.active_view != ActiveView::MiniPlayer && !self.config.window.maximized {
                    self.config.window.x = Some(x);
                    self.config.window.y = Some(y);
                    self.bounds_dirty_since = Some(Instant::now());
                }
                Task::none()
            }
            Message::WindowCloseRequested => {
                self.persist_session();
                if let Some(id) = self.window_id {
                    window::close(id)
                } else {
                    iced::exit()
                }
            }
            Message::CloseWindow => {
                self.persist_session();
                if self.config.minimize_to_tray {
                    if let Some(id) = self.window_id {
                        return window::minimize(id, true);
                    }
                }
                if let Some(id) = self.window_id {
                    window::close(id)
                } else {
                    iced::exit()
                }
            }
            Message::KeyPressed(key, mods) => self.handle_key(key, mods),
            Message::FileDropped(path) => {
                let files = expand_dropped_paths(&[path]);
                if let Some(first) = files.first().cloned() {
                    for p in files {
                        self.index_single_path(&p);
                    }
                    self.play_external_path(first, true);
                    self.show_toast("Added dropped audio");
                }
                Task::none()
            }
            Message::CursorMovedNormalized(x, y) => {
                self.pointer_norm = [x, y];
                Task::none()
            }
            Message::WindowFocusChanged(focused) => {
                self.window_focused = focused;
                Task::none()
            }
            Message::TrafficHover(hovered) => {
                let target = if hovered { 1.0 } else { 0.0 };
                if self.config.reduce_motion {
                    self.traffic_hover_spring.snap(target);
                } else {
                    self.traffic_hover_spring.set_target(target);
                }
                Task::none()
            }

            Message::SwitchToLibrary => {
                self.active_view = ActiveView::Library;
                self.lyrics_anim.set_hovered(None);
                self.settings_open = false;
                self.set_popover(ActivePopover::None);
                self.trigger_view_switch();
                Task::none()
            }
            Message::SwitchToNowPlaying => {
                self.active_view = ActiveView::NowPlaying;
                self.lyrics_anim.set_hovered(None);
                self.set_popover(ActivePopover::None);
                self.trigger_view_switch();
                if let Some(hwnd) = self.hwnd {
                    os_window::set_always_on_top(hwnd, false);
                }
                os_window::set_mini_mode_flag(false);
                Task::none()
            }
            Message::ToggleMiniPlayer => {
                self.set_popover(ActivePopover::None);
                self.queue_open = false;
                self.queue_spring.snap(0.0);
                if self.active_view == ActiveView::MiniPlayer {
                    self.active_view = ActiveView::NowPlaying;
                    os_window::set_mini_mode_flag(false);
                    if let Some(hwnd) = self.hwnd {
                        os_window::set_always_on_top(hwnd, false);
                    }
                    if let Some(id) = self.window_id {
                        return window::resize(
                            id,
                            iced::Size::new(
                                self.config.window.width.max(720.0),
                                self.config.window.height.max(520.0),
                            ),
                        );
                    }
                } else {
                    self.active_view = ActiveView::MiniPlayer;
                    os_window::set_mini_mode_flag(true);
                    if let Some(hwnd) = self.hwnd {
                        os_window::set_always_on_top(hwnd, self.config.mini_always_on_top);
                    }
                    if let Some(id) = self.window_id {
                        return window::resize(id, iced::Size::new(420.0, 92.0));
                    }
                }
                Task::none()
            }
            Message::MiniAreaPressed => {
                let now = Instant::now();
                let is_double = self
                    .last_mini_click
                    .map(|prev| now.duration_since(prev) < Duration::from_millis(350))
                    .unwrap_or(false);
                if is_double {
                    self.last_mini_click = None;
                    return self.update(Message::ToggleMiniPlayer);
                }
                self.last_mini_click = Some(now);
                if let Some(id) = self.window_id {
                    window::drag(id)
                } else {
                    Task::none()
                }
            }
            Message::ToggleMiniPin => {
                self.config.mini_always_on_top = !self.config.mini_always_on_top;
                if let Some(hwnd) = self.hwnd {
                    os_window::set_always_on_top(hwnd, self.config.mini_always_on_top);
                }
                self.persist_session();
                Task::none()
            }
            Message::CoverHovered(hovered) => {
                let target = if hovered { 1.0 } else { 0.0 };
                if self.config.reduce_motion {
                    self.cover_hover_spring.snap(target);
                } else {
                    self.cover_hover_spring.set_target(target);
                }
                Task::none()
            }
            Message::ToggleLyrics => {
                self.lyrics_open = !self.lyrics_open;
                self.settings_open = false;
                self.set_popover(ActivePopover::None);
                let target = if self.lyrics_open { 1.0 } else { 0.0 };
                if self.config.reduce_motion {
                    self.lyrics_spring.snap(target);
                } else {
                    self.lyrics_spring.set_target(target);
                }
                Task::none()
            }
            Message::ToggleQueue => {
                self.queue_open = !self.queue_open;
                self.settings_open = false;
                // Opening Up Next always dismisses any open dropdown menu to prevent overlap.
                self.set_popover(ActivePopover::None);
                let target = if self.queue_open { 1.0 } else { 0.0 };
                if self.config.reduce_motion {
                    self.queue_spring.snap(target);
                } else {
                    self.queue_spring.set_target(target);
                }
                Task::none()
            }
            Message::ToggleSettings => {
                self.settings_open = !self.settings_open;
                self.set_popover(ActivePopover::None);
                self.queue_open = false;
                self.queue_spring.set_target(0.0);
                Task::none()
            }
            Message::ToggleDeviceMenu => {
                if self.popover == ActivePopover::AudioDevices {
                    self.set_popover(ActivePopover::None);
                } else {
                    self.devices = AudioEngine::list_output_devices();
                    self.queue_open = false;
                    self.queue_spring.set_target(0.0);
                    self.set_popover(ActivePopover::AudioDevices);
                }
                Task::none()
            }
            Message::ToggleVolumePopup => {
                if self.popover == ActivePopover::Volume {
                    self.set_popover(ActivePopover::None);
                } else {
                    self.set_popover(ActivePopover::Volume);
                }
                Task::none()
            }
            Message::ToggleTopMenu => {
                if self.popover == ActivePopover::HeaderMenu {
                    self.set_popover(ActivePopover::None);
                } else {
                    self.queue_open = false;
                    self.queue_spring.set_target(0.0);
                    self.set_popover(ActivePopover::HeaderMenu);
                }
                Task::none()
            }
            Message::ToggleDockMenu => {
                if self.popover == ActivePopover::DockMenu {
                    self.set_popover(ActivePopover::None);
                } else {
                    self.queue_open = false;
                    self.queue_spring.set_target(0.0);
                    self.set_popover(ActivePopover::DockMenu);
                }
                Task::none()
            }
            Message::ClosePopovers => {
                self.set_popover(ActivePopover::None);
                Task::none()
            }
            Message::CloseOverlays => {
                self.lyrics_open = false;
                self.queue_open = false;
                if self.config.reduce_motion {
                    self.queue_spring.snap(0.0);
                } else {
                    self.queue_spring.set_target(0.0);
                }
                self.settings_open = false;
                self.set_popover(ActivePopover::None);
                Task::none()
            }

            Message::TogglePlay => {
                self.toggle_play();
                Task::none()
            }
            Message::NextTrack => {
                self.next_track();
                Task::none()
            }
            Message::PrevTrack => {
                self.prev_track();
                Task::none()
            }
            Message::SeekTo(secs) => {
                self.position_secs = secs;
                if let Some(engine) = &self.engine {
                    engine.seek(secs);
                }
                Task::none()
            }
            Message::ToggleShuffle => {
                self.config.shuffle = !self.config.shuffle;
                self.persist_session();
                Task::none()
            }
            Message::CycleRepeat => {
                self.config.repeat = self.config.repeat.next();
                self.persist_session();
                Task::none()
            }
            Message::SetVolume(vol) => {
                let v = vol.clamp(0.0, 1.0);
                self.config.volume = v;
                self.config.muted = v <= 0.001;
                if let Some(engine) = &self.engine {
                    engine.set_volume(v);
                    engine.set_muted(self.config.muted);
                }
                Task::none()
            }
            Message::ToggleMute => {
                self.config.muted = !self.config.muted;
                if let Some(engine) = &self.engine {
                    engine.set_muted(self.config.muted);
                }
                self.persist_session();
                Task::none()
            }
            Message::ToggleFavoriteCurrent => {
                if let Some(track) = self.current_track().cloned() {
                    self.toggle_favorite_path(&track.path, !track.favorite);
                }
                Task::none()
            }
            Message::HideCurrentTrack => {
                if let Some(track) = self.current_track().cloned() {
                    if let Some(db) = &self.db {
                        let _ = db.set_hidden(&track.path, true);
                    }
                    self.tracks.retain(|t| t.path != track.path);
                    self.next_track();
                    self.show_toast("Track hidden from library");
                }
                Task::none()
            }
            Message::RevealCurrentInExplorer => {
                if let Some(track) = self.current_track() {
                    os_window::reveal_in_explorer(&track.path);
                }
                Task::none()
            }

            Message::LibraryTabSelected(tab) => {
                self.library_tab = tab;
                Task::none()
            }
            Message::LibrarySearchChanged(q) => {
                self.search_query = q;
                Task::none()
            }
            Message::LibrarySortSelected(order) => {
                self.sort_order = order;
                self.sort_tracks();
                Task::none()
            }
            Message::PlayTrackById(id) => {
                if let Some(idx) = self.tracks.iter().position(|t| t.id == id) {
                    self.queue = self.tracks.clone();
                    self.load_queue_index(idx, 0.0, true);
                    self.active_view = ActiveView::NowPlaying;
                }
                Task::none()
            }
            Message::ToggleFavoriteById(id) => {
                if let Some(track) = self.tracks.iter().find(|t| t.id == id).cloned() {
                    self.toggle_favorite_path(&track.path, !track.favorite);
                }
                Task::none()
            }
            Message::AddMusicFolder => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Add Music Folder")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::FolderPicked,
            ),
            Message::FolderPicked(Some(folder)) => {
                if !self.config.music_folders.contains(&folder) {
                    self.config.music_folders.push(folder);
                    self.persist_session();
                }
                self.watcher = LibraryWatcher::start(&self.config.music_folders);
                let folders = self.config.music_folders.clone();
                self.show_toast("Scanning music library…");
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || scan_folders(&folders))
                            .await
                            .unwrap_or_default()
                    },
                    Message::RescanFinished,
                )
            }
            Message::FolderPicked(None) => Task::none(),
            Message::RemoveMusicFolder(idx) => {
                if idx < self.config.music_folders.len() {
                    self.config.music_folders.remove(idx);
                    self.persist_session();
                    self.watcher = LibraryWatcher::start(&self.config.music_folders);
                }
                Task::none()
            }
            Message::RescanFinished(found) => {
                if let Some(db) = &self.db {
                    for track in &found {
                        let _ = db.upsert_track(track);
                    }
                    if let Ok(all) = db.get_all_tracks() {
                        self.tracks = all;
                        self.sort_tracks();
                    }
                }
                if self.queue.is_empty() && !self.tracks.is_empty() {
                    self.queue = self.tracks.clone();
                    self.load_queue_index(0, 0.0, false);
                }
                self.show_toast(format!("Indexed {} tracks", self.tracks.len()));
                Task::none()
            }

            Message::PlayQueueIndex(idx) => {
                self.load_queue_index(idx, 0.0, true);
                Task::none()
            }
            Message::MoveQueueUp(idx) => {
                if idx > 0 && idx < self.queue.len() {
                    self.queue.swap(idx, idx - 1);
                    if self.current_index == Some(idx) {
                        self.current_index = Some(idx - 1);
                    } else if self.current_index == Some(idx - 1) {
                        self.current_index = Some(idx);
                    }
                }
                Task::none()
            }
            Message::MoveQueueDown(idx) => {
                if idx + 1 < self.queue.len() {
                    self.queue.swap(idx, idx + 1);
                    if self.current_index == Some(idx) {
                        self.current_index = Some(idx + 1);
                    } else if self.current_index == Some(idx + 1) {
                        self.current_index = Some(idx);
                    }
                }
                Task::none()
            }
            Message::RemoveQueueIndex(idx) => {
                if idx < self.queue.len() {
                    self.queue.remove(idx);
                    if let Some(cur) = self.current_index {
                        if idx < cur {
                            self.current_index = Some(cur - 1);
                        } else if idx == cur {
                            self.current_index = None;
                        }
                    }
                }
                Task::none()
            }
            Message::SaveQueueAsPlaylist => {
                if let Some(db) = &self.db {
                    let name = format!("Queue {}", self.playlists.len() + 1);
                    if let Ok(pl_id) = db.create_playlist(&name) {
                        for t in &self.queue {
                            if t.id > 0 {
                                let _ = db.add_track_to_playlist(pl_id, t.id);
                            }
                        }
                        if let Ok(pls) = db.list_playlists() {
                            self.playlists = pls;
                        }
                        self.show_toast(format!("Saved playlist '{name}'"));
                    }
                }
                Task::none()
            }

            Message::SelectAudioDevice(name) => {
                self.config.audio_device = Some(name.clone());
                self.active_device = name.clone();
                if let Some(engine) = &self.engine {
                    engine.set_device(Some(name), self.config.wasapi_mode);
                }
                self.set_popover(ActivePopover::None);
                self.persist_session();
                Task::none()
            }
            Message::SetWasapiMode(mode) => {
                self.config.wasapi_mode = mode;
                if let Some(engine) = &self.engine {
                    engine.set_device(self.config.audio_device.clone(), mode);
                }
                self.persist_session();
                Task::none()
            }
            Message::SetEqEnabled(on) => {
                self.config.eq.enabled = on;
                if let Some(engine) = &self.engine {
                    engine.set_eq(self.config.eq.clone());
                }
                self.persist_session();
                Task::none()
            }
            Message::SetEqBand(idx, val) => {
                if idx < 10 {
                    self.config.eq.bands_db[idx] = val;
                    if let Some(engine) = &self.engine {
                        engine.set_eq(self.config.eq.clone());
                    }
                }
                Task::none()
            }
            Message::SetPreamp(val) => {
                self.config.eq.preamp_db = val;
                if let Some(engine) = &self.engine {
                    engine.set_eq(self.config.eq.clone());
                }
                Task::none()
            }
            Message::SetReplayGain(on) => {
                self.config.eq.replay_gain = on;
                self.persist_session();
                Task::none()
            }
            Message::SetGlassIntensity(v) => {
                self.config.glass_intensity = v.clamp(0.1, 1.0);
                Task::none()
            }
            Message::SetTheme(mode) => {
                self.config.theme = mode;
                self.persist_session();
                Task::none()
            }
            Message::SetReduceMotion(on) => {
                self.config.reduce_motion = on;
                self.persist_session();
                Task::none()
            }
            Message::SetLyricsBlur(on) => {
                self.config.lyrics_blur = on;
                self.lyrics_anim.settled = false;
                self.persist_session();
                Task::none()
            }
            Message::LyricHovered(idx) => {
                self.lyrics_anim.set_hovered(idx);
                Task::none()
            }
            Message::LyricScrolled(dy) => {
                self.lyrics_anim.set_hovered(None);
                self.lyrics_anim.add_scroll_delta(dy);
                Task::none()
            }
            Message::SetMinimizeToTray(on) => {
                self.config.minimize_to_tray = on;
                if on && self.tray.is_none() {
                    self.tray = TrayController::new();
                } else if !on {
                    self.tray = None;
                }
                self.persist_session();
                Task::none()
            }
            Message::SetFadeOnPause(on) => {
                self.config.fade_on_pause = on;
                if let Some(engine) = &self.engine {
                    engine.set_fade(
                        on,
                        self.config.fade_on_track_switch,
                        self.config.fade_duration_ms,
                    );
                }
                self.persist_session();
                Task::none()
            }
            Message::SetFadeOnTrackSwitch(on) => {
                self.config.fade_on_track_switch = on;
                if let Some(engine) = &self.engine {
                    engine.set_fade(
                        self.config.fade_on_pause,
                        on,
                        self.config.fade_duration_ms,
                    );
                }
                self.persist_session();
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let palette = self.current_palette();
        let elapsed = if self.config.reduce_motion {
            0.0
        } else {
            self.start_instant.elapsed().as_secs_f32()
        };

        let bg_shader = shader(AmbientMeshProgram {
            time: elapsed,
            intensity: self.config.glass_intensity,
            pointer: self.pointer_norm,
            palette,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        if self.active_view == ActiveView::MiniPlayer {
            let track = self.current_track();
            let playing = self.engine.as_ref().map(|e| e.is_playing()).unwrap_or(false);
            let progress = if self.duration_secs > 0.0 {
                (self.position_secs / self.duration_secs) as f32
            } else {
                0.0
            };
            let mini = mini_player::view(mini_player::MiniPlayerProps {
                title: track.map(|t| t.display_title()).unwrap_or("musicaly"),
                artist: track.map(|t| t.display_artist()).unwrap_or("Idle"),
                playing,
                pinned: self.config.mini_always_on_top,
                focused: self.window_focused,
                traffic_hover_t: self.traffic_hover_spring.value,
                progress,
                cover_handle: self.current_cover.clone(),
                palette,
                glass_intensity: self.config.glass_intensity,
                on_drag_or_double_click: Message::MiniAreaPressed,
                on_prev: Message::PrevTrack,
                on_toggle_play: Message::TogglePlay,
                on_next: Message::NextTrack,
                on_toggle_pin: Message::ToggleMiniPin,
                on_expand: Message::ToggleMiniPlayer,
                on_close: Message::ToggleMiniPlayer,
                on_traffic_hover: Message::TrafficHover(true),
                on_traffic_unhover: Message::TrafficHover(false),
            });
            return stack![bg_shader, container(mini).width(Length::Fill).height(Length::Fill)].into();
        }

        // Top minimal frameless header matching reference: chevron left, ••• | − □ × right.
        let top_bar = self.view_top_header();

        let track = self.current_track();
        let playing = self.engine.as_ref().map(|e| e.is_playing()).unwrap_or(false);

        let main_body: Element<'_, Message> = if self.settings_open {
            settings_eq::view(settings_eq::SettingsProps {
                config: &self.config,
                devices: &self.devices,
                active_device: &self.active_device,
                on_add_folder: Message::AddMusicFolder,
                on_remove_folder: Box::new(Message::RemoveMusicFolder),
                on_select_device: Box::new(Message::SelectAudioDevice),
                on_set_wasapi_mode: Box::new(Message::SetWasapiMode),
                on_set_eq_enabled: Box::new(Message::SetEqEnabled),
                on_set_eq_band: Box::new(Message::SetEqBand),
                on_set_preamp: Box::new(Message::SetPreamp),
                on_set_replay_gain: Box::new(Message::SetReplayGain),
                on_set_glass_intensity: Box::new(Message::SetGlassIntensity),
                on_set_theme: Box::new(Message::SetTheme),
                on_set_reduce_motion: Box::new(Message::SetReduceMotion),
                on_set_lyrics_blur: Box::new(Message::SetLyricsBlur),
                on_set_tray: Box::new(Message::SetMinimizeToTray),
                on_set_fade_on_pause: Box::new(Message::SetFadeOnPause),
                on_set_fade_on_track_switch: Box::new(Message::SetFadeOnTrackSwitch),
                on_close: Message::ToggleSettings,
            })
        } else if self.lyrics_open {
            lyrics_view::view(lyrics_view::LyricsViewProps {
                lyrics: &self.lyrics,
                anim: &self.lyrics_anim,
                position_secs: self.position_secs,
                title: track.map(|t| t.display_title()).unwrap_or("No Track"),
                artist: track.map(|t| t.display_artist()).unwrap_or("musicaly"),
                spec_badge: track.map(|t| t.spec_badge()).unwrap_or_default(),
                cover_handle: self.current_cover.clone(),
                palette,
                window_width: self.window_size.0,
                window_height: self.window_size.1,
                progress: self.lyrics_spring.value.clamp(0.0, 1.0),
                lyrics_blur: self.config.lyrics_blur,
                on_seek: Box::new(Message::SeekTo),
                on_hover: Box::new(Message::LyricHovered),
                on_scroll: Box::new(Message::LyricScrolled),
                on_toggle_play: Message::TogglePlay,
            })
        } else if self.active_view == ActiveView::Library {
            library::view(library::LibraryProps {
                tab: self.library_tab,
                search: &self.search_query,
                sort: self.sort_order,
                tracks: &self.tracks,
                playlists: &self.playlists,
                current_track_id: track.map(|t| t.id),
                glass_intensity: self.config.glass_intensity,
                on_tab: Box::new(Message::LibraryTabSelected),
                on_search: Box::new(Message::LibrarySearchChanged),
                on_sort: Box::new(Message::LibrarySortSelected),
                on_play_track: Box::new(Message::PlayTrackById),
                on_toggle_fav: Box::new(Message::ToggleFavoriteById),
                on_add_folder: Message::AddMusicFolder,
                on_back: Message::SwitchToNowPlaying,
            })
        } else {
            now_playing::view(now_playing::NowPlayingProps {
                has_library: !self.tracks.is_empty() || !self.config.music_folders.is_empty(),
                has_track: track.is_some(),
                playing,
                cover_hover: self.cover_hover_spring.value,
                title: track.map(|t| t.display_title()).unwrap_or(""),
                artist: track.map(|t| t.display_artist()).unwrap_or(""),
                spec_badge: track.map(|t| t.spec_badge()).unwrap_or_default(),
                cover_handle: self.current_cover.clone(),
                palette,
                glass_intensity: self.config.glass_intensity,
                on_add_folder: Message::AddMusicFolder,
                on_open_library: Message::SwitchToLibrary,
                on_toggle_play: Message::TogglePlay,
                on_cover_hover: Message::CoverHovered(true),
                on_cover_unhover: Message::CoverHovered(false),
            })
        };

        let dock = container(pill_dock::pill_dock(PillDockProps {
            title: track.map(|t| t.display_title()).unwrap_or("No Track"),
            artist: track.map(|t| t.display_artist()).unwrap_or("musicaly"),
            playing,
            shuffle: self.config.shuffle,
            repeat: self.config.repeat,
            favorite: track.map(|t| t.favorite).unwrap_or(false),
            muted: self.config.muted,
            lyrics_open: self.lyrics_open,
            queue_open: self.queue_open,
            device_menu_open: self.popover == ActivePopover::AudioDevices,
            cover_handle: self.current_cover.clone(),
            palette,
            glass_intensity: self.config.glass_intensity,
            window_width: self.window_size.0,
            on_shuffle: Message::ToggleShuffle,
            on_prev: Message::PrevTrack,
            on_toggle_play: Message::TogglePlay,
            on_next: Message::NextTrack,
            on_repeat: Message::CycleRepeat,
            on_favorite: Message::ToggleFavoriteCurrent,
            on_hide: Message::HideCurrentTrack,
            on_more_menu: Message::ToggleDockMenu,
            on_mute: Message::ToggleVolumePopup,
            on_toggle_lyrics: Message::ToggleLyrics,
            on_toggle_queue: Message::ToggleQueue,
            on_toggle_devices: Message::ToggleDeviceMenu,
            on_toggle_collapse: Message::ToggleMiniPlayer,
        }))
        .padding(iced::Padding {
            top: 0.0,
            right: 22.0,
            bottom: 8.0,
            left: 22.0,
        });

        let bar = seekbar::edge_seekbar(self.position_secs, self.duration_secs, Message::SeekTo);

        let view_t = self.view_switch_spring.value.clamp(0.0, 1.0);
        let view_slide_top = (1.0 - view_t) * 16.0;
        let animated_body = container(main_body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(iced::Padding {
                top: view_slide_top,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });

        let fg = column![top_bar, animated_body, dock, bar]
            .width(Length::Fill)
            .height(Length::Fill);

        let mut layers = stack![bg_shader, fg];

        let queue_t = self.queue_spring.value.clamp(0.0, 1.0);
        if self.queue_open || queue_t > 0.005 {
            // Subtle dimming scrim behind the slide-over queue drawer + outside-click dismiss.
            let scrim = mouse_area(
                container(Space::with_width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| theme::scrim_style(0.40 * queue_t)),
            )
            .on_press(Message::ToggleQueue);
            if self.queue_open {
                layers = layers.push(scrim);
            } else {
                layers = layers.push(
                    container(Space::with_width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(move |_| theme::scrim_style(0.40 * queue_t)),
                );
            }

            let drawer = queue_drawer::view(queue_drawer::QueueDrawerProps {
                items: &self.queue,
                current_index: self.current_index,
                palette,
                glass_intensity: self.config.glass_intensity,
                progress: queue_t,
                on_play_index: Box::new(Message::PlayQueueIndex),
                on_move_up: Box::new(Message::MoveQueueUp),
                on_move_down: Box::new(Message::MoveQueueDown),
                on_remove: Box::new(Message::RemoveQueueIndex),
                on_save_playlist: Message::SaveQueueAsPlaylist,
                on_close: Message::ToggleQueue,
            });
            let slide_offset = (1.0 - queue_t) * 64.0;
            layers = layers.push(
                container(drawer)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .padding(iced::Padding {
                        top: 44.0,
                        right: (16.0 - slide_offset).max(0.0),
                        bottom: 92.0,
                        left: 0.0,
                    }),
            );
        }

        let pop_t = self.popover_spring.value.clamp(0.0, 1.0);
        if self.rendered_popover != ActivePopover::None && pop_t > 0.005 {
            // Outside-click dismiss layer while a popover is actively open.
            if self.popover != ActivePopover::None {
                layers = layers.push(
                    mouse_area(
                        container(Space::with_width(Length::Fill).height(Length::Fill))
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .style(move |_| theme::scrim_style(0.18 * pop_t)),
                    )
                    .on_press(Message::ClosePopovers),
                );
            }

            let slide_y = (1.0 - pop_t) * 10.0;
            match self.rendered_popover {
                ActivePopover::HeaderMenu => {
                    let menu = container(
                        column![
                            button(text("Settings & Equalizer").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::ToggleSettings),
                            button(text("Compact Mini Player").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::ToggleMiniPlayer),
                            button(text("Add Music Folder…").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::AddMusicFolder),
                        ]
                        .spacing(2),
                    )
                    .width(214)
                    .padding(6)
                    .style(move |_| {
                        theme::glass_overlay_style(self.config.glass_intensity, palette, pop_t, 14.0)
                    });

                    layers = layers.push(
                        container(menu)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                            .align_y(iced::alignment::Vertical::Top)
                            .padding(iced::Padding {
                                top: (42.0 - slide_y).max(32.0),
                                right: 112.0,
                                bottom: 0.0,
                                left: 0.0,
                            }),
                    );
                }
                ActivePopover::DockMenu => {
                    let menu = container(
                        column![
                            button(text("Reveal in Windows Explorer").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::RevealCurrentInExplorer),
                            button(text("Settings & Equalizer").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::ToggleSettings),
                            button(text("Toggle Lyrics").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::ToggleLyrics),
                            button(text("Close Overlays").size(12.5))
                                .width(Length::Fill)
                                .padding([7, 12])
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::CloseOverlays),
                        ]
                        .spacing(2),
                    )
                    .width(224)
                    .padding(6)
                    .style(move |_| {
                        theme::glass_overlay_style(self.config.glass_intensity, palette, pop_t, 14.0)
                    });

                    layers = layers.push(
                        container(menu)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Center)
                            .align_y(iced::alignment::Vertical::Bottom)
                            .padding(iced::Padding {
                                top: 0.0,
                                right: 0.0,
                                bottom: (96.0 - slide_y).max(86.0),
                                left: 110.0,
                            }),
                    );
                }
                ActivePopover::Volume => {
                    let pop = container(
                        row![
                            button(icons::volume(15.0, Color::WHITE, self.config.muted))
                                .padding(6)
                                .style(|_t, s| theme::pill_button_style(
                                    false,
                                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                                ))
                                .on_press(Message::ToggleMute),
                            slider(0.0..=1.0, self.config.volume, Message::SetVolume)
                                .step(0.02_f32)
                                .width(120),
                            text(format!("{:.0}%", self.config.volume * 100.0))
                                .size(11.5)
                                .color(theme::TEXT_SECONDARY),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([8, 12])
                    .style(move |_| {
                        theme::glass_overlay_style(self.config.glass_intensity, palette, pop_t, 14.0)
                    });

                    layers = layers.push(
                        container(pop)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                            .align_y(iced::alignment::Vertical::Bottom)
                            .padding(iced::Padding {
                                top: 0.0,
                                right: 120.0,
                                bottom: (96.0 - slide_y).max(86.0),
                                left: 0.0,
                            }),
                    );
                }
                ActivePopover::AudioDevices => {
                    let mut dev_col = column![text("Output Device")
                        .size(12.5)
                        .color(theme::TEXT_SECONDARY)]
                    .spacing(4);
                    for dev in &self.devices {
                        let active = dev == &self.active_device;
                        let name = dev.clone();
                        dev_col = dev_col.push(
                            button(text(dev.as_str()).size(12))
                                .width(Length::Fill)
                                .padding([6, 10])
                                .style(move |_t, s| {
                                    theme::pill_button_style(
                                        active,
                                        matches!(s, button::Status::Hovered | button::Status::Pressed),
                                    )
                                })
                                .on_press(Message::SelectAudioDevice(name)),
                        );
                    }
                    let pop = container(dev_col).width(284).padding(12).style(move |_| {
                        theme::glass_overlay_style(self.config.glass_intensity, palette, pop_t, 16.0)
                    });

                    layers = layers.push(
                        container(pop)
                            .width(Length::Fill)
                            .height(Length::Fill)
                            .align_x(iced::alignment::Horizontal::Right)
                            .align_y(iced::alignment::Vertical::Bottom)
                            .padding(iced::Padding {
                                top: 0.0,
                                right: 48.0,
                                bottom: (96.0 - slide_y).max(86.0),
                                left: 0.0,
                            }),
                    );
                }
                ActivePopover::None => {}
            }
        }

        if let Some((ref msg, _)) = self.toast {
            let toast_el = container(text(msg.as_str()).size(12.5).color(theme::TEXT_PRIMARY))
                .padding([8, 16])
                .style(move |_| theme::glass_card_style(999.0, self.config.glass_intensity));

            layers = layers.push(
                container(toast_el)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center)
                    .padding(iced::Padding {
                        top: 48.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
            );
        }

        layers.into()
    }

    fn view_top_header(&self) -> Element<'_, Message> {
        let left_btn = button(icons::chevron_down(18.0, theme::TEXT_SECONDARY))
            .padding([6, 10])
            .style(|_t, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::window_control_style(false, hovered)
            })
            .on_press(if self.active_view == ActiveView::Library {
                Message::SwitchToNowPlaying
            } else {
                Message::SwitchToLibrary
            });

        // Empty header region uses native Win32 HTCAPTION hit-testing for full monitor-Hz dragging.
        let drag_region = Space::with_width(Length::Fill).height(34);

        let hover_t = self.traffic_hover_spring.value.clamp(0.0, 1.0);
        let group_hovered = hover_t > 0.02;
        let focused = self.window_focused;
        let glyph_color = Color::from_rgba(0.0, 0.0, 0.0, 0.65 * hover_t);
        let dot_size = 12.0;

        let green_glyph: Element<'_, Message> = if group_hovered {
            container(icons::tl_zoom(8.0, glyph_color))
                .width(dot_size)
                .height(dot_size)
                .center_x(dot_size)
                .center_y(dot_size)
                .into()
        } else {
            Space::with_width(dot_size).height(dot_size).into()
        };
        let yellow_glyph: Element<'_, Message> = if group_hovered {
            container(icons::tl_minimize(8.0, glyph_color))
                .width(dot_size)
                .height(dot_size)
                .center_x(dot_size)
                .center_y(dot_size)
                .into()
        } else {
            Space::with_width(dot_size).height(dot_size).into()
        };
        let red_glyph: Element<'_, Message> = if group_hovered {
            container(icons::tl_close(8.0, glyph_color))
                .width(dot_size)
                .height(dot_size)
                .center_x(dot_size)
                .center_y(dot_size)
                .into()
        } else {
            Space::with_width(dot_size).height(dot_size).into()
        };

        let traffic_lights = mouse_area(
            row![
                button(green_glyph)
                    .width(dot_size)
                    .height(dot_size)
                    .padding(0)
                    .style(move |_t, s| {
                        let pressed = matches!(s, button::Status::Pressed);
                        theme::traffic_light_style(theme::TL_GREEN, focused, group_hovered, pressed)
                    })
                    .on_press(Message::ToggleMaximize),
                button(yellow_glyph)
                    .width(dot_size)
                    .height(dot_size)
                    .padding(0)
                    .style(move |_t, s| {
                        let pressed = matches!(s, button::Status::Pressed);
                        theme::traffic_light_style(theme::TL_YELLOW, focused, group_hovered, pressed)
                    })
                    .on_press(Message::MinimizeWindow),
                button(red_glyph)
                    .width(dot_size)
                    .height(dot_size)
                    .padding(0)
                    .style(move |_t, s| {
                        let pressed = matches!(s, button::Status::Pressed);
                        theme::traffic_light_style(theme::TL_RED, focused, group_hovered, pressed)
                    })
                    .on_press(Message::CloseWindow),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_enter(Message::TrafficHover(true))
        .on_exit(Message::TrafficHover(false))
        .interaction(iced::mouse::Interaction::Pointer);

        let right_controls = row![
            button(icons::more_horiz(16.0, theme::TEXT_SECONDARY))
                .padding([6, 9])
                .style(|_t, s| theme::window_control_style(
                    false,
                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                ))
                .on_press(Message::ToggleTopMenu),
            container(Space::with_width(1.0).height(13.0))
                .style(|_| container::Style {
                    background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
                    ..container::Style::default()
                }),
            traffic_lights,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        row![left_btn, drag_region, right_controls]
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 8.0,
                right: 16.0,
                bottom: 4.0,
                left: 10.0,
            })
            .align_y(Alignment::Center)
            .into()
    }

    fn handle_key(&mut self, key: Key, mods: Modifiers) -> Task<Message> {
        match key {
            Key::Named(Named::Space) => self.toggle_play(),
            Key::Named(Named::ArrowRight) => {
                if mods.shift() {
                    self.next_track();
                } else {
                    self.seek_relative(5.0);
                }
            }
            Key::Named(Named::ArrowLeft) => {
                if mods.shift() {
                    self.prev_track();
                } else {
                    self.seek_relative(-5.0);
                }
            }
            Key::Named(Named::ArrowUp) => {
                let v = (self.config.volume + 0.05).clamp(0.0, 1.0);
                self.config.volume = v;
                if let Some(e) = &self.engine {
                    e.set_volume(v);
                }
            }
            Key::Named(Named::ArrowDown) => {
                let v = (self.config.volume - 0.05).clamp(0.0, 1.0);
                self.config.volume = v;
                if let Some(e) = &self.engine {
                    e.set_volume(v);
                }
            }
            Key::Named(Named::Tab) => {
                self.active_view = if self.active_view == ActiveView::Library {
                    ActiveView::NowPlaying
                } else {
                    ActiveView::Library
                };
            }
            Key::Named(Named::Escape) => {
                if self.active_view == ActiveView::MiniPlayer {
                    return self.update(Message::ToggleMiniPlayer);
                }
                return self.update(Message::CloseOverlays);
            }
            Key::Character(ref c) => match c.as_str() {
                "m" | "M" => {
                    self.config.muted = !self.config.muted;
                    if let Some(e) = &self.engine {
                        e.set_muted(self.config.muted);
                    }
                }
                "l" | "L" => return self.update(Message::ToggleLyrics),
                "q" | "Q" => return self.update(Message::ToggleQueue),
                "s" | "S" => self.config.shuffle = !self.config.shuffle,
                "r" | "R" => self.config.repeat = self.config.repeat.next(),
                "f" | "F" => {
                    if let Some(track) = self.current_track().cloned() {
                        self.toggle_favorite_path(&track.path, !track.favorite);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Task::none()
    }

    fn set_popover(&mut self, next: ActivePopover) {
        self.popover = next;
        if next == ActivePopover::None {
            if self.config.reduce_motion {
                self.popover_spring.snap(0.0);
                self.rendered_popover = ActivePopover::None;
            } else {
                self.popover_spring.set_target(0.0);
            }
        } else {
            self.rendered_popover = next;
            if self.config.reduce_motion {
                self.popover_spring.snap(1.0);
            } else {
                self.popover_spring.snap(0.0);
                self.popover_spring.set_target(1.0);
            }
        }
    }

    fn trigger_view_switch(&mut self) {
        if self.config.reduce_motion {
            self.view_switch_spring.snap(1.0);
        } else {
            self.view_switch_spring.snap(0.0);
            self.view_switch_spring.set_target(1.0);
        }
    }

    fn current_track(&self) -> Option<&TrackRecord> {
        self.current_index.and_then(|i| self.queue.get(i))
    }

    fn current_palette(&self) -> AmbientPalette {
        if self.config.theme == ThemeMode::DeepMidnight {
            return AmbientPalette::neutral_dark();
        }
        let eased = ease_out_cubic(self.palette_progress);
        self.palette_from.lerp(self.palette_to, eased)
    }

    fn set_target_palette(&mut self, next: AmbientPalette) {
        self.palette_from = self.current_palette();
        self.palette_to = next;
        self.palette_progress = if self.config.reduce_motion { 1.0 } else { 0.0 };
    }

    fn toggle_play(&mut self) {
        if let Some(engine) = &self.engine {
            if engine.is_playing() {
                engine.pause();
                if let Some(smtc) = &mut self.smtc {
                    smtc.set_playback(false, self.position_secs);
                }
            } else {
                engine.play();
                if let Some(smtc) = &mut self.smtc {
                    smtc.set_playback(true, self.position_secs);
                }
            }
        }
    }

    fn seek_relative(&mut self, delta: f64) {
        let target = (self.position_secs + delta).clamp(0.0, self.duration_secs.max(0.0));
        self.position_secs = target;
        if let Some(engine) = &self.engine {
            engine.seek(target);
        }
    }

    fn next_track(&mut self) {
        self.next_track_with_fade(true);
    }

    fn next_track_with_fade(&mut self, smooth_switch: bool) {
        if self.queue.is_empty() {
            return;
        }
        let next = if self.config.shuffle && self.queue.len() > 1 {
            let cur = self.current_index.unwrap_or(0);
            let step = (self.start_instant.elapsed().subsec_nanos() as usize) % (self.queue.len() - 1) + 1;
            (cur + step) % self.queue.len()
        } else {
            let cur = self.current_index.unwrap_or(0);
            (cur + 1) % self.queue.len()
        };
        self.load_queue_index_mode(next, 0.0, true, smooth_switch);
    }

    fn prev_track(&mut self) {
        if self.position_secs > 3.0 {
            self.position_secs = 0.0;
            if let Some(engine) = &self.engine {
                engine.seek(0.0);
            }
            return;
        }
        if self.queue.is_empty() {
            return;
        }
        let cur = self.current_index.unwrap_or(0);
        let prev = if cur == 0 {
            self.queue.len() - 1
        } else {
            cur - 1
        };
        self.load_queue_index_mode(prev, 0.0, true, true);
    }

    fn advance_after_track_end(&mut self) {
        // Preserve true gapless playback on natural track end.
        match self.config.repeat {
            RepeatMode::One => {
                if let Some(idx) = self.current_index {
                    self.load_queue_index_mode(idx, 0.0, true, false);
                }
            }
            RepeatMode::All => self.next_track_with_fade(false),
            RepeatMode::Off => {
                if let Some(cur) = self.current_index {
                    if cur + 1 < self.queue.len() {
                        self.load_queue_index_mode(cur + 1, 0.0, true, false);
                    }
                }
            }
        }
    }

    fn load_queue_index(&mut self, idx: usize, start_secs: f64, autoplay: bool) {
        self.load_queue_index_mode(idx, start_secs, autoplay, autoplay);
    }

    fn load_queue_index_mode(
        &mut self,
        idx: usize,
        start_secs: f64,
        autoplay: bool,
        smooth_switch: bool,
    ) {
        let Some(track) = self.queue.get(idx).cloned() else {
            return;
        };
        self.current_index = Some(idx);
        self.position_secs = start_secs;
        self.duration_secs = track.duration_secs;
        self.config.last_track_path = Some(track.path.clone());

        let meta = extract_metadata(&track.path);
        self.lyrics = load_lyrics_for_track(&track.path, meta.embedded_lyrics.as_deref());
        self.lyrics_anim.reset(self.lyrics.lines.len());

        if let Some(art) = self
            .artwork_cache
            .get_or_extract(&track.path, meta.cover_art.as_deref())
        {
            self.current_cover = Some(image::Handle::from_rgba(art.width, art.height, art.rgba));
            self.set_target_palette(art.palette);
        } else {
            self.current_cover = None;
            self.set_target_palette(AmbientPalette::neutral_dark());
        }

        if let Some(engine) = &self.engine {
            let rg = if self.config.eq.replay_gain {
                track.replay_gain_db
            } else {
                0.0
            };
            engine.load(track.path.clone(), start_secs, autoplay, rg, smooth_switch);
        }

        if let Some(smtc) = &mut self.smtc {
            smtc.update_metadata(
                track.display_title(),
                track.display_artist(),
                track.display_album(),
                track.duration_secs,
                None,
            );
            smtc.set_playback(autoplay, start_secs);
        }
    }

    fn index_single_path(&mut self, path: &PathBuf) {
        let meta = extract_metadata(path);
        if let Some(db) = &self.db {
            if let Ok(id) = db.upsert_track(&meta.record) {
                let mut rec = meta.record;
                rec.id = id;
                if !self.tracks.iter().any(|t| t.path == rec.path) {
                    self.tracks.push(rec);
                }
            }
        }
    }

    fn play_external_path(&mut self, path: PathBuf, autoplay: bool) {
        let meta = extract_metadata(&path);
        let mut rec = meta.record;
        if let Some(db) = &self.db {
            if let Ok(id) = db.upsert_track(&rec) {
                rec.id = id;
            }
        }
        if let Some(pos) = self.queue.iter().position(|t| t.path == path) {
            self.load_queue_index(pos, 0.0, autoplay);
        } else {
            self.queue.insert(0, rec);
            self.load_queue_index(0, 0.0, autoplay);
        }
    }

    fn toggle_favorite_path(&mut self, path: &PathBuf, fav: bool) {
        if let Some(db) = &self.db {
            let _ = db.set_favorite(path, fav);
        }
        for t in &mut self.tracks {
            if &t.path == path {
                t.favorite = fav;
            }
        }
        for t in &mut self.queue {
            if &t.path == path {
                t.favorite = fav;
            }
        }
    }

    fn sort_tracks(&mut self) {
        match self.sort_order {
            SortOrder::Title => self
                .tracks
                .sort_by(|a, b| a.display_title().to_lowercase().cmp(&b.display_title().to_lowercase())),
            SortOrder::Artist => self
                .tracks
                .sort_by(|a, b| a.display_artist().to_lowercase().cmp(&b.display_artist().to_lowercase())),
            SortOrder::Duration => self
                .tracks
                .sort_by(|a, b| a.duration_secs.partial_cmp(&b.duration_secs).unwrap_or(std::cmp::Ordering::Equal)),
            SortOrder::Format => self
                .tracks
                .sort_by(|a, b| a.codec.cmp(&b.codec)),
            SortOrder::DateAdded => self.tracks.sort_by(|a, b| b.date_added.cmp(&a.date_added)),
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(3)));
    }

    fn persist_session(&mut self) {
        self.config.last_position_secs = self.position_secs;
        let _ = self.config.save();
    }
}
