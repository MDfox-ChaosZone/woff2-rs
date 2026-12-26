//! Encode a single TrueType or OpenType font as WOFF2, or decode WOFF2 back to
//! an sfnt font (TTF or OTF). The codec works on byte slices and returns owned
//! bytes. It performs no file or network I/O.
//!
//! # Round trip
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let font = std::fs::read("tests/fixtures/Abel-Regular.ttf")?;
//! let woff2 = woff2_rs::encode(&font)?;
//! let restored = woff2_rs::decode(&woff2)?;
//! assert_eq!(&restored[..4], &font[..4]);
//! # Ok(())
//! # }
//! ```
//!
//! A round trip preserves the font flavor but can change table order, padding,
//! checksums and glyph representation. Encoding drops digital signatures
//! (`DSIG`). Decoding does not return WOFF2 extended metadata or private data.
//! WOFF1 and font collections are unsupported.
//!
//! Use [`encode_with_options`] to trade compression time for size and
//! [`decode_with_limits`] to bound the reconstructed font. [`Limits`] applies
//! to byte streams. Brotli and glyph reconstruction also use working memory.
//! Successful conversion does not validate every OpenType table.
#![forbid(unsafe_code)]
mod binary;
mod container;
mod glyph;
mod metrics;
mod sfnt;

use std::fmt;

/// Inclusive byte limits for a single operation.
///
/// Both directions check [`input`](Self::input) and
/// [`intermediate`](Self::intermediate). Only the output limit for the
/// requested direction applies. These limits do not cap process memory.
/// Start with [`Limits::default()`] and override the fields you need.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Source bytes, for either operation (default 256 MiB).
    pub input: usize,
    /// Output sfnt bytes, including directory and padding (default 128 MiB).
    pub decoded: usize,
    /// Output WOFF2 bytes, including header and padding (default 512 MiB).
    pub encoded: usize,
    /// Uncompressed WOFF2 table stream, after transforms (default 256 MiB).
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

/// Settings for [`encode_with_options`]. Use [`EncodeOptions::default()`] for
/// the same settings as [`encode`].
#[derive(Debug, Clone, Copy)]
pub struct EncodeOptions {
    /// Brotli quality from 0 (fastest) to 11 (default, highest compression effort).
    /// Higher settings generally take more time and may produce smaller files.
    pub quality: u8,
    /// Limits for the source font, intermediate table stream and WOFF2 output.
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

/// Conversion failures. Match variants rather than the text from [`Display`](std::fmt::Display).
///
/// Additional variants may be added. Include a wildcard arm in downstream matches.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The signature or font flavor is unsupported, for example a collection.
    UnsupportedFormat,
    /// The codec encountered truncated, inconsistent or otherwise invalid font data.
    InvalidData,
    /// A byte limit was exceeded or a required size cannot be represented.
    LimitExceeded,
    /// The requested Brotli quality is outside the range 0 through 11.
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

/// Compress one TTF or OTF font into a WOFF2 file at Brotli quality 11.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let otf = std::fs::read("tests/fixtures/SourceCodePro-Regular.otf")?;
/// let compressed = woff2_rs::encode(&otf)?;
/// assert!(compressed.starts_with(b"wOF2"));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns [`Error::UnsupportedFormat`] for an unsupported sfnt flavor,
/// [`Error::InvalidData`] for malformed data detected during encoding, or
/// [`Error::LimitExceeded`] if a size exceeds the default [`Limits`] or format capacity.
pub fn encode(font: &[u8]) -> Result<Vec<u8>> {
    encode_with_options(font, &Default::default())
}
/// Compress a single TTF or OTF font with custom quality and byte limits.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use woff2_rs::{EncodeOptions, encode_with_options};
///
/// let ttf = std::fs::read("tests/fixtures/Abel-Regular.ttf")?;
/// let options = EncodeOptions { quality: 5, ..Default::default() };
/// let compressed = encode_with_options(&ttf, &options)?;
/// assert!(compressed.starts_with(b"wOF2"));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns the same error categories as [`encode`] with the supplied limits.
/// A quality above 11 returns [`Error::InvalidOptions`]. The input size is
/// checked before the quality setting.
pub fn encode_with_options(font: &[u8], options: &EncodeOptions) -> Result<Vec<u8>> {
    binary::limit(font.len(), options.limits.input)?;
    if options.quality > 11 {
        return Err(Error::InvalidOptions);
    }
    container::encode(font, options)
}
/// Restore a single WOFF2 file to TTF or OTF bytes using the default [`Limits`].
///
/// The WOFF2 header determines the output flavor. The codec regenerates
/// checksums and may change the binary layout of the original font.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let woff2 = std::fs::read("tests/fixtures/Abel.google.woff2")?;
/// let font = woff2_rs::decode(&woff2)?;
/// assert_eq!(&font[..4], &[0, 1, 0, 0]); // TrueType
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns [`Error::UnsupportedFormat`] for an unsupported signature or flavor,
/// [`Error::InvalidData`] for malformed data detected during decoding, or
/// [`Error::LimitExceeded`] if a size exceeds the default limits or format capacity.
pub fn decode(woff: &[u8]) -> Result<Vec<u8>> {
    decode_with_limits(woff, &Limits::default())
}
/// Restore a single WOFF2 file with explicit input, intermediate and output limits.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use woff2_rs::{Limits, decode_with_limits};
///
/// let woff2 = std::fs::read("tests/fixtures/Abel.google.woff2")?;
/// let limits = Limits { decoded: 8 * 1024 * 1024, ..Default::default() };
/// let font = decode_with_limits(&woff2, &limits)?;
/// assert!(font.len() <= limits.decoded);
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns the same error categories as [`decode`]. [`Error::LimitExceeded`]
/// uses the supplied limits, including the directory and padding of the output font.
pub fn decode_with_limits(woff: &[u8], limits: &Limits) -> Result<Vec<u8>> {
    binary::limit(woff.len(), limits.input)?;
    container::decode(woff, limits)
}
