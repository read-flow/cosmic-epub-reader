# Changelog

All notable changes to this repository are documented here. Format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-30

### Added

- View settings pane: choose the general and monospaced fonts used to render EPUB content, justify paragraphs, and adjust the page margin and text size. All view settings, including the page layout, are remembered across launches.

### Changed

- Pin the reader kit to `v0.3.0`. Inline monospaced text keeps its bold and italic styling.
- Pin the reader kit to `v0.4.0`. Tables size their columns to their content and honour HTML width hints; oversized tables shrink to fit the page.

## [0.2.0] - 2026-12-20

### Changed

- Pin the reader kit to `v0.1.4`.
- Update all dependencies to their latest versions, including libcosmic.
- The text size buttons in the header bar are icons. The page layout moved from the header bar to a View settings pane, opened from the header bar or the View menu.

### Added

- Landing page with a short introduction, a drop target and a first-steps guide, shown whenever no book is open.
- Recent books on the landing page, most recent first. Click one to reopen it. Books whose file is gone are marked and can be removed from the list.
- Drop an EPUB file on the window to open it.

## [0.1.2] - 2026-12-19

### Changed

- Pin the reader kit to `v0.1.3`. Take `cosmic-text` 0.19.0 from crates.io instead of the pop-os git tag. The source is identical.

## [0.1.1] - 2026-12-19

### Changed

- Carry read-flow's `fl!` macro placement fix. Pin the reader kit to `v0.1.1`.

## [0.1.0] - 2026-12-19

### Added

- `epub`, `cosmic-epub`, `cosmic-epub-reader` and `epub-fixtures`, split out of the Read Flow repository.

[Unreleased]: https://github.com/read-flow/cosmic-epub-reader/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/read-flow/cosmic-epub-reader/releases/tag/v0.3.0
[0.2.0]: https://github.com/read-flow/cosmic-epub-reader/releases/tag/v0.2.0
[0.1.2]: https://github.com/read-flow/cosmic-epub-reader/releases/tag/v0.1.2
[0.1.1]: https://github.com/read-flow/cosmic-epub-reader/releases/tag/v0.1.1
[0.1.0]: https://github.com/read-flow/cosmic-epub-reader/releases/tag/v0.1.0
