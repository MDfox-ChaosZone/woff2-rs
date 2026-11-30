# Release validation

The release corpus is specified by immutable upstream Git revisions in `qa/corpus.py` and SHA-256 digests in `qa/SHA256SUMS`. Abel, Source Code Pro, Recursive, Source Serif 4 and Noto Sans CJK use the SIL Open Font License. The two small fixtures and their license notices are in `tests/fixtures`. The Google-compressed Abel fixture uses the same license.

## Reproduce

1. Run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo build --locked --release --example convert`.
2. Install the Python dependencies in `qa/requirements.txt`. Run `python qa/corpus.py` and `python qa/conformance.py`. The latter builds the W3C authoring-tool, decoder and user-agent suites from pinned generators and records each expectation under `target/conformance/report.json`.
3. Build the original Font Converter CLI with Google WOFF2 at `7b67e12355fe7da148db5c19d4261f0a498a9537` and Brotli at `db24a98aed38a16de78cc05ca15cdd8dc2a0d92d`. Use `cargo build --locked --release -p font-converter-cli` in the application checkout with those submodules initialized.
4. Run `python qa/benchmark.py PATH_TO_GOOGLE_CLI`. It encodes five fonts at quality 11, decodes identical compressed inputs, warms up each implementation and alternates their measured runs. Durations include process startup and file I/O. Peak working set on Windows is collected per child process; other systems sample RSS. The sum of Rust output sizes must be at most 103% of the reference sum.
5. Run `python qa/cross.py PATH_TO_GOOGLE_CLI` to test both cross-implementation directions. The independent checks cover character maps, metrics, outlines, instructions, passthrough tables and sampled variable-font axis positions.

