# Build the workspace
build *args:
    cargo build --workspace {{args}}

# Run the workspace tests
test *args:
    cargo nextest run --workspace {{args}}

# Format code (requires nightly)
fmt:
    cargo +nightly fmt

# Check formatting without changing files (requires nightly)
fmt-check:
    cargo +nightly fmt --check

# Run clippy on all targets
check *args:
    cargo clippy --workspace --all-targets {{args}}

# Builds the showcase EPUB and opens it in the standalone reader
showcase:
    cargo build -p epub-fixtures
    cargo run -p cosmic-epub-reader -- target/fixtures/showcase.epub
