# Changelog

## 0.1.0

Initial Git release of the single-font WOFF2 codec. Requires Rust 1.85 or newer.

- Encode TTF and OTF bytes with `encode` or `encode_with_options`. Choose Brotli quality 0 through 11.
- Reconstruct TTF and OTF bytes with `decode` or `decode_with_limits`. Set input, intermediate and output byte limits per operation.
- Transform TrueType outlines, glyph offsets and horizontal metrics. Preserve CFF, CFF2 and variable font tables.
- Stream table slices into the encoder and borrow unchanged tables during decoding.
- Support native targets and `wasm32-unknown-unknown`.

WOFF1 and collections are unsupported. A round trip can change the binary layout. See [format support](README.md#format-support) and [validation results](VALIDATION.md).
