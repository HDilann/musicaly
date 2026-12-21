use iced::border::Radius;
use iced::widget::container;
use iced::{Background, Border, Color, Shadow, Vector};

use crate::library::artwork::AmbientPalette;

pub const TEXT_PRIMARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.96);
pub const TEXT_SECONDARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.65);
pub const TEXT_MUTED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.44);
pub const HEART_RED: Color = Color::from_rgb(0.98, 0.24, 0.34);
pub const CLOSE_RED_HOVER: Color = Color::from_rgba(0.90, 0.22, 0.28, 0.68);

pub const COVER_RADIUS: f32 = 16.0;
pub const DOCK_RADIUS: f32 = 34.0;

pub fn glass_dock_style(intensity: f32, palette: AmbientPalette) -> container::Style {
    let alpha = (0.28 + intensity * 0.26).clamp(0.22, 0.62);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            palette.deep[0] * 0.7 + 0.06,
            palette.deep[1] * 0.7 + 0.06,
            palette.deep[2] * 0.7 + 0.07,
            alpha,
        ))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            width: 1.0,
            radius: Radius::from(DOCK_RADIUS),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.42),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 36.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn glass_card_style(radius: f32, intensity: f32) -> container::Style {
    let alpha = (0.24 + intensity * 0.26).clamp(0.20, 0.58);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.09, 0.10, 0.12, alpha))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: Radius::from(radius),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.36),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn glass_panel_style(intensity: f32) -> container::Style {
    let alpha = (0.58 + intensity * 0.24).clamp(0.50, 0.88);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.06, 0.07, 0.09, alpha))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
            width: 1.0,
            radius: Radius::from(18.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.50),
            offset: Vector::new(-8.0, 8.0),
            blur_radius: 32.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn cover_frame_style(palette: AmbientPalette) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.08, 0.08, 0.10, 0.90))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
            width: 1.0,
            radius: Radius::from(COVER_RADIUS),
        },
        shadow: Shadow {
            color: Color::from_rgba(
                palette.primary[0] * 0.45,
                palette.primary[1] * 0.45,
                palette.primary[2] * 0.45,
                0.55,
            ),
            offset: Vector::new(0.0, 20.0),
            blur_radius: 48.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn pill_button_style(active: bool, hovered: bool) -> iced::widget::button::Style {
    let bg = if active {
        Color::from_rgba(1.0, 1.0, 1.0, 0.18)
    } else if hovered {
        Color::from_rgba(1.0, 1.0, 1.0, 0.11)
    } else {
        Color::TRANSPARENT
    };
    iced::widget::button::Style {
        background: Some(Background::Color(bg)),
        text_color: if active || hovered {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        },
        border: Border {
            color: if active {
                Color::from_rgba(1.0, 1.0, 1.0, 0.22)
            } else {
                Color::TRANSPARENT
            },
            width: if active { 1.0 } else { 0.0 },
            radius: Radius::from(999.0),
        },
        shadow: Shadow::default(),
    }
}

pub fn window_control_style(is_close: bool, hovered: bool) -> iced::widget::button::Style {
    let bg = if hovered {
        if is_close {
            CLOSE_RED_HOVER
        } else {
            Color::from_rgba(1.0, 1.0, 1.0, 0.14)
        }
    } else {
        Color::TRANSPARENT
    };
    iced::widget::button::Style {
        background: Some(Background::Color(bg)),
        text_color: if hovered { TEXT_PRIMARY } else { TEXT_SECONDARY },
        border: Border {
            radius: Radius::from(8.0),
            ..Border::default()
        },
        shadow: Shadow::default(),
    }
}

pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
