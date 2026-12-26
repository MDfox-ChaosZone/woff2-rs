# woff2-rs

[![CI](https://github.com/MDfox-ChaosZone/woff2-rs/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/MDfox-ChaosZone/woff2-rs/actions/workflows/check.yml)
[![crates.io](https://img.shields.io/crates/v/woff2-rs.svg)](https://crates.io/crates/woff2-rs)
[![docs.rs](https://docs.rs/woff2-rs/badge.svg)](https://docs.rs/woff2-rs/)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-93450a)](https://www.rust-lang.org/)
[![Code license: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

Compress a single TrueType or OpenType font into WOFF2 and decode WOFF2 back to TTF or OTF. The library operates on byte slices, uses the Rust `brotli` crate, and builds for native Rust and `wasm32-unknown-unknown`. It needs no C++ codec or system font installation.

## Installation

Requires Rust 1.85 or newer. To install from [crates.io](https://crates.io/crates/woff2-rs), run this in your Rust project.

```sh
cargo add woff2-rs
```

You can also add the dependency directly to `Cargo.toml`.

```toml
[dependencies]
woff2-rs = "0.1"
```

Import the crate in Rust as `woff2_rs`. For a local checkout, use `cargo add --path /path/to/woff2-rs`.

## Quick start

```rust
use woff2_rs::{decode, encode};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = std::fs::read("font.ttf")?;
    let compressed = encode(&original)?;
    std::fs::write("font.woff2", &compressed)?;

    let restored = decode(&compressed)?;
    std::fs::write("restored.ttf", restored)?;
    Ok(())
}
```

To try the bundled example from this repository, use separate input and output paths. The example recognizes WOFF2 by its signature and overwrites the destination on success.

```sh
cargo run --release --locked --example convert -- tests/fixtures/Abel-Regular.ttf target/Abel.woff2
cargo run --release --locked --example convert -- target/Abel.woff2 target/Abel.ttf
```

## Quality and limits

`encode` uses Brotli quality 11. For faster iteration, choose a lower quality from 0 through 11. Use `decode_with_limits` when the caller has a smaller output budget.

```rust
use woff2_rs::{EncodeOptions, Error, Limits, decode_with_limits, encode_with_options};

fn round_trip(font: &[u8]) -> Result<Vec<u8>, Error> {
    let limits = Limits { decoded: 32 * 1024 * 1024, ..Limits::default() };
    let options = EncodeOptions { quality: 5, limits };
    let compressed = encode_with_options(font, &options)?;
    decode_with_limits(&compressed, &limits)
}
```

| Limit | Default | Applies to |
| --- | ---: | --- |
| `input` | 256 MiB | Source bytes in both directions |
| `intermediate` | 256 MiB | Uncompressed WOFF2 table stream in both directions |
| `encoded` | 512 MiB | WOFF2 output including header and padding |
| `decoded` | 128 MiB | Reconstructed sfnt including directory and padding |

These inclusive limits apply to byte streams. Budget additional memory for the caller's buffers, Brotli, and glyph reconstruction. Conversion only checks the font structures that the codec processes.

## Format support

| Input | Behavior |
| --- | --- |
| TrueType (`.ttf`) | Encodes `glyf`, `loca` and horizontal metrics with WOFF2 transforms where applicable |
| OpenType (`.otf`) | Preserves CFF and CFF2 outlines |
| Variable fonts | Preserves variation tables |
| Single-font WOFF2 | Reconstructs the original sfnt flavor |
| WOFF1, TTC and OTC collections | Unsupported |

A round trip can change table order, glyph representation, checksums and padding. Encoding removes `DSIG`. Decoding omits WOFF2 extended metadata and private data. The library does not subset fonts or convert between outline formats.

## Compatibility

Within 0.1.x, the four public functions, the public fields of `Limits` and `EncodeOptions`, and construction via struct literals remain compatible. New configuration that would break existing literals requires a new type or a breaking release. Match `Error` with a wildcard arm because the enum is non-exhaustive. Diagnostic text and compressed bytes can change between releases.

Read the [API reference on docs.rs](https://docs.rs/woff2-rs/) or run `cargo doc --no-deps --open` locally. See the [changelog](CHANGELOG.md) for release notes.

## Validation

At quality 11, the five-font corpus produced 12,657,052 bytes with this crate and 12,656,428 bytes with the Google reference encoder. The [validation report](VALIDATION.md) covers per-font measurements, W3C cases, browser loading and cross-decoding. These measurements depend on the fonts and machine.

## Licenses

The Rust code and the generated `short-loca-max.woff2` test fixture use the [MIT license](LICENSE). The original Font Converter contributors notice is retained.

The following test fonts are distributed under the SIL Open Font License 1.1. Their copyright and reserved name notices are included in the package.

| Files in `tests/fixtures/` | Copyright | Reserved font name | License |
| --- | --- | --- | --- |
| `Abel-Regular.ttf`, `Abel.google.woff2` | 2011 Matthew Desmond | Abel | [Abel OFL](tests/fixtures/Abel-OFL.txt) |
| `SourceCodePro-Regular.otf` | 2023 Adobe | Source | [Source Code Pro OFL](tests/fixtures/SourceCodePro-LICENSE.txt) |
