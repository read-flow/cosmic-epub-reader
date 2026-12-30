// SPDX-License-Identifier: MIT

//! System font families for the EPUB font selectors.

use std::process::Command;
use std::sync::LazyLock;

/// Family names in `fc-list` output: one or more per line, comma-separated.
/// Hidden families (leading `.`) are dropped; duplicates are removed.
fn parse_families(output: &str) -> Vec<String> {
    let mut families: Vec<String> = output
        .lines()
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|family| !family.is_empty() && !family.starts_with('.'))
        .map(str::to_string)
        .collect();
    families.sort();
    families.dedup();
    families
}

fn parse_system_profiler(output: &str) -> Vec<String> {
    let mut families: Vec<String> = output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Family: "))
        .map(str::trim)
        .filter(|family| !family.is_empty() && !family.starts_with('.'))
        .map(str::to_string)
        .collect();
    families.sort();
    families.dedup();
    families
}

const MONOSPACE_HINTS: &[&str] = &[
    "mono",
    "code",
    "courier",
    "menlo",
    "monaco",
    "consolas",
    "inconsolata",
    "hack",
    "fixed",
    "typewriter",
];

/// Whether a family name suggests a monospaced font. Only used when
/// `fc-list` is unavailable and spacing cannot be queried.
fn looks_monospace(name: &str) -> bool {
    let lower = name.to_lowercase();
    MONOSPACE_HINTS.iter().any(|hint| lower.contains(hint))
}

fn monospace_fallback(families: &[String]) -> Vec<String> {
    families
        .iter()
        .filter(|family| looks_monospace(family))
        .cloned()
        .collect()
}

/// Runs `fc-list` with `args` and returns its stdout when it succeeds.
fn fc_list(args: &[&str]) -> Option<String> {
    let output = Command::new("fc-list").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn fc_list_all() -> Option<Vec<String>> {
    fc_list(&[":", "family"]).map(|output| parse_families(&output))
}

fn fc_list_monospace() -> Option<Vec<String>> {
    fc_list(&[":spacing=mono", "family"]).map(|output| parse_families(&output))
}

#[cfg(target_os = "macos")]
fn system_profiler_families() -> Vec<String> {
    match Command::new("system_profiler")
        .arg("SPFontsDataType")
        .output()
    {
        Ok(output) => parse_system_profiler(&String::from_utf8_lossy(&output.stdout)),
        Err(error) => {
            tracing::warn!("system_profiler failed to list fonts: {error}");
            Vec::new()
        }
    }
}

fn load_all() -> Vec<String> {
    if let Some(families) = fc_list_all() {
        return families;
    }
    #[cfg(target_os = "macos")]
    {
        tracing::debug!("fc-list not found, falling back to system_profiler");
        return system_profiler_families();
    }
    #[allow(unreachable_code)]
    {
        tracing::warn!("could not list font families: fc-list is unavailable");
        Vec::new()
    }
}

fn load_monospace() -> Vec<String> {
    if let Some(families) = fc_list_monospace() {
        return families;
    }
    tracing::debug!("fc-list spacing query unavailable, matching monospace names instead");
    monospace_fallback(ALL.as_slice())
}

static ALL: LazyLock<Vec<String>> = LazyLock::new(load_all);
static MONOSPACE: LazyLock<Vec<String>> = LazyLock::new(load_monospace);

/// Every font family installed on the system, sorted.
///
/// @feature: reading.view_settings
pub fn all_families() -> Vec<&'static str> {
    ALL.iter().map(String::as_str).collect()
}

/// Every monospaced font family installed on the system, sorted.
pub fn monospace_families() -> Vec<&'static str> {
    MONOSPACE.iter().map(String::as_str).collect()
}

/// Warms the family caches off the UI thread. Listing families shells out,
/// which can take seconds on macOS. `App::init` still waits for the caches
/// before the first window; this only lets the enumeration overlap process
/// startup. Loading the lists in the background when the settings pane
/// opens for the first time would remove the wait entirely.
pub fn preload() {
    std::thread::spawn(|| {
        let _ = all_families();
        let _ = monospace_families();
    });
}

/// The entry of `options` that equals `name`.
pub fn find_family<'a>(options: &[&'a str], name: &str) -> Option<&'a str> {
    options.iter().copied().find(|option| *option == name)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn fc_list_output_is_split_trimmed_sorted_and_deduplicated() {
        let output = "FiraCode Nerd Font,FiraCode Nerd Font Mono\n.Apple Color Emoji\n\nFira Sans , Fira Sans Eight\nFiraCode Nerd Font\n";
        assert_eq!(
            parse_families(output),
            vec![
                "Fira Sans",
                "Fira Sans Eight",
                "FiraCode Nerd Font",
                "FiraCode Nerd Font Mono",
            ]
        );
    }

    #[test]
    fn system_profiler_output_keeps_real_families_once() {
        let output = "    Family: Menlo\n    Full Name: Menlo-Regular\n    Family: Menlo\n    Family: .Hidden\n";
        assert_eq!(parse_system_profiler(output), vec!["Menlo"]);
    }

    #[rstest]
    #[case::family_with_mono("DejaVu Sans Mono", true)]
    #[case::code_font("Source Code Pro", true)]
    #[case::courier("Courier New", true)]
    #[case::macos_mono("Menlo", true)]
    #[case::sf_mono("SF Mono", true)]
    #[case::serif("Times New Roman", false)]
    #[case::sans("Inter", false)]
    fn monospace_heuristic_matches_common_monospace_names(
        #[case] name: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(looks_monospace(name), expected);
    }

    #[test]
    fn fallback_monospace_list_keeps_only_monospace_names() {
        let families = vec![
            "Courier New".to_string(),
            "Inter".to_string(),
            "DejaVu Sans Mono".to_string(),
        ];
        assert_eq!(
            monospace_fallback(&families),
            vec!["Courier New".to_string(), "DejaVu Sans Mono".to_string()]
        );
    }

    #[rstest]
    #[case::present("Menlo", Some("Menlo"))]
    #[case::missing("Uninstalled", None)]
    fn find_family_returns_the_option_equal_to_the_name(
        #[case] name: &str,
        #[case] expected: Option<&str>,
    ) {
        let options = ["Menlo", "DejaVu Sans Mono"];
        assert_eq!(find_family(&options, name), expected);
    }
}
