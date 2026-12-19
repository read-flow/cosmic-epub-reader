# AGENTS.md

## Build commands

```bash
cargo build --workspace
cargo nextest run --workspace
cargo nextest run -p epub container                     # one crate, name filter
cargo +nightly fmt                                      # required before committing
cargo clippy --workspace --all-targets
just showcase                                           # build the showcase EPUB and open it
```

## Layout

- **`epub`** (MIT) — EPUB3 container: container, package document, navigation, locator and resource resolution. No HTML parsing or layout.
- **`cosmic-epub`** (MIT) — EPUB chapter loading (`load_epub_chapters`, `EpubChapter`) and the EPUB reader widget (`reader`). Uses `cosmic-reader-layout` from the kit for HTML parsing and pagination.
- **`cosmic-epub-reader`** (MIT) — the standalone reader application, one window per book. Uses `cosmic-reader-widgets` from the kit for the contents sidebar. Ships `i18n/` (en, fr, nl) and `resources/`, and `install-local.sh`.
- **`epub-fixtures`** (MIT, test-only) — `showcase/` is the unzipped source of the showcase EPUB: one book with every EPUB feature the readers support, each chapter describing what it should look like. `build.rs` zips it into `OUT_DIR` and `target/fixtures/showcase.epub`.
- **`cosmic-reader-layout`** and **`cosmic-reader-widgets`** are not in this repository. They come from [`cosmic-reader-kit`](https://github.com/read-flow/cosmic-reader-kit), pinned by tag in root `Cargo.toml` `[workspace.dependencies]`. To change them: change and release them in that repository, then bump the pin here.

The Read Flow desktop application embeds these crates. Its own EPUB viewer page and its BDD scenarios stay in the Read Flow repository.

## Feature catalogue

`FEATURES.toml` lists the standalone reader's feature. Implementations carry `/// @feature: <id>` annotations. The consistency check and the BDD scenarios are not set up in this repository yet.

## Scope

- **Licence**: MIT. Every dependency must be permissively licensed. Check with `cargo tree -i <crate>` and `cargo deny check licenses` before adding one.
- **Docs reflect current state only**: committed docs describe the repository as it is now. No version numbers, dates, "as of", "recently added", or migration narratives in docs. Put that history in commit messages.

## Style

- **Style: functional**: pure functions and transformation pipelines; keep I/O at the edges. Every non-trivial pure function gets a unit test.
- **Rust formatting**: nightly rustfmt, vertical imports, one per line, grouped std/external/crate (`group_imports = "StdExternalCrate"`).
- **Testing**: `rstest` (parameterized), `assert4rs`. Inline `#[cfg(test)]` modules, co-located with the code they cover.
- **TDD**: write tests before or alongside the implementation. New behaviour = new test first. Bug fix = failing regression test first, then the fix.

## Commits and changelog

- **Commit messages**: Conventional Commits (`feat(scope):`, `fix(scope):`, `refactor(scope):`, `docs(scope):`), concise, no co-author line.
- **Before committing**: run `cargo +nightly fmt`. Never commit unformatted code.
- **CHANGELOG.md**: user-facing change (new feature, behavior change, bug fix) = entry under `[Unreleased]` (`Added`/`Changed`/`Fixed`) in the same commit.
