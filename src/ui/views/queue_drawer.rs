use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};

use crate::library::artwork::AmbientPalette;
use crate::library::db::TrackRecord;
use crate::ui::theme;
use crate::ui::widgets::marquee;

pub struct QueueDrawerProps<'a, M> {
    pub items: &'a [TrackRecord],
    pub current_index: Option<usize>,
    pub palette: AmbientPalette,
    pub glass_intensity: f32,
    pub progress: f32,
    pub on_play_index: Box<dyn Fn(usize) -> M + 'a>,
    pub on_move_up: Box<dyn Fn(usize) -> M + 'a>,
    pub on_move_down: Box<dyn Fn(usize) -> M + 'a>,
    pub on_remove: Box<dyn Fn(usize) -> M + 'a>,
    pub on_save_playlist: M,
    pub on_close: M,
}

pub fn view<'a, M: Clone + 'a>(p: QueueDrawerProps<'a, M>) -> Element<'a, M> {
    let header = row![
        text("Up Next")
            .size(16)
            .font(iced::Font {
                weight: iced::font::Weight::Bold,
                ..iced::Font::DEFAULT
            })
            .color(theme::TEXT_PRIMARY),
        Space::with_width(Length::Fill),
        button(text("Save Playlist").size(11.5))
            .padding([5, 10])
            .style(|_t, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(false, hovered)
            })
            .on_press(p.on_save_playlist),
        button(text("×").size(14))
            .padding([4, 9])
            .style(|_t, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::window_control_style(
                    false,
                    hovered,
                )
            })
            .on_press(p.on_close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(4);
    for (idx, track) in p.items.iter().enumerate() {
        let active = p.current_index == Some(idx);
        let row_actions = row![
            button(text("↑").size(11))
                .width(24)
                .height(24)
                .padding(2)
                .style(|_t, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(false, hovered)
                })
                .on_press((p.on_move_up)(idx)),
            button(text("↓").size(11))
                .width(24)
                .height(24)
                .padding(2)
                .style(|_t, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(false, hovered)
                })
                .on_press((p.on_move_down)(idx)),
            button(text("×").size(12))
                .width(24)
                .height(24)
                .padding(2)
                .style(|_t, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::window_control_style(true, hovered)
                })
                .on_press((p.on_remove)(idx)),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        list = list.push(
            row![
                button(
                    column![
                        marquee::marquee_line(
                            track.display_title(),
                            24,
                            13.0,
                            theme::TEXT_PRIMARY,
                            active,
                        ),
                        marquee::marquee_line(
                            track.display_artist(),
                            26,
                            11.0,
                            theme::TEXT_SECONDARY,
                            false,
                        ),
                    ]
                    .spacing(1)
                    .width(Length::Fill)
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(move |_t, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(active, hovered)
                })
                .on_press((p.on_play_index)(idx)),
                row_actions,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let padded_list = container(list).padding(iced::Padding {
        top: 0.0,
        right: 14.0,
        bottom: 24.0,
        left: 0.0,
    });

    container(
        column![
            header,
            scrollable(padded_list)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
                .style(theme::glass_scrollable_style),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(348.0))
    .height(Length::Fill)
    .padding(18)
    .style(move |_| theme::glass_overlay_style(p.glass_intensity, p.palette, p.progress, 18.0))
    .into()
}
