use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Alignment, Color, Element, Length};

use crate::library::db::{PlaylistRecord, TrackRecord};
use crate::ui::theme;
use crate::ui::widgets::{icons, marquee};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryTab {
    AllTracks,
    Albums,
    Artists,
    Folders,
    Playlists,
    Favorites,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Title,
    Artist,
    Duration,
    Format,
    DateAdded,
}

pub struct LibraryProps<'a, M> {
    pub tab: LibraryTab,
    pub search: &'a str,
    pub sort: SortOrder,
    pub tracks: &'a [TrackRecord],
    pub playlists: &'a [PlaylistRecord],
    pub current_track_id: Option<i64>,
    pub glass_intensity: f32,
    pub on_tab: Box<dyn Fn(LibraryTab) -> M + 'a>,
    pub on_search: Box<dyn Fn(String) -> M + 'a>,
    pub on_sort: Box<dyn Fn(SortOrder) -> M + 'a>,
    pub on_play_track: Box<dyn Fn(i64) -> M + 'a>,
    pub on_toggle_fav: Box<dyn Fn(i64) -> M + 'a>,
    pub on_add_folder: M,
    pub on_back: M,
}

pub fn view<'a, M: Clone + 'a>(p: LibraryProps<'a, M>) -> Element<'a, M> {
    let tabs = [
        (LibraryTab::AllTracks, "All Tracks"),
        (LibraryTab::Albums, "Albums"),
        (LibraryTab::Artists, "Artists"),
        (LibraryTab::Folders, "Folders"),
        (LibraryTab::Playlists, "Playlists"),
        (LibraryTab::Favorites, "Favorites"),
    ];

    let mut tab_row = row![].spacing(4).align_y(Alignment::Center);
    for (tab, label) in tabs {
        let active = p.tab == tab;
        tab_row = tab_row.push(
            button(text(label).size(12.0))
                .padding([5, 11])
                .style(move |_theme, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    theme::pill_button_style(active, hovered)
                })
                .on_press((p.on_tab)(tab)),
        );
    }

    let search_box = text_input("Search…", p.search)
        .on_input(p.on_search)
        .padding([6, 12])
        .width(Length::FillPortion(2))
        .size(12.5)
        .style(|_theme, _status| text_input::Style {
            background: iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.08)),
            border: iced::Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.14),
                width: 1.0,
                radius: iced::border::Radius::from(999.0),
            },
            icon: theme::TEXT_SECONDARY,
            placeholder: theme::TEXT_MUTED,
            value: theme::TEXT_PRIMARY,
            selection: Color::from_rgba(1.0, 1.0, 1.0, 0.25),
        });

    let header = row![
        button(text("Now Playing").size(12.0))
            .padding([5, 11])
            .style(|_theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(false, hovered)
            })
            .on_press(p.on_back),
        scrollable(tab_row)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::new()
                    .width(0.0)
                    .margin(0.0)
                    .scroller_width(0.0),
            ))
            .width(Length::FillPortion(5)),
        search_box,
        button(
            row![
                icons::folder(14.0, Color::WHITE),
                text("Add").size(12.0).color(Color::WHITE),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([5, 11])
        .style(|_theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            theme::pill_button_style(true, hovered)
        })
        .on_press(p.on_add_folder),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let sort_bar = row![
        text(format!("{} items", p.tracks.len()))
            .size(11.5)
            .color(theme::TEXT_MUTED),
        Space::with_width(Length::Fill),
        text("Sort:").size(11.5).color(theme::TEXT_MUTED),
        sort_chip("Title", SortOrder::Title, p.sort, &*p.on_sort),
        sort_chip("Artist", SortOrder::Artist, p.sort, &*p.on_sort),
        sort_chip("Duration", SortOrder::Duration, p.sort, &*p.on_sort),
        sort_chip("Format", SortOrder::Format, p.sort, &*p.on_sort),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let query = p.search.trim().to_ascii_lowercase();
    let mut list = column![].spacing(3);

    if p.tab == LibraryTab::Playlists {
        if p.playlists.is_empty() {
            list = list.push(
                container(
                    text("No playlists yet. Use Queue -> Save as Playlist to create one.")
                        .size(13)
                        .color(theme::TEXT_SECONDARY),
                )
                .padding(24),
            );
        } else {
            for pl in p.playlists {
                list = list.push(
                    container(
                        row![
                            text(&pl.name).size(14).color(theme::TEXT_PRIMARY),
                            Space::with_width(Length::Fill),
                            text(format!("{} tracks", pl.track_count))
                                .size(12)
                                .color(theme::TEXT_MUTED),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .padding([10, 14])
                    .style(move |_| theme::glass_card_style(10.0, p.glass_intensity)),
                );
            }
        }
    } else {
        for track in p.tracks {
            if p.tab == LibraryTab::Favorites && !track.favorite {
                continue;
            }
            if !query.is_empty() {
                let hay = format!(
                    "{} {} {} {}",
                    track.display_title(),
                    track.display_artist(),
                    track.display_album(),
                    track.codec
                )
                .to_ascii_lowercase();
                if !hay.contains(&query) {
                    continue;
                }
            }

            let is_current = p.current_track_id == Some(track.id);
            let tid = track.id;
            let row_btn = button(
                row![
                    column![
                        marquee::marquee_line(
                            track.display_title(),
                            46,
                            13.5,
                            if is_current {
                                Color::WHITE
                            } else {
                                theme::TEXT_PRIMARY
                            },
                            is_current,
                        ),
                        marquee::marquee_line(
                            &format!("{} • {}", track.display_artist(), track.display_album()),
                            56,
                            11.5,
                            theme::TEXT_SECONDARY,
                            false,
                        ),
                    ]
                    .spacing(1)
                    .width(Length::FillPortion(6)),
                    text(marquee::truncate_text(&track.spec_badge(), 22))
                        .size(11)
                        .color(theme::TEXT_MUTED)
                        .width(Length::FillPortion(2)),
                    text(theme::format_time(track.duration_secs))
                        .size(12)
                        .color(theme::TEXT_SECONDARY)
                        .width(56),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .width(Length::Fill)
            .padding([8, 12])
            .style(move |_theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(is_current, hovered)
            })
            .on_press((p.on_play_track)(tid));

            let fav_btn = button(icons::heart(
                14.0,
                if track.favorite {
                    theme::HEART_RED
                } else {
                    theme::TEXT_MUTED
                },
                track.favorite,
            ))
            .padding(7)
            .style(|_theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                theme::pill_button_style(false, hovered)
            })
            .on_press((p.on_toggle_fav)(tid));

            list = list.push(row![row_btn, fav_btn].spacing(6).align_y(Alignment::Center));
        }
    }

    // Generous right padding (24px) keeps Like buttons clear of the scrollbar,
    // and bottom padding (110px) prevents the final row from hiding behind the dock.
    let padded_list = container(list).padding(iced::Padding {
        top: 2.0,
        right: 24.0,
        bottom: 110.0,
        left: 0.0,
    });

    let body = container(
        column![
            header,
            sort_bar,
            scrollable(padded_list)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(theme::glass_scrollbar()))
                .style(theme::glass_scrollable_style),
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(iced::Padding {
        top: 12.0,
        right: 12.0,
        bottom: 0.0,
        left: 22.0,
    })
    .style(move |_| theme::glass_card_style(20.0, p.glass_intensity));

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([8, 22])
        .into()
}

fn sort_chip<'a, M: Clone + 'a>(
    label: &'a str,
    order: SortOrder,
    current: SortOrder,
    on_sort: &dyn Fn(SortOrder) -> M,
) -> Element<'a, M> {
    let active = order == current;
    button(text(label).size(11.0))
        .padding([4, 9])
        .style(move |_theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            theme::pill_button_style(active, hovered)
        })
        .on_press(on_sort(order))
        .into()
}
