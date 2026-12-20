// SPDX-License-Identifier: MIT

//! Recently opened books, remembered across launches.

use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use cosmic::cosmic_config::Config;
use cosmic::cosmic_config::ConfigGet;
use cosmic::cosmic_config::ConfigSet;

/// Most books kept in the list.
pub const MAX_RECENT: usize = 20;

const KEY: &str = "recent_books";
const DAY: u64 = 86_400;

/// A book opened recently.
///
/// @feature: reading.recent_books
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentBook {
    pub path: PathBuf,
    pub title: String,
    /// Seconds since the Unix epoch.
    pub opened_at: u64,
}

/// Stored form of a [`RecentBook`]: path, title and opening time.
type RecentRecord = (String, String, u64);

/// Moves `book` to the front, dropping an earlier entry for the same path.
#[must_use]
pub fn record(books: &[RecentBook], book: RecentBook) -> Vec<RecentBook> {
    std::iter::once(book.clone())
        .chain(
            books
                .iter()
                .filter(|existing| existing.path != book.path)
                .cloned(),
        )
        .take(MAX_RECENT)
        .collect()
}

#[must_use]
pub fn remove(books: &[RecentBook], path: &Path) -> Vec<RecentBook> {
    books
        .iter()
        .filter(|book| book.path != path)
        .cloned()
        .collect()
}

/// The list as stored in the state configuration. A missing key is an empty list.
pub fn load(config: &Config) -> Vec<RecentBook> {
    config
        .get::<Vec<RecentRecord>>(KEY)
        .map(from_records)
        .unwrap_or_default()
}

pub fn save(config: &Config, books: &[RecentBook]) -> Result<(), cosmic::cosmic_config::Error> {
    config.set(KEY, to_records(books))
}

fn to_records(books: &[RecentBook]) -> Vec<RecentRecord> {
    books
        .iter()
        .map(|book| {
            (
                book.path.to_string_lossy().into_owned(),
                book.title.clone(),
                book.opened_at,
            )
        })
        .collect()
}

fn from_records(records: Vec<RecentRecord>) -> Vec<RecentBook> {
    records
        .into_iter()
        .take(MAX_RECENT)
        .map(|(path, title, opened_at)| RecentBook {
            path: PathBuf::from(path),
            title,
            opened_at,
        })
        .collect()
}

#[must_use]
pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// When a book was opened, relative to now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenedAgo {
    Today,
    Yesterday,
    Days(u64),
    Date { year: i64, month: u32, day: u32 },
}

/// Buckets an opening time: today, yesterday, a few days ago, or a calendar date.
#[must_use]
pub fn opened_ago(opened_at: u64, now: u64) -> OpenedAgo {
    let days = (now / DAY).saturating_sub(opened_at / DAY);
    match days {
        0 => OpenedAgo::Today,
        1 => OpenedAgo::Yesterday,
        2..=6 => OpenedAgo::Days(days),
        _ => {
            let (year, month, day) = civil_from_days(i64::try_from(opened_at / DAY).unwrap_or(0));
            OpenedAgo::Date { year, month, day }
        }
    }
}

/// Calendar date (year, month, day) of a day count since 1970-01-01.
///
/// Howard Hinnant's `civil_from_days`, proleptic Gregorian calendar.
#[must_use]
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

/// Folder of `path`, with the home folder written as `~`.
#[must_use]
pub fn location(path: &Path, home: Option<&Path>) -> String {
    let folder = path.parent().unwrap_or(path);
    match home.and_then(|home| folder.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => String::from("~"),
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use cosmic::Application;
    use rstest::rstest;

    use super::*;

    fn book(path: &str, opened_at: u64) -> RecentBook {
        RecentBook {
            path: PathBuf::from(path),
            title: format!("Title of {path}"),
            opened_at,
        }
    }

    #[test]
    fn recording_moves_a_known_book_to_the_front_once() {
        let books = vec![book("a.epub", 1), book("b.epub", 2)];

        let updated = record(&books, book("b.epub", 3));

        assert_eq!(updated, vec![book("b.epub", 3), book("a.epub", 1)]);
    }

    #[test]
    fn recording_keeps_only_the_most_recent_books() {
        let books: Vec<_> = (0..MAX_RECENT)
            .map(|index| book(&format!("{index}.epub"), index as u64))
            .collect();

        let updated = record(&books, book("new.epub", 100));

        assert_eq!(updated.len(), MAX_RECENT);
        assert_eq!(updated[0], book("new.epub", 100));
        assert!(!updated.contains(&book(&format!("{}.epub", MAX_RECENT - 1), 0)));
    }

    #[test]
    fn removing_drops_only_the_given_path() {
        let books = vec![book("a.epub", 1), book("b.epub", 2)];

        let updated = remove(&books, Path::new("a.epub"));

        assert_eq!(updated, vec![book("b.epub", 2)]);
    }

    #[rstest]
    #[case::epoch(0, 1970, 1, 1)]
    #[case::march_first_1970(59, 1970, 3, 1)]
    #[case::first_day_2026(20_454, 2026, 1, 1)]
    #[case::twentieth_december_2026(20_807, 2026, 12, 20)]
    fn civil_dates_follow_the_calendar(
        #[case] days: i64,
        #[case] year: i64,
        #[case] month: u32,
        #[case] day: u32,
    ) {
        assert_eq!(civil_from_days(days), (year, month, day));
    }

    #[rstest]
    #[case::same_moment(1_000_000, 1_000_000, OpenedAgo::Today)]
    #[case::earlier_today(864_000, 890_000, OpenedAgo::Today)]
    #[case::yesterday(0, DAY + 5, OpenedAgo::Yesterday)]
    #[case::three_days_ago(0, 3 * DAY + 5, OpenedAgo::Days(3))]
    #[case::opened_in_the_future(10 * DAY, DAY, OpenedAgo::Today)]
    #[case::a_week_ago(0, 7 * DAY, OpenedAgo::Date { year: 1970, month: 1, day: 1 })]
    fn opening_time_is_bucketed_relative_to_now(
        #[case] opened_at: u64,
        #[case] now: u64,
        #[case] expected: OpenedAgo,
    ) {
        assert_eq!(opened_ago(opened_at, now), expected);
    }

    #[rstest]
    #[case::home_folder("/home/me/a.epub", Some("/home/me"), "~")]
    #[case::sub_folder("/home/me/Books/a.epub", Some("/home/me"), "~/Books")]
    #[case::outside_home("/srv/books/a.epub", Some("/home/me"), "/srv/books")]
    #[case::no_home("/home/me/a.epub", None, "/home/me")]
    fn location_shortens_the_home_folder(
        #[case] path: &str,
        #[case] home: Option<&str>,
        #[case] expected: &str,
    ) {
        assert_eq!(location(Path::new(path), home.map(Path::new)), expected);
    }

    #[test]
    fn saved_books_load_back_in_order() {
        let state = tempfile::tempdir().expect("temporary state");
        let config = Config::with_custom_path(crate::App::APP_ID, 1, state.path().into())
            .expect("isolated test configuration");
        let books = vec![book("b.epub", 2), book("a.epub", 1)];

        save(&config, &books).expect("save recent books");

        assert_eq!(load(&config), books);
    }

    #[test]
    fn missing_list_loads_as_empty() {
        let state = tempfile::tempdir().expect("temporary state");
        let config = Config::with_custom_path(crate::App::APP_ID, 1, state.path().into())
            .expect("isolated test configuration");

        assert_eq!(load(&config), Vec::new());
    }
}
