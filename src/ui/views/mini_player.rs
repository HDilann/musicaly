use iced::border::Radius;
use iced::mouse;
use iced::widget::{
    button, column, container, image, mouse_area, row, text, tooltip, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};

use crate::library::artwork::AmbientPalette;
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

pub struct MiniPlayerProps<'a, M> {
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub pinned: bool,
    pub focused: bool,
    pub traffic_hover_t: f32,
    pub progress: f32,
    pub cover_handle: Option<image::Handle>,
    pub palette: AmbientPalette,
    pub glass_intensity: f32,
    pub on_drag_or_double_click: M,
    pub on_prev: M,
    pub on_toggle_play: M,
    pub on_next: M,
    pub on_toggle_pin: M,
    pub on_expand: M,
    pub on_close: M,
    pub on_traffic_hover: M,
    pub on_traffic_unhover: M,
}

fn mini_tooltip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    tip: &'static str,
) -> Element<'a, M> {
    tooltip(
        content,
        text(tip).size(11.0).color(theme::TEXT_PRIMARY),
        tooltip::Position::Top,
    )
    .padding(6)
    .style(theme::glass_tooltip_style)
    .into()
}

pub fn view<'a, M: Clone + 'a>(p: MiniPlayerProps<'a, M>) -> Element<'a, M> {
    let thumb: Element<'a, M> = if let Some(h) = p.cover_handle {
        container(
            image(h)
                .width(50)
                .height(50)
                .content_fit(ContentFit::Cover),
        )
        .width(50)
        .height(50)
        .style(|_t| container::Style {
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..container::Style::default()
        })
        .into()
    } else {
        container(icons::logo_mark(24.0, theme::TEXT_SECONDARY))
            .width(50)
            .height(50)
            .center_x(50)
            .center_y(50)
            .style(|_t| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
                    width: 1.0,
                    radius: Radius::from(10.0),
                },
                ..container::Style::default()
            })
            .into()
    };

    // Draggable non-button area (drag anywhere here; double-click to expand).
    let drag_area = mouse_area(
        row![
            thumb,
            column![
                marquee::marquee_line(p.title, 28, 13.5, theme::TEXT_PRIMARY, true),
                marquee::marquee_line(p.artist, 28, 11.5, theme::TEXT_SECONDARY, false),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(p.on_drag_or_double_click)
    .interaction(mouse::Interaction::Grab);

    let playback_controls = row![
        button(icons::prev(15.0, theme::TEXT_PRIMARY))
            .padding(6)
            .style(|_t, s| theme::pill_button_style(
                false,
                matches!(s, button::Status::Hovered | button::Status::Pressed)
            ))
            .on_press(p.on_prev),
        button(if p.playing {
            icons::pause(16.0, Color::WHITE)
        } else {
            icons::play(16.0, Color::WHITE)
        })
        .padding(8)
        .style(|_t, s| theme::pill_button_style(
            true,
            matches!(s, button::Status::Hovered | button::Status::Pressed)
        ))
        .on_press(p.on_toggle_play),
        button(icons::next(15.0, theme::TEXT_PRIMARY))
            .padding(6)
            .style(|_t, s| theme::pill_button_style(
                false,
                matches!(s, button::Status::Hovered | button::Status::Pressed)
            ))
            .on_press(p.on_next),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let hover_t = p.traffic_hover_t.clamp(0.0, 1.0);
    let glyph_color = Color::from_rgba(0.0, 0.0, 0.0, 0.65 * hover_t);
    let dot_size = 12.0;

    let green_content: Element<'a, M> = if hover_t > 0.02 {
        container(icons::tl_zoom(8.0, glyph_color))
            .width(dot_size)
            .height(dot_size)
            .center_x(dot_size)
            .center_y(dot_size)
            .into()
    } else {
        Space::with_width(dot_size).height(dot_size).into()
    };

    let red_content: Element<'a, M> = if hover_t > 0.02 {
        container(icons::tl_close(8.0, glyph_color))
            .width(dot_size)
            .height(dot_size)
            .center_x(dot_size)
            .center_y(dot_size)
            .into()
    } else {
        Space::with_width(dot_size).height(dot_size).into()
    };

    let dot_cluster = mouse_area(
        row![
            mini_tooltip(
                button(green_content)
                    .width(dot_size)
                    .height(dot_size)
                    .padding(0)
                    .style(move |_t, s| {
                        let pressed = matches!(s, button::Status::Pressed);
                        theme::traffic_light_style(theme::TL_GREEN, p.focused, hover_t > 0.02, pressed)
                    })
                    .on_press(p.on_expand),
                "Expand to full player"
            ),
            mini_tooltip(
                button(red_content)
                    .width(dot_size)
                    .height(dot_size)
                    .padding(0)
                    .style(move |_t, s| {
                        let pressed = matches!(s, button::Status::Pressed);
                        theme::traffic_light_style(theme::TL_RED, p.focused, hover_t > 0.02, pressed)
                    })
                    .on_press(p.on_close),
                "Close mini player"
            ),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .on_enter(p.on_traffic_hover)
    .on_exit(p.on_traffic_unhover)
    .interaction(mouse::Interaction::Pointer);

    let window_controls = column![
        row![
            mini_tooltip(
                button(icons::pin(
                    12.0,
                    if p.pinned {
                        Color::WHITE
                    } else {
                        theme::TEXT_MUTED
                    },
                    p.pinned
                ))
                .padding(4)
                .style(move |_t, s| theme::pill_button_style(
                    p.pinned,
                    matches!(s, button::Status::Hovered | button::Status::Pressed)
                ))
                .on_press(p.on_toggle_pin),
                "Toggle always on top"
            ),
            container(Space::with_width(1.0).height(11.0)).style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.12))),
                ..container::Style::default()
            }),
            dot_cluster,
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        playback_controls,
    ]
    .spacing(5)
    .align_x(Alignment::End);

    // Slim 2px progress bar along the bottom edge of the mini player card.
    let pct = p.progress.clamp(0.0, 1.0);
    let fill_portion = ((pct * 1000.0).round() as u16).max(1);
    let rem_portion = 1000_u16.saturating_sub(fill_portion).max(1);
    let progress_bar = row![
        container(Space::with_height(2.0))
            .width(Length::FillPortion(fill_portion))
            .height(2.0)
            .style(|_t| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.90))),
                ..container::Style::default()
            }),
        container(Space::with_height(2.0))
            .width(Length::FillPortion(rem_portion))
            .height(2.0)
            .style(|_t| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.14))),
                ..container::Style::default()
            }),
    ]
    .width(Length::Fill)
    .height(2.0);

    let body = column![
        container(
            row![drag_area, window_controls]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(iced::Padding {
            top: 8.0,
            right: 12.0,
            bottom: 8.0,
            left: 10.0,
        })
        .width(Length::Fill),
        progress_bar,
    ]
    .width(Length::Fill);

    let alpha = (0.34 + p.glass_intensity * 0.30).clamp(0.28, 0.70);
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                p.palette.deep[0] * 0.7 + 0.05,
                p.palette.deep[1] * 0.7 + 0.05,
                p.palette.deep[2] * 0.7 + 0.06,
                alpha,
            ))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                width: 1.0,
                radius: Radius::from(16.0),
            },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
                offset: Vector::new(0.0, 8.0),
                blur_radius: 24.0,
            },
            text_color: Some(theme::TEXT_PRIMARY),
        })
        .into()
}
