use std::time::{Duration, Instant};

use iced::alignment::{Horizontal, Vertical};
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Event, Geometry, Path};
use iced::widget::{column, container, image, mouse_area, row, text, Space};
use iced::{
    Alignment, Background, Color, ContentFit, Element, Font, Length, Point, Rectangle, Size,
    Theme,
};

use crate::library::artwork::AmbientPalette;
use crate::library::lyrics::LyricsDocument;
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

/// Per-line spring animation state for Apple Music-style staggered rising lyrics.
#[derive(Debug, Clone, Copy)]
pub struct LyricLineAnim {
    pub y_offset: f32,
    pub velocity: f32,
    pub blur_px: f32,
    pub opacity: f32,
    pub scale: f32,
    pub delay_timer: f32,
    target_y: f32,
    target_blur: f32,
    target_opacity: f32,
    target_scale: f32,
}

impl LyricLineAnim {
    fn new(y: f32, blur: f32, opacity: f32, scale: f32) -> Self {
        Self {
            y_offset: y,
            velocity: 0.0,
            blur_px: blur,
            opacity,
            scale,
            delay_timer: 0.0,
            target_y: y,
            target_blur: blur,
            target_opacity: opacity,
            target_scale: scale,
        }
    }

    fn snap_to_targets(&mut self) {
        self.y_offset = self.target_y;
        self.velocity = 0.0;
        self.blur_px = self.target_blur;
        self.opacity = self.target_opacity;
        self.scale = self.target_scale;
        self.delay_timer = 0.0;
    }

    fn is_settled(&self) -> bool {
        self.delay_timer <= 0.001
            && (self.y_offset - self.target_y).abs() < 0.35
            && self.velocity.abs() < 0.5
            && (self.blur_px - self.target_blur).abs() < 0.05
            && (self.opacity - self.target_opacity).abs() < 0.008
            && (self.scale - self.target_scale).abs() < 0.003
    }

    fn tick(&mut self, dt: f32) {
        if self.delay_timer > 0.0 {
            self.delay_timer = (self.delay_timer - dt).max(0.0);
            return;
        }

        // Critically-damped / slightly overdamped spring for calm, liquid rising motion (~420ms).
        let stiffness = 140.0_f32;
        let damping = 24.0_f32;
        let disp = self.y_offset - self.target_y;
        let accel = -stiffness * disp - damping * self.velocity;
        self.velocity += accel * dt;
        self.y_offset += self.velocity * dt;

        // Smooth exponential easing for blur, opacity, and scale cross-focus.
        let k = 1.0 - (-dt * 8.5).exp();
        self.blur_px += (self.target_blur - self.blur_px) * k;
        self.opacity += (self.target_opacity - self.opacity) * k;
        self.scale += (self.target_scale - self.scale) * k;

        if self.is_settled() {
            self.snap_to_targets();
        }
    }
}

/// Manages per-line staggered spring animation, hover-to-unblur, and manual scroll inertia.
#[derive(Debug, Clone)]
pub struct LyricsAnimState {
    pub lines: Vec<LyricLineAnim>,
    pub last_active: Option<usize>,
    pub hovered_index: Option<usize>,
    pub manual_scroll_offset: f32,
    pub manual_scroll_target: f32,
    pub manual_scroll_until: Option<Instant>,
    pub settled: bool,
}

impl Default for LyricsAnimState {
    fn default() -> Self {
        Self::new()
    }
}

impl LyricsAnimState {
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            last_active: None,
            hovered_index: None,
            manual_scroll_offset: 0.0,
            manual_scroll_target: 0.0,
            manual_scroll_until: None,
            settled: true,
        }
    }

    pub fn reset(&mut self, count: usize) {
        self.lines.clear();
        self.last_active = None;
        self.hovered_index = None;
        self.manual_scroll_offset = 0.0;
        self.manual_scroll_target = 0.0;
        self.manual_scroll_until = None;
        for i in 0..count {
            let y = i as f32 * 64.0;
            self.lines.push(LyricLineAnim::new(y, 2.2, 0.35, 0.90));
        }
        self.settled = false;
    }

    pub fn set_hovered(&mut self, idx: Option<usize>) {
        if self.hovered_index != idx {
            self.hovered_index = idx;
            self.settled = false;
        }
    }

    pub fn add_scroll_delta(&mut self, delta_y: f32) {
        // Scroll wheel moves lyrics upward/downward smoothly and pauses auto-scroll for ~2.75s.
        self.manual_scroll_target += delta_y * 42.0;
        self.manual_scroll_target = self.manual_scroll_target.clamp(-1400.0, 1400.0);
        self.manual_scroll_until = Some(Instant::now() + Duration::from_millis(2750));
        self.settled = false;
    }

    pub fn is_manually_scrolling(&self) -> bool {
        self.manual_scroll_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false)
    }

    pub fn is_settled(&self) -> bool {
        self.settled && !self.is_manually_scrolling()
    }

    pub fn tick(
        &mut self,
        lyrics: &LyricsDocument,
        active: Option<usize>,
        dt: f32,
        reduce_motion: bool,
        lyrics_blur: bool,
    ) {
        let count = lyrics.lines.len();
        if count == 0 {
            self.lines.clear();
            self.settled = true;
            return;
        }

        if self.lines.len() != count {
            self.reset(count);
        }

        // Check if manual scroll grace period expired — smoothly return to focal slot.
        let manual = if let Some(until) = self.manual_scroll_until {
            if Instant::now() >= until {
                self.manual_scroll_until = None;
                self.manual_scroll_target = 0.0;
                false
            } else {
                true
            }
        } else {
            false
        };

        // Smooth scroll offset interpolation.
        if reduce_motion {
            self.manual_scroll_offset = self.manual_scroll_target;
        } else {
            let sk = 1.0 - (-dt * 10.0).exp();
            self.manual_scroll_offset +=
                (self.manual_scroll_target - self.manual_scroll_offset) * sk;
            if (self.manual_scroll_target - self.manual_scroll_offset).abs() < 0.4 {
                self.manual_scroll_offset = self.manual_scroll_target;
            }
        }

        let active_changed = active != self.last_active;
        let is_natural_advance = match (self.last_active, active) {
            (Some(old), Some(new)) => new > old && (new - old) <= 2,
            _ => false,
        };
        let is_large_jump = match (self.last_active, active) {
            (Some(old), Some(new)) => new.abs_diff(old) >= 4,
            _ => false,
        };

        // Compute stacked base Y positions relative to the active line.
        let mut cum_y = Vec::with_capacity(count);
        let mut cursor = 0.0_f32;
        for line in &lyrics.lines {
            cum_y.push(cursor);
            cursor += estimate_line_height(line.text.len(), line.secondary.is_some());
        }
        let anchor_y = active.and_then(|a| cum_y.get(a).copied()).unwrap_or(0.0);

        let mut all_settled =
            (self.manual_scroll_offset - self.manual_scroll_target).abs() < 0.4;

        for i in 0..count {
            let target_y = cum_y[i] - anchor_y + self.manual_scroll_offset;
            let (base_blur, base_opacity, base_scale): (f32, f32, f32) = match active {
                Some(act) => {
                    let dist = i as isize - act as isize;
                    match dist {
                        0 => (0.0, 1.00, 1.00),
                        1 => (2.2, 0.44, 0.90),
                        2 => (3.8, 0.28, 0.86),
                        d if d >= 3 => (5.2, 0.14, 0.83),
                        -1 => (2.0, 0.28, 0.90),
                        _ => (3.8, 0.12, 0.85),
                    }
                }
                None => (0.0, 0.62, 0.92),
            };

            let is_hovered = self.hovered_index == Some(i);
            let target_blur = if !lyrics_blur || is_hovered {
                0.0
            } else if manual {
                base_blur * 0.25
            } else {
                base_blur
            };
            let target_opacity = if is_hovered {
                base_opacity.max(0.88)
            } else if manual {
                base_opacity.max(0.56)
            } else {
                base_opacity
            };
            let target_scale = if is_hovered {
                base_scale.max(0.95)
            } else {
                base_scale
            };

            let anim = &mut self.lines[i];
            anim.target_y = target_y;
            anim.target_blur = target_blur;
            anim.target_opacity = target_opacity;
            anim.target_scale = target_scale;

            if active_changed && !reduce_motion {
                if is_natural_advance {
                    if let Some(act) = active {
                        let dist = i as isize - act as isize;
                        if dist > 0 && dist <= 7 {
                            // Staggered wave rising from active line downward.
                            anim.delay_timer = ((dist as f32) * 0.045).clamp(0.0, 0.26);
                        } else {
                            anim.delay_timer = 0.0;
                        }
                    }
                } else if is_large_jump {
                    // Rapid seek: glide cleanly without stacked wave lag.
                    anim.delay_timer = 0.0;
                }
            }

            if reduce_motion {
                anim.snap_to_targets();
            } else {
                anim.tick(dt);
                if !anim.is_settled() {
                    all_settled = false;
                }
            }
        }

        self.last_active = active;
        self.settled = all_settled;
    }
}

fn estimate_line_height(char_count: usize, has_secondary: bool) -> f32 {
    let wrapped_lines = ((char_count as f32 / 34.0).ceil() as usize).clamp(1, 3) as f32;
    let base = wrapped_lines * 36.0 + if has_secondary { 26.0 } else { 0.0 };
    base + 22.0
}

pub struct LyricsViewProps<'a, M> {
    pub lyrics: &'a LyricsDocument,
    pub anim: &'a LyricsAnimState,
    pub position_secs: f64,
    pub title: &'a str,
    pub artist: &'a str,
    pub spec_badge: String,
    pub cover_handle: Option<image::Handle>,
    pub palette: AmbientPalette,
    pub window_width: f32,
    pub window_height: f32,
    pub progress: f32,
    pub lyrics_blur: bool,
    pub on_seek: Box<dyn Fn(f64) -> M + 'a>,
    pub on_hover: Box<dyn Fn(Option<usize>) -> M + 'a>,
    pub on_scroll: Box<dyn Fn(f32) -> M + 'a>,
    pub on_toggle_play: M,
}

/// Responsive side-by-side Lyrics split layout with staggered rising animation
/// and weighted multi-sample radial defocus blur on inactive/unsung lines.
pub fn view<'a, M: Clone + 'a>(p: LyricsViewProps<'a, M>) -> Element<'a, M> {
    let t = p.progress.clamp(0.0, 1.0);
    let active = p.lyrics.active_index(p.position_secs);
    let is_wide = p.window_width >= 820.0;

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
        let base_font = if is_wide {
            (p.window_width * 0.025).clamp(25.0, 31.0)
        } else {
            22.0
        };

        let program = LyricsCanvas {
            lyrics: p.lyrics,
            anim: p.anim,
            active_index: active,
            base_font,
            view_alpha: t,
            lyrics_blur: p.lyrics_blur,
            on_seek: p.on_seek,
            on_hover: p.on_hover,
            on_scroll: p.on_scroll,
        };

        Canvas::new(program)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    if is_wide {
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
            container(icons::logo_mark(
                art_size * 0.30,
                Color::from_rgba(1.0, 1.0, 1.0, 0.25),
            ))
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

struct LyricsCanvas<'a, M> {
    lyrics: &'a LyricsDocument,
    anim: &'a LyricsAnimState,
    active_index: Option<usize>,
    base_font: f32,
    view_alpha: f32,
    lyrics_blur: bool,
    on_seek: Box<dyn Fn(f64) -> M + 'a>,
    on_hover: Box<dyn Fn(Option<usize>) -> M + 'a>,
    on_scroll: Box<dyn Fn(f32) -> M + 'a>,
}

impl<'a, M> LyricsCanvas<'a, M> {
    fn hit_test(&self, bounds: Rectangle, cursor: mouse::Cursor) -> Option<usize> {
        let pos = cursor.position_in(bounds)?;
        let focal_y = bounds.height * 0.36;
        for (i, line) in self.lyrics.lines.iter().enumerate() {
            let Some(anim) = self.anim.lines.get(i) else {
                continue;
            };
            let y = focal_y + anim.y_offset;
            let h = estimate_line_height(line.text.len(), line.secondary.is_some()) - 8.0;
            if pos.y >= y - 6.0 && pos.y <= y + h {
                return Some(i);
            }
        }
        None
    }
}

impl<'a, M: Clone> canvas::Program<M> for LyricsCanvas<'a, M> {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<M>) {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let hit = self.hit_test(bounds, cursor);
                if hit != self.anim.hovered_index {
                    return (canvas::event::Status::Captured, Some((self.on_hover)(hit)));
                }
                (canvas::event::Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if self.anim.hovered_index.is_some() {
                    return (canvas::event::Status::Captured, Some((self.on_hover)(None)));
                }
                (canvas::event::Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(idx) = self.hit_test(bounds, cursor) {
                    if let Some(ts) = self.lyrics.lines.get(idx).and_then(|l| l.timestamp_secs) {
                        return (canvas::event::Status::Captured, Some((self.on_seek)(ts)));
                    }
                }
                (canvas::event::Status::Ignored, None)
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if cursor.position_in(bounds).is_some() {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => y,
                        mouse::ScrollDelta::Pixels { y, .. } => y / 32.0,
                    };
                    if dy.abs() > 0.001 {
                        return (canvas::event::Status::Captured, Some((self.on_scroll)(dy)));
                    }
                }
                (canvas::event::Status::Ignored, None)
            }
            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let focal_y = bounds.height * 0.36;
        let pad_x = 12.0_f32;
        let top_fade = (bounds.height * 0.16).max(40.0);
        let bottom_fade = (bounds.height * 0.18).max(48.0);

        for (i, line) in self.lyrics.lines.iter().enumerate() {
            let Some(anim) = self.anim.lines.get(i) else {
                continue;
            };
            let y = focal_y + anim.y_offset;
            if y < -120.0 || y > bounds.height + 120.0 {
                continue;
            }

            // Smooth top/bottom viewport edge alpha falloff so lines melt into the background.
            let edge_fade = if y < top_fade {
                (y / top_fade).clamp(0.0, 1.0)
            } else if y > bounds.height - bottom_fade {
                ((bounds.height - y) / bottom_fade).clamp(0.0, 1.0)
            } else {
                1.0
            };

            let alpha = (anim.opacity * edge_fade * self.view_alpha).clamp(0.0, 1.0);
            if alpha <= 0.008 {
                continue;
            }

            let is_active = self.active_index == Some(i);
            let is_hovered = self.anim.hovered_index == Some(i);
            let font_size = (self.base_font * anim.scale).clamp(16.0, 34.0);
            let font = if is_active {
                Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                }
            } else {
                Font::DEFAULT
            };

            if is_hovered {
                let h = estimate_line_height(line.text.len(), line.secondary.is_some()) - 14.0;
                let pill = Path::rounded_rectangle(
                    Point::new(pad_x - 10.0, y - 6.0),
                    Size::new((bounds.width - pad_x).max(40.0), h.max(36.0)),
                    iced::border::Radius::from(10.0),
                );
                frame.fill(&pill, Color::from_rgba(1.0, 1.0, 1.0, 0.07 * self.view_alpha));
            }

            let blur = if self.lyrics_blur { anim.blur_px } else { 0.0 };
            draw_blurred_text(
                &mut frame,
                &line.text,
                Point::new(pad_x, y),
                font_size,
                font,
                alpha,
                blur,
            );

            if let Some(ref sec) = line.secondary {
                let sec_size = (font_size * 0.62).clamp(13.0, 19.0);
                let sec_alpha = if is_active {
                    (0.78 * edge_fade * self.view_alpha).clamp(0.0, 1.0)
                } else {
                    (alpha * 0.85).clamp(0.0, 1.0)
                };
                draw_blurred_text(
                    &mut frame,
                    sec,
                    Point::new(pad_x, y + font_size * 1.24),
                    sec_size,
                    Font::DEFAULT,
                    sec_alpha,
                    blur,
                );
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.hit_test(bounds, cursor).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Draw text crisply when `blur_px < 0.35`, otherwise render a weighted radial
/// Gaussian-style multi-sample offset kernel with normalized per-pass alpha so
/// total brightness matches target opacity cleanly.
fn draw_blurred_text(
    frame: &mut canvas::Frame,
    content: &str,
    pos: Point,
    size: f32,
    font: Font,
    target_alpha: f32,
    blur_px: f32,
) {
    if blur_px < 0.35 {
        frame.fill_text(canvas::Text {
            content: content.to_string(),
            position: pos,
            color: Color::from_rgba(1.0, 1.0, 1.0, target_alpha),
            size: size.into(),
            line_height: iced::widget::text::LineHeight::Relative(1.18),
            font,
            horizontal_alignment: Horizontal::Left,
            vertical_alignment: Vertical::Top,
            shaping: iced::widget::text::Shaping::Advanced,
        });
        return;
    }

    let r1 = blur_px * 0.5;
    let r2 = blur_px;
    let use_outer = blur_px > 2.4;

    const RING_DIRS: [(f32, f32); 8] = [
        (1.0, 0.0),
        (0.707, 0.707),
        (0.0, 1.0),
        (-0.707, 0.707),
        (-1.0, 0.0),
        (-0.707, -0.707),
        (0.0, -1.0),
        (0.707, -0.707),
    ];

    let center_w = if use_outer { 0.22 } else { 0.32 };
    let inner_w = if use_outer { 0.0625 } else { 0.085 };
    let outer_w = 0.035;

    let emit = |frame: &mut canvas::Frame, dx: f32, dy: f32, weight: f32| {
        let a = (target_alpha * weight).clamp(0.0, 1.0);
        if a > 0.004 {
            frame.fill_text(canvas::Text {
                content: content.to_string(),
                position: Point::new(pos.x + dx, pos.y + dy),
                color: Color::from_rgba(1.0, 1.0, 1.0, a),
                size: size.into(),
                line_height: iced::widget::text::LineHeight::Relative(1.18),
                font,
                horizontal_alignment: Horizontal::Left,
                vertical_alignment: Vertical::Top,
                shaping: iced::widget::text::Shaping::Advanced,
            });
        }
    };

    emit(frame, 0.0, 0.0, center_w);
    for (dx, dy) in RING_DIRS {
        emit(frame, dx * r1, dy * r1, inner_w);
    }
    if use_outer {
        for (dx, dy) in RING_DIRS {
            emit(frame, dx * r2, dy * r2, outer_w);
        }
    }
}
