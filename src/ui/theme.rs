use iced::border::Radius;
use iced::widget::{container, scrollable, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use crate::library::artwork::AmbientPalette;

pub const TEXT_PRIMARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.96);
pub const TEXT_SECONDARY: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.65);
pub const TEXT_MUTED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.44);
pub const HEART_RED: Color = Color::from_rgb(0.98, 0.24, 0.34);
pub const CLOSE_RED_HOVER: Color = Color::from_rgba(0.90, 0.22, 0.28, 0.68);
pub const TL_GREEN: Color = Color::from_rgb(0.157, 0.784, 0.251); // #28C840
pub const TL_YELLOW: Color = Color::from_rgb(0.996, 0.737, 0.180); // #FEBC2E
pub const TL_RED: Color = Color::from_rgb(1.0, 0.373, 0.341); // #FF5F57
pub const TL_UNFOCUSED: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.22);

pub fn traffic_light_style(
    base: Color,
    focused: bool,
    group_hovered: bool,
    pressed: bool,
) -> iced::widget::button::Style {
    let mut color = if focused || group_hovered {
        base
    } else {
        TL_UNFOCUSED
    };
    if pressed {
        color = Color::from_rgba(color.r * 0.80, color.g * 0.80, color.b * 0.80, color.a);
    }
    iced::widget::button::Style {
        background: Some(Background::Color(color)),
        text_color: Color::from_rgba(0.0, 0.0, 0.0, 0.65),
        border: Border {
            color: Color::from_rgba(0.0, 0.0, 0.0, if focused || group_hovered { 0.16 } else { 0.08 }),
            width: 0.5,
            radius: Radius::from(999.0),
        },
        shadow: Shadow::default(),
    }
}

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

/// High-contrast frosted dark glass surface for floating menus, popovers,
/// drawers, and modals so underlying text never bleeds through.
pub fn glass_overlay_style(
    intensity: f32,
    palette: AmbientPalette,
    progress: f32,
    radius: f32,
) -> container::Style {
    let t = progress.clamp(0.0, 1.0);
    let base_alpha = (0.88 + intensity * 0.06).clamp(0.86, 0.95);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.07 + palette.deep[0] * 0.18,
            0.075 + palette.deep[1] * 0.18,
            0.088 + palette.deep[2] * 0.18,
            base_alpha * t,
        ))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14 * t),
            width: 1.0,
            radius: Radius::from(radius),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.56 * t),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 36.0,
        },
        text_color: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.96 * t)),
    }
}

/// Subtle backdrop dimming scrim behind slide-over drawers and modals.
pub fn scrim_style(alpha: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0,
            0.0,
            0.0,
            alpha.clamp(0.0, 0.60),
        ))),
        ..container::Style::default()
    }
}

pub fn glass_panel_style(intensity: f32) -> container::Style {
    let alpha = (0.88 + intensity * 0.06).clamp(0.86, 0.95);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.07, 0.075, 0.088, alpha))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
            width: 1.0,
            radius: Radius::from(18.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.56),
            offset: Vector::new(-8.0, 10.0),
            blur_radius: 36.0,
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

pub fn glass_scrollbar() -> scrollable::Scrollbar {
    scrollable::Scrollbar::new()
        .width(6.0)
        .scroller_width(5.0)
        .margin(2.0)
}

/// Custom thin Liquid Glass scrollbar style matching `iced 0.13.1`.
pub fn glass_scrollable_style(_theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active => Color::from_rgba(1.0, 1.0, 1.0, 0.18),
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered,
            is_horizontal_scrollbar_hovered,
        } => {
            if is_vertical_scrollbar_hovered || is_horizontal_scrollbar_hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.42)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.24)
            }
        }
        scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged,
            is_horizontal_scrollbar_dragged,
        } => {
            if is_vertical_scrollbar_dragged || is_horizontal_scrollbar_dragged {
                Color::from_rgba(1.0, 1.0, 1.0, 0.56)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.30)
            }
        }
    };

    let rail = scrollable::Rail {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                radius: Radius::from(999.0),
                ..Border::default()
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

/// Liquid Glass toggle switch style matching `iced 0.13.1`.
pub fn glass_toggler_style(_theme: &Theme, status: toggler::Status) -> toggler::Style {
    let (bg, fg, border_col) = match status {
        toggler::Status::Active { is_toggled } => {
            if is_toggled {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.34),
                    Color::WHITE,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.48),
                )
            } else {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.72),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.18),
                )
            }
        }
        toggler::Status::Hovered { is_toggled } => {
            if is_toggled {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.44),
                    Color::WHITE,
                    Color::from_rgba(1.0, 1.0, 1.0, 0.62),
                )
            } else {
                (
                    Color::from_rgba(1.0, 1.0, 1.0, 0.16),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.90),
                    Color::from_rgba(1.0, 1.0, 1.0, 0.28),
                )
            }
        }
        toggler::Status::Disabled => (
            Color::from_rgba(1.0, 1.0, 1.0, 0.05),
            Color::from_rgba(1.0, 1.0, 1.0, 0.32),
            Color::from_rgba(1.0, 1.0, 1.0, 0.08),
        ),
    };

    toggler::Style {
        background: bg,
        background_border_width: 1.0,
        background_border_color: border_col,
        foreground: fg,
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn glass_tooltip_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.08, 0.09, 0.11, 0.92))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.16),
            width: 1.0,
            radius: Radius::from(8.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.40),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
        text_color: Some(TEXT_PRIMARY),
    }
}

pub fn format_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m:02}:{s:02}")
}
