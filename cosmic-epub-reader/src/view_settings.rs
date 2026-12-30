// SPDX-License-Identifier: MIT

//! The reader's view settings: what the book renders with, remembered
//! across launches.

use cosmic::cosmic_config::Config;
use cosmic::cosmic_config::ConfigGet;
use cosmic::cosmic_config::ConfigSet;
use cosmic::iced::font::Family;
use cosmic::iced::font::Font;
use cosmic_reader_layout::page_view::DualPageMode;
use cosmic_reader_layout::render::FontSettings;

use crate::fonts;

/// What a book is rendered with, remembered across launches.
///
/// @feature: reading.view_settings
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSettings {
    /// The family prose and regular spans are drawn in. `None` keeps the
    /// default: Serif.
    pub regular_font: Option<String>,
    /// The family code blocks and monospaced spans are drawn in. `None`
    /// keeps the system monospace.
    pub monospace_font: Option<String>,
    pub font_size: f32,
    pub spread: DualPageMode,
    pub justify: bool,
    pub margin: f32,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            regular_font: None,
            monospace_font: None,
            font_size: 16.0,
            spread: DualPageMode::Auto,
            justify: false,
            margin: 16.0,
        }
    }
}

const KEY: &str = "view_settings";

/// Stored form: general family, monospace family (empty string means the
/// default), font size in pixels, spread index, justification, margin in
/// pixels.
type ViewRecord = (String, String, u32, u32, bool, u32);

/// Position of a page layout in the layout menu: single, two pages, automatic.
pub fn spread_index(spread: DualPageMode) -> usize {
    match spread {
        DualPageMode::Off => 0,
        DualPageMode::On => 1,
        DualPageMode::Auto => 2,
    }
}

pub fn spread_from_index(index: usize) -> DualPageMode {
    match index {
        1 => DualPageMode::On,
        2 => DualPageMode::Auto,
        _ => DualPageMode::Off,
    }
}

/// The saved view settings. A missing key is the default.
pub fn load(config: &Config) -> ViewSettings {
    config
        .get::<ViewRecord>(KEY)
        .map(from_record)
        .unwrap_or_default()
}

pub fn save(config: &Config, settings: &ViewSettings) -> Result<(), cosmic::cosmic_config::Error> {
    config.set(KEY, to_record(settings))
}

fn from_record(
    (regular, monospace, font_size, spread, justify, margin): ViewRecord,
) -> ViewSettings {
    ViewSettings {
        regular_font: (!regular.is_empty()).then_some(regular),
        monospace_font: (!monospace.is_empty()).then_some(monospace),
        font_size: (font_size as f32).clamp(12.0, 24.0),
        spread: spread_from_index(spread as usize),
        justify,
        margin: (margin as f32).clamp(0.0, 128.0),
    }
}

fn to_record(settings: &ViewSettings) -> ViewRecord {
    (
        settings.regular_font.clone().unwrap_or_default(),
        settings.monospace_font.clone().unwrap_or_default(),
        settings.font_size.round() as u32,
        spread_index(settings.spread) as u32,
        settings.justify,
        settings.margin.round() as u32,
    )
}

impl ViewSettings {
    /// The kit fonts for these settings, resolved against the families the
    /// font pickers offer. A selection that is no longer installed falls
    /// back to its default.
    pub fn font_settings(
        &self,
        regular_options: &[&'static str],
        monospace_options: &[&'static str],
    ) -> FontSettings {
        FontSettings {
            regular: self
                .regular_font
                .as_deref()
                .and_then(|name| fonts::find_family(regular_options, name))
                .map(Font::with_name)
                .unwrap_or(Font {
                    family: Family::Serif,
                    ..Font::default()
                }),
            mono: self
                .monospace_font
                .as_deref()
                .and_then(|name| fonts::find_family(monospace_options, name))
                .map(Font::with_name)
                .unwrap_or_else(cosmic::font::mono),
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::single(DualPageMode::Off, 0)]
    #[case::two_pages(DualPageMode::On, 1)]
    #[case::automatic(DualPageMode::Auto, 2)]
    fn page_layout_menu_positions_round_trip(#[case] spread: DualPageMode, #[case] index: usize) {
        assert_eq!(spread_index(spread), index);
        assert_eq!(spread_from_index(index), spread);
    }

    #[test]
    fn a_corrupted_spread_index_falls_back_to_single() {
        assert_eq!(spread_from_index(7), DualPageMode::Off);
    }

    #[test]
    fn view_settings_default_when_nothing_is_saved() {
        let state = tempfile::tempdir().expect("temporary reading state");
        let config = Config::with_custom_path(
            "io.github.read_flow.CosmicEpubReader",
            1,
            state.path().into(),
        )
        .expect("isolated test configuration");
        assert_eq!(load(&config), ViewSettings::default());
    }

    #[test]
    fn view_settings_survive_a_restart() {
        let state = tempfile::tempdir().expect("temporary reading state");
        let config = Config::with_custom_path(
            "io.github.read_flow.CosmicEpubReader",
            1,
            state.path().into(),
        )
        .expect("isolated test configuration");
        let chosen = ViewSettings {
            regular_font: Some("Menlo".into()),
            monospace_font: Some("DejaVu Sans Mono".into()),
            font_size: 20.0,
            spread: DualPageMode::On,
            justify: true,
            margin: 40.0,
        };
        save(&config, &chosen).expect("save view settings");
        assert_eq!(load(&config), chosen);

        let cleared = ViewSettings {
            regular_font: None,
            ..chosen
        };
        save(&config, &cleared).expect("clear general font");
        assert_eq!(load(&config), cleared);
    }

    #[test]
    fn out_of_range_saved_values_are_clamped() {
        let settings = from_record(("".into(), "".into(), 99, 1, true, 500));
        assert_eq!(settings.regular_font, None);
        assert_eq!(settings.monospace_font, None);
        assert_eq!(settings.font_size, 24.0);
        assert_eq!(settings.spread, DualPageMode::On);
        assert!(settings.justify);
        assert_eq!(settings.margin, 128.0);
    }

    #[test]
    fn font_settings_default_to_serif_prose_and_system_monospace() {
        let settings = ViewSettings::default();
        assert_eq!(
            settings.font_settings(&["Menlo"], &["DejaVu Sans Mono"]),
            FontSettings {
                regular: Font {
                    family: Family::Serif,
                    ..Font::default()
                },
                mono: cosmic::font::mono(),
            }
        );
    }

    #[test]
    fn chosen_families_become_name_fonts() {
        let settings = ViewSettings {
            regular_font: Some("Menlo".into()),
            monospace_font: Some("DejaVu Sans Mono".into()),
            ..ViewSettings::default()
        };
        assert_eq!(
            settings.font_settings(&["Menlo"], &["DejaVu Sans Mono"]),
            FontSettings {
                regular: Font::with_name("Menlo"),
                mono: Font::with_name("DejaVu Sans Mono"),
            }
        );
    }

    #[test]
    fn a_font_that_is_no_longer_installed_falls_back_to_the_default() {
        let settings = ViewSettings {
            regular_font: Some("Removed Font".into()),
            monospace_font: Some("Removed Mono".into()),
            ..ViewSettings::default()
        };
        let fonts = settings.font_settings(&["Menlo"], &["DejaVu Sans Mono"]);
        assert_eq!(fonts.regular.family, Family::Serif);
        assert_eq!(fonts.mono, cosmic::font::mono());
    }
}
