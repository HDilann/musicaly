use iced::widget::{button, column, container, row, scrollable, slider, text, toggler, Space};
use iced::{Alignment, Color, Element, Length};

use crate::audio::formats::{LOSSLESS_EXTENSIONS, LOSSY_EXTENSIONS};
use crate::config::{AppConfig, ThemeMode, WasapiMode};
use crate::ui::theme;
use crate::ui::widgets::icons;

pub struct SettingsProps<'a, M> {
    pub config: &'a AppConfig,
    pub devices: &'a [String],
    pub active_device: &'a str,
    pub on_add_folder: M,
    pub on_remove_folder: Box<dyn Fn(usize) -> M + 'a>,
    pub on_select_device: Box<dyn Fn(String) -> M + 'a>,
    pub on_set_wasapi_mode: Box<dyn Fn(WasapiMode) -> M + 'a>,
    pub on_set_eq_enabled: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_eq_band: Box<dyn Fn(usize, f32) -> M + 'a>,
    pub on_set_preamp: Box<dyn Fn(f32) -> M + 'a>,
    pub on_set_replay_gain: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_glass_intensity: Box<dyn Fn(f32) -> M + 'a>,
    pub on_set_theme: Box<dyn Fn(ThemeMode) -> M + 'a>,
    pub on_set_reduce_motion: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_lyrics_blur: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_tray: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_fade_on_pause: Box<dyn Fn(bool) -> M + 'a>,
    pub on_set_fade_on_track_switch: Box<dyn Fn(bool) -> M + 'a>,
    pub on_close: M,
}

const BAND_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub fn view<'a, M: Clone + 'a>(p: SettingsProps<'a, M>) -> Element<'a, M> {
    let header = row![
        text("Settings & Equalizer")
            .size(18)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            })
            .color(theme::TEXT_PRIMARY),
        Space::with_width(Length::Fill),
        button(text("Done").size(12.5))
            .padding([6, 14])
            .style(|_t, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(true, hovered)
            })
            .on_press(p.on_close),
    ]
    .align_y(Alignment::Center);

    // Folders
    let mut folders_col = column![
        row![
            text("Music Folders").size(14).color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            button(
                row![icons::folder(14.0, Color::WHITE), text("Add Folder").size(12)]
                    .spacing(6)
                    .align_y(Alignment::Center)
            )
            .padding([5, 12])
            .style(|_t, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(true, hovered)
            })
            .on_press(p.on_add_folder),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(6);

    for (i, folder) in p.config.music_folders.iter().enumerate() {
        folders_col = folders_col.push(
            row![
                text(folder.to_string_lossy().to_string())
                    .size(12)
                    .color(theme::TEXT_SECONDARY)
                    .width(Length::Fill),
                button(text("Remove").size(11))
                    .padding([3, 8])
                    .style(|_t, status| {
                        let hovered =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        theme::pill_button_style(false, hovered)
                    })
                    .on_press((p.on_remove_folder)(i)),
            ]
            .align_y(Alignment::Center),
        );
    }

    // Audio Devices & WASAPI Mode
    let mut dev_col = column![
        text(format!("Audio Output ({})", p.active_device))
            .size(14)
            .color(theme::TEXT_PRIMARY),
        row![
            mode_btn(
                "WASAPI Shared",
                WasapiMode::Shared,
                p.config.wasapi_mode,
                &*p.on_set_wasapi_mode
            ),
            mode_btn(
                "WASAPI Exclusive",
                WasapiMode::Exclusive,
                p.config.wasapi_mode,
                &*p.on_set_wasapi_mode
            ),
        ]
        .spacing(8),
    ]
    .spacing(6);

    for dev in p.devices {
        let active = dev == p.active_device;
        let name = dev.clone();
        dev_col = dev_col.push(
            button(text(dev.as_str()).size(12))
                .width(Length::Fill)
                .padding([6, 10])
                .style(move |_t, status| {
                    let hovered =
                        matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(active, hovered)
                })
                .on_press((p.on_select_device)(name)),
        );
    }

    // 10-band EQ
    let on_band = std::rc::Rc::new(p.on_set_eq_band);
    let mut eq_bands = row![].spacing(8).align_y(Alignment::Center);
    for (i, label) in BAND_LABELS.iter().enumerate() {
        let val = p.config.eq.bands_db[i];
        let on_band_cb = std::rc::Rc::clone(&on_band);
        eq_bands = eq_bands.push(
            column![
                text(format!("{val:+.0}")).size(10).color(theme::TEXT_MUTED),
                slider(-12.0..=12.0, val, move |v| on_band_cb(i, v))
                    .step(0.5_f32)
                    .width(56),
                text(*label).size(10).color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .align_x(Alignment::Center),
        );
    }

    let eq_col = column![
        row![
            text("10-Band Equalizer").size(14).color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            toggler(p.config.eq.enabled)
                .label("Enabled")
                .on_toggle(p.on_set_eq_enabled)
                .style(theme::glass_toggler_style),
            toggler(p.config.eq.replay_gain)
                .label("ReplayGain")
                .on_toggle(p.on_set_replay_gain)
                .style(theme::glass_toggler_style),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        row![
            text(format!("Preamp {:+.1} dB", p.config.eq.preamp_db))
                .size(12)
                .color(theme::TEXT_SECONDARY),
            slider(-12.0..=12.0, p.config.eq.preamp_db, p.on_set_preamp)
                .step(0.5_f32)
                .width(220),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        scrollable(eq_bands)
            .direction(scrollable::Direction::Horizontal(theme::glass_scrollbar()))
            .style(theme::glass_scrollable_style),
    ]
    .spacing(8);

    // Playback transitions
    let playback_col = column![
        text("Playback Transitions")
            .size(14)
            .color(theme::TEXT_PRIMARY),
        row![
            column![
                text("Fade when pausing")
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
                text("Turn the music down when you pause, and back up when you play again, over a fifth of a second. Off, it stops and starts right away.")
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            toggler(p.config.fade_on_pause)
                .on_toggle(p.on_set_fade_on_pause)
                .style(theme::glass_toggler_style),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        row![
            column![
                text("Fade when switching tracks")
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
                text("Smoothly fade out the current song and fade in the next one when you manually skip or pick a track.")
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(2)
            .width(Length::Fill),
            toggler(p.config.fade_on_track_switch)
                .on_toggle(p.on_set_fade_on_track_switch)
                .style(theme::glass_toggler_style),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    // Appearance & Behavior
    let appearance_col = column![
        text("Liquid Glass & Motion")
            .size(14)
            .color(theme::TEXT_PRIMARY),
        row![
            text(format!(
                "Glass Intensity {:.0}%",
                p.config.glass_intensity * 100.0
            ))
            .size(12)
            .color(theme::TEXT_SECONDARY),
            slider(0.1..=1.0, p.config.glass_intensity, p.on_set_glass_intensity)
                .step(0.02_f32)
                .width(220),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        row![
            theme_btn(
                "Adaptive Cover Dark",
                ThemeMode::AdaptiveCoverDark,
                p.config.theme,
                &*p.on_set_theme
            ),
            theme_btn(
                "Deep Midnight",
                ThemeMode::DeepMidnight,
                p.config.theme,
                &*p.on_set_theme
            ),
            toggler(p.config.reduce_motion)
                .label("Reduce Motion")
                .on_toggle(p.on_set_reduce_motion)
                .style(theme::glass_toggler_style),
            toggler(p.config.lyrics_blur)
                .label("Lyrics Blur")
                .on_toggle(p.on_set_lyrics_blur)
                .style(theme::glass_toggler_style),
            toggler(p.config.minimize_to_tray)
                .label("Minimize to Tray")
                .on_toggle(p.on_set_tray)
                .style(theme::glass_toggler_style),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    // Formats & Shortcuts summary
    let formats_info = column![
        text("Supported Formats").size(14).color(theme::TEXT_PRIMARY),
        text(format!(
            "Lossless / Hi-Res: {}",
            LOSSLESS_EXTENSIONS.join(", ")
        ))
        .size(11.5)
        .color(theme::TEXT_SECONDARY),
        text(format!("Lossy / Containers: {}", LOSSY_EXTENSIONS.join(", ")))
            .size(11.5)
            .color(theme::TEXT_SECONDARY),
        text("Native Pure Rust: FLAC, WAV, AIFF, ALAC/M4A, MP3, AAC, OGG, CAF, MKV/WebM (via symphonia). Optional local ffmpeg.exe fallback for WV, APE, DSF, DFF, WMA, TTA, TAK, AMR, AC3, DTS, MPC, SPX.")
            .size(11)
            .color(theme::TEXT_MUTED),
        text("Shortcuts: Space Play/Pause • ←/→ Seek ±5s • Shift+←/→ Prev/Next • ↑/↓ Volume • M Mute • L Lyrics • Q Queue • S Shuffle • R Repeat • F Favorite • Tab Library")
            .size(11)
            .color(theme::TEXT_MUTED),
    ]
    .spacing(4);

    let sheet = container(
        column![
            header,
            scrollable(
                column![
                    folders_col,
                    dev_col,
                    playback_col,
                    eq_col,
                    appearance_col,
                    formats_info,
                ]
                .spacing(18)
                .padding(iced::Padding {
                    top: 4.0,
                    right: 18.0,
                    bottom: 24.0,
                    left: 6.0,
                })
            )
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
            .style(theme::glass_scrollable_style),
        ]
        .spacing(14),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(22)
    .style(move |_| theme::glass_panel_style(p.config.glass_intensity));

    container(sheet)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([12, 34])
        .into()
}

fn mode_btn<'a, M: Clone + 'a>(
    label: &'a str,
    mode: WasapiMode,
    current: WasapiMode,
    on_set: &dyn Fn(WasapiMode) -> M,
) -> Element<'a, M> {
    let active = mode == current;
    button(text(label).size(12))
        .padding([6, 12])
        .style(move |_t, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            theme::pill_button_style(active, hovered)
        })
        .on_press(on_set(mode))
        .into()
}

fn theme_btn<'a, M: Clone + 'a>(
    label: &'a str,
    mode: ThemeMode,
    current: ThemeMode,
    on_set: &dyn Fn(ThemeMode) -> M,
) -> Element<'a, M> {
    let active = mode == current;
    button(text(label).size(12))
        .padding([6, 12])
        .style(move |_t, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            theme::pill_button_style(active, hovered)
        })
        .on_press(on_set(mode))
        .into()
}
