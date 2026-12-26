use iced::widget::{button, column, row, scrollable, text, Space};
use iced::{Alignment, Element, Length};

use crate::library::db::TrackRecord;
use crate::ui::theme;
use crate::ui::widgets::glass_surface;

pub struct QueueDrawerProps<'a, M> {
    pub items: &'a [TrackRecord],
    pub current_index: Option<usize>,
    pub glass_intensity: f32,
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
                theme::pill_button_style(false, hovered)
            })
            .on_press(p.on_close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(4);
    for (idx, track) in p.items.iter().enumerate() {
        let active = p.current_index == Some(idx);
        list = list.push(
            row![
                button(
                    column![
                        text(track.display_title().to_string())
                            .size(13)
                            .color(theme::TEXT_PRIMARY),
                        text(track.display_artist().to_string())
                            .size(11)
                            .color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(1)
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(move |_t, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(active, hovered)
                })
                .on_press((p.on_play_index)(idx)),
                button(text("↑").size(11))
                    .padding([4, 6])
                    .style(|_t, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        theme::pill_button_style(false, hovered)
                    })
                    .on_press((p.on_move_up)(idx)),
                button(text("↓").size(11))
                    .padding([4, 6])
                    .style(|_t, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        theme::pill_button_style(false, hovered)
                    })
                    .on_press((p.on_move_down)(idx)),
                button(text("×").size(12))
                    .padding([4, 6])
                    .style(|_t, status| {
                        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                        theme::pill_button_style(false, hovered)
                    })
                    .on_press((p.on_remove)(idx)),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }

    glass_surface::glass_panel(
        column![
            header,
            scrollable(iced::widget::container(list).padding(iced::Padding {
                top: 0.0,
                right: 12.0,
                bottom: 24.0,
                left: 0.0,
            }))
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
            .style(theme::glass_scrollable_style),
        ]
        .spacing(12),
        330.0,
        p.glass_intensity,
    )
}
