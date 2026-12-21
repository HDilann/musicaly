use iced::border::Radius;
use iced::widget::slider;
use iced::{Background, Border, Color, Element, Length};

/// Edge-to-edge bottom seekbar matching the minimalist reference design.
pub fn edge_seekbar<'a, M: Clone + 'a>(
    position_secs: f64,
    duration_secs: f64,
    on_seek: impl Fn(f64) -> M + 'a,
) -> Element<'a, M> {
    let max_val = duration_secs.max(1.0);
    let cur = position_secs.clamp(0.0, max_val);

    slider(0.0..=max_val, cur, on_seek)
        .step(0.25)
        .width(Length::Fill)
        .height(10.0)
        .style(|_theme, status| {
            let hovered = matches!(status, slider::Status::Hovered | slider::Status::Dragged);
            let rail_h = if hovered { 5.0 } else { 3.0 };
            let thumb_size = if hovered { 10.0 } else { 0.0 };

            slider::Style {
                rail: slider::Rail {
                    backgrounds: (
                        Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.94)),
                        Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.18)),
                    ),
                    width: rail_h,
                    border: Border {
                        radius: Radius::from(2.5),
                        ..Border::default()
                    },
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Circle {
                        radius: thumb_size * 0.5,
                    },
                    background: Background::Color(Color::WHITE),
                    border_width: 0.0,
                    border_color: Color::TRANSPARENT,
                },
            }
        })
        .into()
}
