use iced::widget::{button, column, container, scrollable, text};
use iced::{Alignment, Color, Element, Length};

use crate::library::lyrics::LyricsDocument;
use crate::ui::theme;

pub fn view<'a, M: Clone + 'a>(
    lyrics: &'a LyricsDocument,
    position_secs: f64,
    glass_intensity: f32,
    on_seek: impl Fn(f64) -> M + 'a,
    on_close: M,
) -> Element<'a, M> {
    let active = lyrics.active_index(position_secs);

    let content: Element<'a, M> = if lyrics.lines.is_empty() {
        container(
            column![
                text("No lyrics found for this track")
                    .size(18)
                    .color(theme::TEXT_SECONDARY),
                text("Place a matching .lrc or .txt file next to your audio file.")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        let mut col = column![].spacing(12).width(Length::Fill).padding(20);
        for (i, line) in lyrics.lines.iter().enumerate() {
            let is_active = active == Some(i);
            let color = if is_active {
                Color::WHITE
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.42)
            };
            let size = if is_active { 24.0 } else { 17.0 };

            let label = text(line.text.as_str()).size(size).color(color);
            if let Some(ts) = line.timestamp_secs {
                col = col.push(
                    button(label)
                        .padding([4, 8])
                        .style(|_t, status| {
                            let hovered =
                                matches!(status, button::Status::Hovered | button::Status::Pressed);
                            theme::pill_button_style(false, hovered)
                        })
                        .on_press(on_seek(ts)),
                );
            } else {
                col = col.push(container(label).padding([4, 8]));
            }
        }
        scrollable(col)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
            .style(theme::glass_scrollable_style)
            .into()
    };

    let card = container(
        column![
            button(text("Close Lyrics").size(12).color(theme::TEXT_SECONDARY))
                .padding([5, 12])
                .style(|_t, status| {
                    let hovered =
                        matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(false, hovered)
                })
                .on_press(on_close),
            content,
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(18)
    .style(move |_| theme::glass_card_style(22.0, glass_intensity));

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([10, 48])
        .into()
}
