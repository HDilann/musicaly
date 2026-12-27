use iced::widget::svg;
use iced::{Color, Element};

fn icon_svg<'a, M: 'a>(markup: &'static str, size: f32, color: Color) -> Element<'a, M> {
    let handle = svg::Handle::from_memory(markup.as_bytes());
    svg(handle)
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

pub fn logo_mark<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(include_str!("../../../assets/logo.svg"), size, color)
}

pub fn chevron_down<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"#,
        size,
        color,
    )
}

pub fn more_horiz<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><circle cx="6" cy="12" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="18" cy="12" r="1.6"/></svg>"#,
        size,
        color,
    )
}

pub fn more_vert<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="6" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="12" cy="18" r="1.6"/></svg>"#,
        size,
        color,
    )
}

pub fn win_minimize<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M5 12h14"/></svg>"#,
        size,
        color,
    )
}

pub fn win_maximize<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="1.5"/></svg>"#,
        size,
        color,
    )
}

pub fn win_close<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>"#,
        size,
        color,
    )
}

pub fn shuffle<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/></svg>"#,
        size,
        color,
    )
}

pub fn prev<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M6 5h2v14H6V5zm3.5 7L19 5v14l-9.5-7z"/></svg>"#,
        size,
        color,
    )
}

pub fn next<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M16 5h2v14h-2V5zM5 5l9.5 7L5 19V5z"/></svg>"#,
        size,
        color,
    )
}

pub fn play<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M7 4.8v14.4c0 .7.8 1.1 1.4.7l11.2-7.2c.5-.3.5-1.1 0-1.4L8.4 4.1C7.8 3.7 7 4.1 7 4.8z"/></svg>"#,
        size,
        color,
    )
}

pub fn pause<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4.2" height="16" rx="1.2"/><rect x="13.8" y="4" width="4.2" height="16" rx="1.2"/></svg>"#,
        size,
        color,
    )
}

pub fn repeat<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m17 2 4 4-4 4"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/></svg>"#,
        size,
        color,
    )
}

pub fn repeat_one<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m17 2 4 4-4 4"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/><path d="M12 10v5m-1.5-4L12 10"/></svg>"#,
        size,
        color,
    )
}

pub fn heart<'a, M: 'a>(size: f32, color: Color, filled: bool) -> Element<'a, M> {
    if filled {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 20.6l-1.45-1.32C5.4 14.6 2 11.5 2 7.7 2 4.6 4.42 2.2 7.5 2.2c1.74 0 3.41.81 4.5 2.09C13.09 3.01 14.76 2.2 16.5 2.2 19.58 2.2 22 4.6 22 7.7c0 3.8-3.4 6.9-8.55 11.58L12 20.6z"/></svg>"#,
            size,
            color,
        )
    } else {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M19.5 12.6L12 20l-7.5-7.4a5 5 0 0 1 7.07-7.07L12 6l.43-.47a5 5 0 1 1 7.07 7.07z"/></svg>"#,
            size,
            color,
        )
    }
}

pub fn hide_track<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M5.6 5.6l12.8 12.8"/></svg>"#,
        size,
        color,
    )
}

pub fn volume<'a, M: 'a>(size: f32, color: Color, muted: bool) -> Element<'a, M> {
    if muted {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M22 9l-6 6M16 9l6 6"/></svg>"#,
            size,
            color,
        )
    } else {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M15.5 8.5a5 5 0 0 1 0 7M18.8 5.2a9.5 9.5 0 0 1 0 13.6"/></svg>"#,
            size,
            color,
        )
    }
}

pub fn lyrics_mic<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6.5A3.5 3.5 0 0 1 7.5 3h9A3.5 3.5 0 0 1 20 6.5v7A3.5 3.5 0 0 1 16.5 17H11l-4.5 3.5V17h0A3.5 3.5 0 0 1 4 13.5v-7z"/><path d="M8 8h8M8 11.2h6.5M8 14.2h4"/></svg>"#,
        size,
        color,
    )
}

pub fn queue<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h10"/></svg>"#,
        size,
        color,
    )
}

pub fn audio_device<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 18v-6a9 9 0 0 1 18 0v6"/><path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3v5zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3v5z"/></svg>"#,
        size,
        color,
    )
}

pub fn folder<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/></svg>"#,
        size,
        color,
    )
}

pub fn settings<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c0 .66.26 1.3.73 1.77.47.47 1.11.73 1.77.73H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>"#,
        size,
        color,
    )
}

pub fn expand_restore<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/></svg>"#,
        size,
        color,
    )
}

pub fn tl_close<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3.2 3.2L8.8 8.8M8.8 3.2L3.2 8.8"/></svg>"#,
        size,
        color,
    )
}

pub fn tl_minimize<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2.6 6h6.8"/></svg>"#,
        size,
        color,
    )
}

pub fn tl_zoom<'a, M: 'a>(size: f32, color: Color) -> Element<'a, M> {
    icon_svg(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="currentColor"><path d="M2.5 5.6V2.5h3.1L2.5 5.6zM9.5 6.4v3.1H6.4l3.1-3.1z"/></svg>"#,
        size,
        color,
    )
}

pub fn pin<'a, M: 'a>(size: f32, color: Color, pinned: bool) -> Element<'a, M> {
    if pinned {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M16 3l5 5-2 2-2-1-4 4 1 5-2 2-4-4-5 5-1-1 5-5-4-4 2-2 5 1 4-4-1-2 2-2z"/></svg>"#,
            size,
            color,
        )
    } else {
        icon_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 3l5 5-2 2-2-1-4 4 1 5-2 2-4-4-5 5"/><path d="M3 14l4-4 1 5"/></svg>"#,
            size,
            color,
        )
    }
}
