# woff2-rs

A pure Rust WOFF2 encoder and decoder for individual OpenType fonts. The library accepts font bytes, uses the Rust brotli crate, and builds for native Rust and wasm32-unknown-unknown.

Try the release candidate from GitHub:

```sh
cargo add --git https://github.com/MDfox-ChaosZone/woff2-rs --rev 67b97c0aa5cfd31b503104c810e5cc5235dcd6b9 woff2-rs
```

```rust
fn round_trip(ttf: &[u8]) -> Result<Vec<u8>, woff2_rs::Error> {
    let compressed = woff2_rs::encode(ttf)?;
    woff2_rs::decode(&compressed)
}
```

Use `encode_with_options` to set Brotli quality (default 11), and `decode_with_limits` for custom limits. Default ceilings are 256 MiB input, 256 MiB intermediate table stream, 128 MiB decoded font, and 512 MiB encoded font. These are byte-stream limits, not process RSS budgets. Collections and WOFF1 are outside the single-font API. Extended metadata and private blocks are not part of the returned sfnt.

The codec implements the WOFF2 container, TrueType glyph and location transformations, and horizontal metric transformations. CFF/CFF2 outlines and variable font tables pass through the container. Decoding regenerates sfnt checksums and can change table layout.

Development candidate for 0.1.0. The five-font test corpus produced 12,657,052 bytes with Rust and 12,656,428 bytes with Google. See [validation](VALIDATION.md) for the individual fonts, browser checks, conformance, speed and memory measurements.

