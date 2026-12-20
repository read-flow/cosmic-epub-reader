// SPDX-License-Identifier: MIT

//! The landing page, shown while no book is open in the window.

use std::path::Path;

use cosmic::Element;
use cosmic::iced::Alignment;
use cosmic::iced::Length;
use cosmic::iced::alignment::Horizontal;
use cosmic::theme;
use cosmic::widget;

use crate::Message;
use crate::recent::OpenedAgo;
use crate::recent::RecentBook;
use crate::recent::location;
use crate::recent::opened_ago;

const ICON: &[u8] = include_bytes!("../resources/io.github.read_flow.CosmicEpubReader.svg");
const CONTENT_WIDTH: f32 = 640.0;
const RECENT_ROW_HEIGHT: f32 = 64.0;
const RECENT_MAX_HEIGHT: f32 = 320.0;

/// Introduces the reader, lists recent books and explains the first steps.
///
/// @feature: reading.landing_page
/// @feature: reading.recent_books
pub fn view<'a>(
    books: &'a [RecentBook],
    error: Option<&'a str>,
    opening: bool,
    now: u64,
    home: Option<&Path>,
) -> Element<'a, Message> {
    let spacing = theme::spacing();
    let mut content = widget::column::with_capacity(5)
        .spacing(spacing.space_l)
        .align_x(Alignment::Center)
        .width(Length::Fixed(CONTENT_WIDTH))
        .push(hero(opening));
    if let Some(error) = error {
        content = content.push(widget::warning(error).into_widget());
    }
    if !books.is_empty() {
        content = content.push(recent_section(books, now, home));
    }
    content = content.push(getting_started());
    widget::scrollable(
        widget::container(content)
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(spacing.space_l),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn hero<'a>(opening: bool) -> Element<'a, Message> {
    let spacing = theme::spacing();
    let open = if opening {
        widget::button::suggested(fl!("opening-book"))
    } else {
        widget::button::suggested(fl!("open-book")).on_press(Message::OpenFile)
    };
    widget::column::with_children(vec![
        widget::icon(widget::icon::from_svg_bytes(ICON))
            .size(96)
            .into(),
        widget::text::title1(fl!("app-title")).into(),
        widget::text::body(fl!("landing-tagline"))
            .width(Length::Fill)
            .align_x(Horizontal::Center)
            .into(),
        open.into(),
        widget::text::caption(fl!("landing-drop-hint")).into(),
    ])
    .spacing(spacing.space_s)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .into()
}

fn recent_section<'a>(
    books: &'a [RecentBook],
    now: u64,
    home: Option<&Path>,
) -> Element<'a, Message> {
    let spacing = theme::spacing();
    let rows = books
        .iter()
        .fold(widget::list::list_column(), |list, book| {
            list.add(recent_row(book, now, home))
        });
    #[allow(clippy::cast_precision_loss)]
    let list_height = (books.len() as f32 * RECENT_ROW_HEIGHT).min(RECENT_MAX_HEIGHT);
    widget::column::with_children(vec![
        widget::text::title3(fl!("recent-books")).into(),
        widget::scrollable(rows)
            .height(Length::Fixed(list_height))
            .into(),
    ])
    .spacing(spacing.space_xs)
    .width(Length::Fill)
    .into()
}

/// One recent book. Clicking opens it; a book whose file is gone is shown but cannot be opened.
fn recent_row<'a>(
    book: &'a RecentBook,
    now: u64,
    home: Option<&Path>,
) -> widget::list::ListButton<'a, Message> {
    let spacing = theme::spacing();
    let available = book.path.is_file();
    let status = if available {
        ago_text(opened_ago(book.opened_at, now))
    } else {
        fl!("recent-missing")
    };
    let details = widget::column::with_children(vec![
        widget::text::body(book.title.as_str()).into(),
        widget::text::caption(location(&book.path, home)).into(),
    ])
    .width(Length::Fill);
    let remove = widget::button::icon(widget::icon::from_name("window-close-symbolic").size(16))
        .tooltip(fl!("recent-remove"))
        .on_press(Message::RemoveRecent(book.path.clone()));
    let row = widget::row::with_children(vec![
        details.into(),
        widget::text::caption(status).into(),
        remove.into(),
    ])
    .spacing(spacing.space_s)
    .align_y(Alignment::Center);
    widget::list::button(row)
        .on_press_maybe(available.then(|| Message::OpenRecent(book.path.clone())))
}

fn ago_text(ago: OpenedAgo) -> String {
    match ago {
        OpenedAgo::Today => fl!("recent-today"),
        OpenedAgo::Yesterday => fl!("recent-yesterday"),
        OpenedAgo::Days(days) => fl!("recent-days-ago", days = days),
        OpenedAgo::Date { year, month, day } => {
            fl!(
                "recent-on-date",
                date = format!("{year:04}-{month:02}-{day:02}")
            )
        }
    }
}

fn getting_started<'a>() -> Element<'a, Message> {
    let spacing = theme::spacing();
    let steps = [
        (fl!("start-open-title"), fl!("start-open-body")),
        (fl!("start-read-title"), fl!("start-read-body")),
        (fl!("start-adjust-title"), fl!("start-adjust-body")),
        (fl!("start-contents-title"), fl!("start-contents-body")),
    ];
    let list = steps
        .into_iter()
        .fold(widget::list::list_column(), |list, (title, body)| {
            list.add(
                widget::column::with_children(vec![
                    widget::text::heading(title).into(),
                    widget::text::body(body).into(),
                ])
                .spacing(spacing.space_xxs),
            )
        });
    widget::column::with_children(vec![
        widget::text::title3(fl!("getting-started")).into(),
        list.into(),
    ])
    .spacing(spacing.space_xs)
    .width(Length::Fill)
    .into()
}
