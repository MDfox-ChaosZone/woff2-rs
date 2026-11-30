# woff2-rs

A pure Rust WOFF2 encoder and decoder for individual OpenType fonts. The library accepts font bytes, uses the Rust brotli crate, and builds for native Rust and wasm32-unknown-unknown.

```rust
fn round_trip(ttf: &[u8]) -> Result<Vec<u8>, woff2_rs::Error> {
    let compressed = woff2_rs::encode(ttf)?;
    woff2_rs::decode(&compressed)
}
```

Use `encode_with_options` to set Brotli quality (default 11), and `decode_with_limits` for custom limits. Default ceilings are 256 MiB input, 256 MiB intermediate table stream, 128 MiB decoded font, and 512 MiB encoded font. These are byte-stream limits, not process RSS budgets. Collections and WOFF1 are outside the single-font API. Extended metadata and private blocks are not part of the returned sfnt.

Development candidate for 0.1.0. See [validation](VALIDATION.md) for the tested corpus, interoperation and performance.

