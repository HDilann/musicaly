use iced::widget::container;
use iced::{Element, Length};

use crate::ui::theme;

/// Reusable Liquid Glass rounded container widget.
pub fn glass_card<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    radius: f32,
    intensity: f32,
) -> Element<'a, M> {
    container(content)
        .style(move |_theme| theme::glass_card_style(radius, intensity))
        .into()
}

/// Reusable slide-over Liquid Glass panel container.
pub fn glass_panel<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    width: f32,
    intensity: f32,
) -> Element<'a, M> {
    container(content)
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .padding(18)
        .style(move |_theme| theme::glass_panel_style(intensity))
        .into()
}
