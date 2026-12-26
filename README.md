# woff2-rs

A pure Rust WOFF2 encoder and decoder for individual OpenType fonts. The library accepts font bytes, uses the Rust brotli crate, and builds for native Rust and wasm32-unknown-unknown.

Requires Rust 1.85 or newer. To use the current checkout from another Rust project, run `cargo add --path /path/to/woff2-rs`. To install the published Git snapshot instead, use

```sh
cargo add --git https://github.com/MDfox-ChaosZone/woff2-rs --rev fa721ec7ceb2705c9edd992b641e154299ce4228 woff2-rs
```

```rust
fn round_trip(ttf: &[u8]) -> Result<Vec<u8>, woff2_rs::Error> {
    let compressed = woff2_rs::encode(ttf)?;
    woff2_rs::decode(&compressed)
}
```

To convert a file from this checkout, run the example with an input and a separate output path. The example detects WOFF2 by its signature and overwrites the destination on success.

```sh
cargo run --release --locked --example convert -- tests/fixtures/Abel-Regular.ttf target/Abel.woff2
cargo run --release --locked --example convert -- target/Abel.woff2 target/Abel.ttf
```

Use `encode_with_options` to set Brotli quality (default 11), and `decode_with_limits` for custom limits. The encoder streams table slices directly into Brotli. The decoder borrows unchanged tables from the inflated stream until it writes the output. Default ceilings are 256 MiB input, 256 MiB intermediate table stream, 128 MiB decoded font, and 512 MiB encoded font. These are byte-stream limits, not process RSS budgets. Collections and WOFF1 are outside the single-font API. Extended metadata and private blocks are not part of the returned sfnt.

The codec implements the WOFF2 container, TrueType glyph and location transformations, and horizontal metric transformations. CFF/CFF2 outlines and variable font tables pass through the container. Decoding regenerates sfnt checksums and can change table layout.

Development candidate for 0.1.0. The five-font test corpus produced 12,657,052 bytes with Rust and 12,656,428 bytes with Google. See [validation](VALIDATION.md) for the individual fonts, browser checks, conformance, speed and memory measurements.

