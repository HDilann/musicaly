use iced::border::Radius;
use iced::widget::{button, column, container, image, row, text, Space};
use iced::{Alignment, Color, Element, Length};

use crate::config::RepeatMode;
use crate::library::artwork::AmbientPalette;
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

pub struct PillDockProps<'a, M> {
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub favorite: bool,
    pub muted: bool,
    pub lyrics_open: bool,
    pub queue_open: bool,
    pub device_menu_open: bool,
    pub cover_handle: Option<image::Handle>,
    pub palette: AmbientPalette,
    pub glass_intensity: f32,
    pub window_width: f32,
    pub on_shuffle: M,
    pub on_prev: M,
    pub on_toggle_play: M,
    pub on_next: M,
    pub on_repeat: M,
    pub on_favorite: M,
    pub on_hide: M,
    pub on_more_menu: M,
    pub on_mute: M,
    pub on_toggle_lyrics: M,
    pub on_toggle_queue: M,
    pub on_toggle_devices: M,
    pub on_toggle_collapse: M,
}

fn dock_btn<'a, M: Clone + 'a>(
    content: Element<'a, M>,
    active: bool,
    on_press: M,
    pad: u16,
) -> Element<'a, M> {
    button(content)
        .padding(pad)
        .style(move |_theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            theme::pill_button_style(active, hovered)
        })
        .on_press(on_press)
        .into()
}

pub fn pill_dock<'a, M: Clone + 'a>(p: PillDockProps<'a, M>) -> Element<'a, M> {
    // Left Zone: Playback controls
    let repeat_icon = match p.repeat {
        RepeatMode::One => icons::repeat_one(16.0, theme::TEXT_PRIMARY),
        RepeatMode::All => icons::repeat(16.0, theme::TEXT_PRIMARY),
        RepeatMode::Off => icons::repeat(16.0, theme::TEXT_SECONDARY),
    };

    let play_icon = if p.playing {
        icons::pause(20.0, Color::WHITE)
    } else {
        icons::play(20.0, Color::WHITE)
    };

    let left_zone = row![
        dock_btn(
            icons::shuffle(
                16.0,
                if p.shuffle {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            p.shuffle,
            p.on_shuffle,
            8
        ),
        dock_btn(icons::prev(18.0, theme::TEXT_PRIMARY), false, p.on_prev, 8),
        dock_btn(play_icon, true, p.on_toggle_play, 11),
        dock_btn(icons::next(18.0, theme::TEXT_PRIMARY), false, p.on_next, 8),
        dock_btn(repeat_icon, p.repeat != RepeatMode::Off, p.on_repeat, 8),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    // Center Zone: Mini cover + title/artist + favorite/hide/kebab
    let thumb: Element<'a, M> = if let Some(handle) = p.cover_handle {
        container(
            image(handle)
                .width(40)
                .height(40)
                .content_fit(iced::ContentFit::Cover),
        )
        .width(40)
        .height(40)
        .style(|_theme| container::Style {
            border: iced::Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..container::Style::default()
        })
        .into()
    } else {
        container(icons::logo_mark(20.0, theme::TEXT_SECONDARY))
            .width(40)
            .height(40)
            .center_x(40)
            .center_y(40)
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                border: iced::Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..container::Style::default()
            })
            .into()
    };

    let is_compact = p.window_width < 880.0;
    let is_ultra_narrow = p.window_width < 760.0;
    let title_chars = if is_ultra_narrow {
        13
    } else if is_compact {
        17
    } else {
        26
    };
    let artist_chars = if is_ultra_narrow {
        13
    } else if is_compact {
        18
    } else {
        28
    };

    let mini_meta = column![
        marquee::marquee_line(p.title, title_chars, 13.0, theme::TEXT_PRIMARY, true),
        marquee::marquee_line(p.artist, artist_chars, 11.5, theme::TEXT_SECONDARY, false),
    ]
    .spacing(1);

    let mut track_actions = row![dock_btn(
        icons::heart(
            16.0,
            if p.favorite {
                theme::HEART_RED
            } else {
                theme::TEXT_SECONDARY
            },
            p.favorite
        ),
        false,
        p.on_favorite,
        if is_compact { 6 } else { 7 }
    )]
    .spacing(2)
    .align_y(Alignment::Center);

    if !is_ultra_narrow {
        track_actions = track_actions.push(dock_btn(
            icons::hide_track(15.0, theme::TEXT_SECONDARY),
            false,
            p.on_hide,
            if is_compact { 6 } else { 7 },
        ));
    }

    track_actions = track_actions.push(dock_btn(
        icons::more_vert(16.0, theme::TEXT_SECONDARY),
        false,
        p.on_more_menu,
        if is_compact { 6 } else { 7 },
    ));

    // Tightly group thumbnail + metadata + actions with balanced outer margins
    // so Heart and Menu remain accessible even on narrow windows (720–820px).
    let center_zone = row![
        Space::with_width(Length::Fill),
        row![
            thumb,
            mini_meta,
            Space::with_width(if is_compact { 6.0 } else { 14.0 }),
            track_actions
        ]
        .spacing(if is_compact { 7 } else { 10 })
        .align_y(Alignment::Center),
        Space::with_width(Length::Fill),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    // Right Zone: Utilities
    let right_zone = row![
        dock_btn(
            icons::volume(
                17.0,
                if p.muted {
                    theme::TEXT_MUTED
                } else {
                    theme::TEXT_PRIMARY
                },
                p.muted
            ),
            false,
            p.on_mute,
            8
        ),
        dock_btn(
            icons::lyrics_mic(
                16.0,
                if p.lyrics_open {
                    Color::WHITE
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            p.lyrics_open,
            p.on_toggle_lyrics,
            8
        ),
        dock_btn(
            icons::queue(
                17.0,
                if p.queue_open {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            p.queue_open,
            p.on_toggle_queue,
            8
        ),
        dock_btn(
            icons::audio_device(
                16.0,
                if p.device_menu_open {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_SECONDARY
                }
            ),
            p.device_menu_open,
            p.on_toggle_devices,
            8
        ),
        dock_btn(
            icons::chevron_down(16.0, theme::TEXT_SECONDARY),
            false,
            p.on_toggle_collapse,
            8
        ),
    ]
    .spacing(3)
    .align_y(Alignment::Center);

    let dock_row = row![
        left_zone,
        container(text("").size(1)).width(1).height(26).style(|_| container::Style {
            background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
            ..container::Style::default()
        }),
        center_zone,
        container(text("").size(1)).width(1).height(26).style(|_| container::Style {
            background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
            ..container::Style::default()
        }),
        right_zone,
    ]
    .spacing(if is_compact { 8 } else { 12 })
    .align_y(Alignment::Center);

    container(dock_row)
        .width(Length::Fill)
        .padding([10, if is_compact { 10 } else { 14 }])
        .style(move |_theme| theme::glass_dock_style(p.glass_intensity, p.palette))
        .into()
}
