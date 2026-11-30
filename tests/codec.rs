use woff2_rs::{EncodeOptions, Error, Limits, decode, decode_with_limits, encode_with_options};
const TTF: &[u8] = include_bytes!("fixtures/Abel-Regular.ttf");
const OTF: &[u8] = include_bytes!("fixtures/SourceCodePro-Regular.otf");
const GOOGLE: &[u8] = include_bytes!("fixtures/Abel.google.woff2");
fn fast(font: &[u8]) -> Vec<u8> {
    encode_with_options(
        font,
        &EncodeOptions {
            quality: 3,
            ..Default::default()
        },
    )
    .unwrap()
}
#[test]
fn single_fonts_and_reference_decode() {
    for font in [TTF, OTF] {
        let compressed = fast(font);
        assert_eq!(compressed, fast(font));
        let restored = decode(&compressed).unwrap();
        let a = ttf_parser::Face::parse(font, 0).unwrap();
        let b = ttf_parser::Face::parse(&restored, 0).unwrap();
        assert_eq!(b.number_of_glyphs(), a.number_of_glyphs());
        for index in 0..a.number_of_glyphs() {
            let id = ttf_parser::GlyphId(index);
            assert_eq!(a.glyph_hor_advance(id), b.glyph_hor_advance(id));
            assert_eq!(a.glyph_bounding_box(id), b.glyph_bounding_box(id));
        }
    }
    ttf_parser::Face::parse(&decode(GOOGLE).unwrap(), 0).unwrap();
}
#[test]
fn limits_and_header_contract() {
    let custom = |limits| decode_with_limits(GOOGLE, &limits);
    assert_eq!(
        custom(Limits {
            decoded: 32,
            ..Default::default()
        }),
        Err(Error::LimitExceeded)
    );
    assert_eq!(
        custom(Limits {
            intermediate: 32,
            ..Default::default()
        }),
        Err(Error::LimitExceeded)
    );
    assert_eq!(
        custom(Limits {
            input: 1,
            ..Default::default()
        }),
        Err(Error::LimitExceeded)
    );
    let options = EncodeOptions {
        quality: 12,
        ..Default::default()
    };
    assert_eq!(
        encode_with_options(TTF, &options),
        Err(Error::InvalidOptions)
    );
    let options = EncodeOptions {
        limits: Limits {
            encoded: 256,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        encode_with_options(TTF, &options),
        Err(Error::LimitExceeded)
    );
    let mut input = GOOGLE.to_vec();
    input[16..20].fill(255);
    input[14..16].fill(255);
    assert_eq!(decode(&input).unwrap(), decode(GOOGLE).unwrap());
    input[4..8].copy_from_slice(b"ttcf");
    assert_eq!(decode(&input), Err(Error::UnsupportedFormat));
}
#[test]
fn truncated_inputs_and_directory_errors() {
    for end in 0..64 {
        assert!(decode(&GOOGLE[..end]).is_err());
    }
    let mut bad = GOOGLE.to_vec();
    // This directory starts with an explicit four-byte FFTM tag.
    bad[53] = 0x80;
    assert_eq!(decode(&bad), Err(Error::InvalidData));
    let mut bad = GOOGLE.to_vec();
    bad[48] = 0x83;
    assert_eq!(decode(&bad), Err(Error::InvalidData));
}
#[test]
fn bounded_mutation_smoke() {
    let limits = Limits {
        input: 128 << 10,
        intermediate: 128 << 10,
        decoded: 128 << 10,
        encoded: 128 << 10,
    };
    let opts = EncodeOptions { quality: 0, limits };
    let mut state = 0x31d6_4417u32;
    for i in 0..256 {
        let decode_case = i % 2 == 0;
        let mut changed = if decode_case {
            GOOGLE.to_vec()
        } else {
            TTF.to_vec()
        };
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let offset = (state as usize) % changed.len();
        changed[offset] ^= 1 << (i % 8);
        let _ = if decode_case {
            decode_with_limits(&changed, &limits)
        } else {
            encode_with_options(&changed, &opts)
        };
    }
}
