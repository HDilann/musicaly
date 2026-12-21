use iced::widget::text;
use iced::{Color, Element};

/// Gracefully truncates long titles/artist strings with an ellipsis.
pub fn truncate_text(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else if max_chars <= 3 {
        "...".to_string()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

pub fn marquee_line<'a, M: 'a>(
    content: &str,
    max_chars: usize,
    size: f32,
    color: Color,
    bold: bool,
) -> Element<'a, M> {
    let display = truncate_text(content, max_chars);
    let mut t = text(display).size(size).color(color);
    if bold {
        t = t.font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::DEFAULT
        });
    }
    t.into()
}
