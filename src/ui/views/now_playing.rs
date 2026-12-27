use iced::border::Radius;
use iced::mouse;
use iced::widget::{button, column, container, image, mouse_area, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

use crate::library::artwork::AmbientPalette;
use crate::ui::theme;
use crate::ui::widgets::{glass_surface, icons, marquee};

pub struct NowPlayingProps<'a, M> {
    pub has_library: bool,
    pub has_track: bool,
    pub playing: bool,
    pub cover_hover: f32,
    pub title: &'a str,
    pub artist: &'a str,
    pub spec_badge: String,
    pub cover_handle: Option<image::Handle>,
    pub palette: AmbientPalette,
    pub glass_intensity: f32,
    pub on_add_folder: M,
    pub on_open_library: M,
    pub on_toggle_play: M,
    pub on_cover_hover: M,
    pub on_cover_unhover: M,
}

pub fn view<'a, M: Clone + 'a>(p: NowPlayingProps<'a, M>) -> Element<'a, M> {
    if !p.has_library && !p.has_track {
        let card = glass_surface::glass_card(
            column![
                icons::logo_mark(58.0, Color::WHITE),
                text("musicaly")
                    .size(28)
                    .font(iced::Font {
                        weight: iced::font::Weight::Bold,
                        ..iced::Font::DEFAULT
                    })
                    .color(theme::TEXT_PRIMARY),
                text("Offline lossless music player for Windows")
                    .size(14)
                    .color(theme::TEXT_SECONDARY),
                Space::with_height(10),
                button(
                    row![
                        icons::folder(16.0, Color::WHITE),
                        text("Add Music Folder").size(14).color(Color::WHITE),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                )
                .padding([11, 22])
                .style(|_theme, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(true, hovered)
                })
                .on_press(p.on_add_folder),
                text("or drag & drop audio files / folders onto this window")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(12)
            .align_x(Alignment::Center)
            .padding(36),
            24.0,
            p.glass_intensity,
        );

        return container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    }

    if !p.has_track {
        let empty = column![
            icons::logo_mark(64.0, Color::from_rgba(1.0, 1.0, 1.0, 0.35)),
            text("No track playing")
                .size(18)
                .color(theme::TEXT_SECONDARY),
            button(text("Browse Library").size(13).color(theme::TEXT_PRIMARY))
                .padding([9, 18])
                .style(|_theme, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(true, hovered)
                })
                .on_press(p.on_open_library),
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        return container(empty)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
    }

    let art_size = 360.0_f32;
    let art_radius = art_size * 0.052;
    let base_artwork: Element<'a, M> = if let Some(handle) = p.cover_handle {
        container(
            image(handle)
                .width(art_size)
                .height(art_size)
                .content_fit(ContentFit::Cover),
        )
        .width(art_size)
        .height(art_size)
        .style(move |_theme| theme::cover_frame_style(p.palette, art_radius))
        .into()
    } else {
        container(icons::logo_mark(110.0, Color::from_rgba(1.0, 1.0, 1.0, 0.25)))
            .width(art_size)
            .height(art_size)
            .center_x(art_size)
            .center_y(art_size)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.08, 0.08, 0.10, 0.90))),
                ..theme::cover_frame_style(p.palette, art_radius)
            })
            .into()
    };

    // Interactive hover play/pause overlay (completely invisible when not hovered).
    let hover_t = p.cover_hover.clamp(0.0, 1.0);
    let artwork_stack: Element<'a, M> = if hover_t > 0.01 {
        let circle_size = 64.0 + hover_t * 6.0;
        let icon_size = 26.0 + hover_t * 2.0;
        let glyph = if p.playing {
            icons::pause(icon_size, Color::from_rgba(1.0, 1.0, 1.0, hover_t))
        } else {
            icons::play(icon_size, Color::from_rgba(1.0, 1.0, 1.0, hover_t))
        };

        let glass_circle = container(glyph)
            .width(circle_size)
            .height(circle_size)
            .center_x(circle_size)
            .center_y(circle_size)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.08,
                    0.09,
                    0.11,
                    0.46 * hover_t,
                ))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.34 * hover_t),
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                shadow: Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.35 * hover_t),
                    offset: Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                text_color: Some(Color::WHITE),
            });

        let scrim = container(glass_circle)
            .width(art_size)
            .height(art_size)
            .center_x(art_size)
            .center_y(art_size)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    0.0,
                    0.0,
                    0.0,
                    0.28 * hover_t,
                ))),
                border: Border {
                    radius: Radius::from(art_radius),
                    ..Border::default()
                },
                ..container::Style::default()
            });

        stack![base_artwork, scrim].into()
    } else {
        base_artwork
    };

    let interactive_artwork = mouse_area(artwork_stack)
        .on_enter(p.on_cover_hover)
        .on_exit(p.on_cover_unhover)
        .on_press(p.on_toggle_play)
        .interaction(mouse::Interaction::Pointer);

    // Left-aligned directly under the cover art edge, matching the reference.
    let meta_row = column![
        marquee::marquee_line(p.title, 36, 22.0, theme::TEXT_PRIMARY, true),
        row![
            marquee::marquee_line(p.artist, 34, 15.0, theme::TEXT_SECONDARY, false),
            Space::with_width(Length::Fill),
            text(p.spec_badge).size(11.0).color(theme::TEXT_MUTED),
        ]
        .width(art_size)
        .align_y(Alignment::Center),
    ]
    .spacing(4)
    .width(art_size)
    .align_x(Alignment::Start);

    let centerpiece = column![interactive_artwork, Space::with_height(18), meta_row]
        .align_x(Alignment::Center);

    container(centerpiece)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 24.0,
            bottom: 34.0,
            left: 24.0,
        })
        .into()
}
