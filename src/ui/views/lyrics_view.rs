use iced::mouse;
use iced::widget::{button, column, container, image, mouse_area, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length};

use crate::library::artwork::AmbientPalette;
use crate::library::lyrics::LyricsDocument;
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

pub struct LyricsViewProps<'a, M> {
    pub lyrics: &'a LyricsDocument,
    pub position_secs: f64,
    pub title: &'a str,
    pub artist: &'a str,
    pub spec_badge: String,
    pub cover_handle: Option<image::Handle>,
    pub palette: AmbientPalette,
    pub window_width: f32,
    pub window_height: f32,
    pub progress: f32,
    pub on_seek: Box<dyn Fn(f64) -> M + 'a>,
    pub on_toggle_play: M,
}

/// Responsive side-by-side Lyrics split layout matching the reference screenshot:
/// - Wide (`>= 820px`): rounded shadowed cover + metadata on the left (~42%),
///   depth-faded synced lyrics on the right (~58%).
/// - Narrow (`< 820px`): compact header strip above scrollable lyrics.
pub fn view<'a, M: Clone + 'a>(p: LyricsViewProps<'a, M>) -> Element<'a, M> {
    let t = p.progress.clamp(0.0, 1.0);
    let active = p.lyrics.active_index(p.position_secs);
    let is_wide = p.window_width >= 820.0;

    // Build scrollable lyrics column with progressive depth-of-field fade.
    let lyrics_body: Element<'a, M> = if p.lyrics.lines.is_empty() {
        container(
            column![
                text("No lyrics found")
                    .size(20)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, 0.72 * t)),
                text("Add a matching .lrc file beside your song or embed lyrics in its tags.")
                    .size(13)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, 0.42 * t)),
            ]
            .spacing(8)
            .align_x(Alignment::Start),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_y(Length::Fill)
        .padding([0, 12])
        .into()
    } else {
        let mut col = column![Space::with_height(36.0)]
            .spacing(16)
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 16.0,
                right: 26.0,
                bottom: 96.0,
                left: 8.0,
            });

        let active_size = if is_wide {
            (p.window_width * 0.025).clamp(24.0, 31.0)
        } else {
            22.0
        };

        for (i, line) in p.lyrics.lines.iter().enumerate() {
            let (alpha, size, bold) = match active {
                Some(act) => {
                    let dist = i.abs_diff(act);
                    match dist {
                        0 => (1.00, active_size, true),
                        1 => (0.38, active_size * 0.78, false),
                        2 => (0.24, active_size * 0.74, false),
                        _ => (0.12, active_size * 0.70, false),
                    }
                }
                None => (0.52, active_size * 0.76, false),
            };

            let primary_color = Color::from_rgba(1.0, 1.0, 1.0, alpha * t);
            let mut primary_text = text(line.text.as_str()).size(size).color(primary_color);
            if bold {
                primary_text = primary_text.font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                });
            }

            let block: Element<'a, M> = if let Some(ref sec) = line.secondary {
                let sec_alpha = if active == Some(i) { 0.78 } else { alpha * 0.85 };
                let sec_size = (size * 0.62).clamp(13.0, 18.0);
                column![
                    primary_text,
                    text(sec.as_str())
                        .size(sec_size)
                        .color(Color::from_rgba(1.0, 1.0, 1.0, sec_alpha * t)),
                ]
                .spacing(4)
                .into()
            } else {
                primary_text.into()
            };

            if let Some(ts) = line.timestamp_secs {
                col = col.push(
                    button(block)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .style(|_theme, status| {
                            let hovered = matches!(
                                status,
                                button::Status::Hovered | button::Status::Pressed
                            );
                            button::Style {
                                background: Some(Background::Color(if hovered {
                                    Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                                } else {
                                    Color::TRANSPARENT
                                })),
                                text_color: if hovered {
                                    Color::WHITE
                                } else {
                                    theme::TEXT_PRIMARY
                                },
                                border: Border {
                                    radius: iced::border::Radius::from(10.0),
                                    ..Border::default()
                                },
                                ..button::Style::default()
                            }
                        })
                        .on_press((p.on_seek)(ts)),
                );
            } else {
                col = col.push(container(block).padding([6, 10]));
            }
        }

        scrollable(col)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
            .style(theme::glass_scrollable_style)
            .into()
    };

    if is_wide {
        // Compute responsive square cover size bounded by BOTH column width and available height.
        let avail_h = (p.window_height - 230.0).max(180.0);
        let col_w = (p.window_width * 0.36).max(200.0);
        let art_size = avail_h.min(col_w).clamp(180.0, 380.0);
        let art_radius = art_size * 0.052;

        let art_el: Element<'a, M> = if let Some(handle) = p.cover_handle {
            container(
                image(handle)
                    .width(art_size)
                    .height(art_size)
                    .content_fit(ContentFit::Cover),
            )
            .width(art_size)
            .height(art_size)
            .style(move |_| theme::cover_frame_style(p.palette, art_radius))
            .into()
        } else {
            container(icons::logo_mark(art_size * 0.30, Color::from_rgba(1.0, 1.0, 1.0, 0.25)))
                .width(art_size)
                .height(art_size)
                .center_x(art_size)
                .center_y(art_size)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.08, 0.08, 0.10, 0.90))),
                    ..theme::cover_frame_style(p.palette, art_radius)
                })
                .into()
        };

        let left_meta = column![
            marquee::marquee_line(p.title, 34, 21.0, theme::TEXT_PRIMARY, true),
            row![
                marquee::marquee_line(p.artist, 30, 14.5, theme::TEXT_SECONDARY, false),
                Space::with_width(Length::Fill),
                text(p.spec_badge).size(11.0).color(theme::TEXT_MUTED),
            ]
            .width(art_size)
            .align_y(Alignment::Center),
        ]
        .spacing(4)
        .width(art_size)
        .align_x(Alignment::Start);

        let left_col = container(
            column![
                mouse_area(art_el)
                    .on_press(p.on_toggle_play)
                    .interaction(mouse::Interaction::Pointer),
                Space::with_height(16),
                left_meta,
            ]
            .align_x(Alignment::Start),
        )
        .width(Length::FillPortion(42))
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

        let slide_in = (1.0 - t) * 28.0;
        let right_col = container(lyrics_body)
            .width(Length::FillPortion(58))
            .height(Length::Fill)
            .padding(iced::Padding {
                top: 8.0,
                right: 28.0,
                bottom: 8.0,
                left: (12.0 + slide_in).max(0.0),
            });

        container(
            row![left_col, right_col]
                .spacing(24)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([8, 28])
        .into()
    } else {
        // Narrow breakpoint (< 820px): compact header strip above scrollable lyrics.
        let thumb_size = 56.0_f32;
        let thumb: Element<'a, M> = if let Some(handle) = p.cover_handle {
            container(
                image(handle)
                    .width(thumb_size)
                    .height(thumb_size)
                    .content_fit(ContentFit::Cover),
            )
            .width(thumb_size)
            .height(thumb_size)
            .style(move |_| theme::cover_frame_style(p.palette, 6.0))
            .into()
        } else {
            container(icons::logo_mark(26.0, theme::TEXT_SECONDARY))
                .width(thumb_size)
                .height(thumb_size)
                .center_x(thumb_size)
                .center_y(thumb_size)
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08))),
                    ..theme::cover_frame_style(p.palette, 6.0)
                })
                .into()
        };

        let header = row![
            mouse_area(thumb)
                .on_press(p.on_toggle_play)
                .interaction(mouse::Interaction::Pointer),
            column![
                marquee::marquee_line(p.title, 32, 16.0, theme::TEXT_PRIMARY, true),
                marquee::marquee_line(p.artist, 32, 13.0, theme::TEXT_SECONDARY, false),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .padding([8, 12]);

        container(
            column![header, lyrics_body]
                .spacing(8)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([6, 18])
        .into()
    }
}
