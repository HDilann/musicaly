use iced::widget::{button, column, container, image, row, Space};
use iced::{Alignment, Color, ContentFit, Element, Length};

use crate::library::artwork::AmbientPalette;
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

pub fn view<'a, M: Clone + 'a>(
    title: &'a str,
    artist: &'a str,
    playing: bool,
    cover_handle: Option<image::Handle>,
    palette: AmbientPalette,
    glass_intensity: f32,
    on_prev: M,
    on_toggle_play: M,
    on_next: M,
    on_expand: M,
) -> Element<'a, M> {
    let thumb: Element<'a, M> = if let Some(h) = cover_handle {
        image(h)
            .width(44)
            .height(44)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        container(icons::logo_mark(22.0, theme::TEXT_SECONDARY))
            .width(44)
            .height(44)
            .center_x(44)
            .center_y(44)
            .into()
    };

    let dock = row![
        thumb,
        column![
            marquee::marquee_line(title, 22, 13.0, theme::TEXT_PRIMARY, true),
            marquee::marquee_line(artist, 24, 11.5, theme::TEXT_SECONDARY, false),
        ]
        .spacing(1),
        Space::with_width(Length::Fill),
        button(icons::prev(16.0, theme::TEXT_PRIMARY))
            .padding(7)
            .style(|_t, s| theme::pill_button_style(
                false,
                matches!(s, button::Status::Hovered | button::Status::Pressed)
            ))
            .on_press(on_prev),
        button(if playing {
            icons::pause(18.0, Color::WHITE)
        } else {
            icons::play(18.0, Color::WHITE)
        })
        .padding(9)
        .style(|_t, s| theme::pill_button_style(
            true,
            matches!(s, button::Status::Hovered | button::Status::Pressed)
        ))
        .on_press(on_toggle_play),
        button(icons::next(16.0, theme::TEXT_PRIMARY))
            .padding(7)
            .style(|_t, s| theme::pill_button_style(
                false,
                matches!(s, button::Status::Hovered | button::Status::Pressed)
            ))
            .on_press(on_next),
        button(icons::chevron_down(15.0, theme::TEXT_SECONDARY))
            .padding(7)
            .style(|_t, s| theme::pill_button_style(
                false,
                matches!(s, button::Status::Hovered | button::Status::Pressed)
            ))
            .on_press(on_expand),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    container(dock)
        .width(Length::Fill)
        .padding([10, 14])
        .style(move |_| theme::glass_dock_style(glass_intensity, palette))
        .into()
}
