# cosmic-epub-reader

The EPUB reader library and standalone COSMIC desktop reader: container parsing, chapter
loading, the paginated reader widget, and the reader application. MIT licensed.

| Crate | What it is |
|---|---|
| [`epub`](epub/) | EPUB3 container parsing: container, package document, navigation, locator and resource resolution. No HTML parsing or layout. |
| [`cosmic-epub`](cosmic-epub/) | EPUB chapter loading and the EPUB reader widget. |
| [`cosmic-epub-reader`](cosmic-epub-reader/) | The standalone reader application: one window per book. |
| [`epub-fixtures`](epub-fixtures/) | The showcase EPUB, built from `epub-fixtures/showcase/`. Test-only. |

HTML parsing, pagination and the shared widgets come from
[`cosmic-reader-kit`](https://github.com/read-flow/cosmic-reader-kit).

## Development

```bash
just build        # cargo build --workspace
just test         # cargo nextest run --workspace
just fmt-check    # cargo +nightly fmt --check
just check        # cargo clippy --workspace --all-targets
just showcase     # build the showcase EPUB and open it in the standalone reader
```

## Install

See [cosmic-epub-reader/README.md](cosmic-epub-reader/README.md).

## License

MIT. See [LICENSE-MIT](LICENSE-MIT).
