//! Single-font WOFF2 compression and decompression.
#![forbid(unsafe_code)]
mod binary;
mod container;
mod glyph;
mod metrics;
mod sfnt;

use std::fmt;

/// Per-operation size limits, in bytes.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub input: usize,
    pub decoded: usize,
    pub encoded: usize,
    pub intermediate: usize,
}

impl Default for Limits {
    fn default() -> Self {
        const MIB: usize = 1 << 20;
        Self {
            input: 256 * MIB,
            decoded: 128 * MIB,
            encoded: 512 * MIB,
            intermediate: 256 * MIB,
        }
    }
}

/// Brotli quality (0 through 11) and conversion limits.
#[derive(Debug, Clone, Copy)]
pub struct EncodeOptions {
    pub quality: u8,
    pub limits: Limits,
}
impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            quality: 11,
            limits: Limits::default(),
        }
    }
}

/// Stable categories suitable for mapping into application diagnostics.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    UnsupportedFormat,
    InvalidData,
    LimitExceeded,
    InvalidOptions,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedFormat => "unsupported font format",
            Self::InvalidData => "invalid font data",
            Self::LimitExceeded => "font exceeds resource limit",
            Self::InvalidOptions => "invalid encoding options",
        })
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

/// Compress one sfnt font with the default limits and quality.
pub fn encode(font: &[u8]) -> Result<Vec<u8>> {
    encode_with_options(font, &Default::default())
}
/// Compress one sfnt font using the supplied settings.
pub fn encode_with_options(font: &[u8], options: &EncodeOptions) -> Result<Vec<u8>> {
    binary::limit(font.len(), options.limits.input)?;
    if options.quality > 11 {
        return Err(Error::InvalidOptions);
    }
    container::encode(font, options)
}
/// Restore one sfnt font with the default limits.
pub fn decode(woff: &[u8]) -> Result<Vec<u8>> {
    decode_with_limits(woff, &Limits::default())
}
/// Restore one sfnt font with explicit resource limits.
pub fn decode_with_limits(woff: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    binary::limit(woff.len(), limits.input)?;
    container::decode(woff, limits)
}
