use woff2_rs::{EncodeOptions, Error, Limits, decode, decode_with_limits, encode_with_options};
const TTF: &[u8] = include_bytes!("fixtures/Abel-Regular.ttf");
const OTF: &[u8] = include_bytes!("fixtures/SourceCodePro-Regular.otf");
const GOOGLE: &[u8] = include_bytes!("fixtures/Abel.google.woff2");

#[test]
fn decode_external_short_loca_at_maximum_offset() {
    use ttf_parser::{Face, GlyphId, Tag};

    let restored = decode(include_bytes!("fixtures/short-loca-max.woff2")).unwrap();
    let face = Face::parse(&restored, 0).unwrap();
    let raw = face.raw_face();
    let head = raw.table(Tag::from_bytes(b"head")).unwrap();
    assert_eq!(&head[50..52], &[0, 0], "preserve the declared short format");
    let loca = raw.table(Tag::from_bytes(b"loca")).unwrap();
    let glyf = raw.table(Tag::from_bytes(b"glyf")).unwrap();
    assert_eq!(loca.len(), (usize::from(face.number_of_glyphs()) + 1) * 2);
    assert_eq!(glyf.len(), 131070);

    // Empty .notdef, 5955 squares and three triangles. The last offset
    // reaches the largest address expressible in the short format.
    let mut end = 0usize;
    assert_eq!(loca[..2], [0, 0]);
    for (id, offset) in loca[2..].chunks_exact(2).enumerate() {
        end += match id {
            0 => 0,
            1..=5955 => 22,
            _ => 20,
        };
        assert_eq!(
            usize::from(u16::from_be_bytes([offset[0], offset[1]])) * 2,
            end
        );
    }
    assert_eq!(end, glyf.len());
    assert_eq!(face.glyph_index('B'), Some(GlyphId(5958)));
    let bounds = face.glyph_bounding_box(GlyphId(5958)).unwrap();
    assert_eq!(
        (bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max),
        (0, 0, 64, 64)
    );
}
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

#[test]
fn exact_limits_and_sfnt_checksums() {
    for source in [TTF, OTF] {
        let encoded = fast(source);
        let mut opts = EncodeOptions {
            quality: 3,
            limits: Limits {
                input: source.len(),
                encoded: encoded.len(),
                ..Default::default()
            },
        };
        assert_eq!(encode_with_options(source, &opts).unwrap(), encoded);
        opts.limits.encoded -= 1;
        assert_eq!(
            encode_with_options(source, &opts),
            Err(Error::LimitExceeded)
        );
        let restored = decode(&encoded).unwrap();
        assert_eq!(restored.len() % 4, 0);
        let sum = restored.chunks_exact(4).fold(0u32, |sum, word| {
            sum.wrapping_add(u32::from_be_bytes(word.try_into().unwrap()))
        });
        assert_eq!(sum, 0xb1b0afba);
        let mut limits = Limits {
            input: encoded.len(),
            decoded: restored.len(),
            ..Default::default()
        };
        assert_eq!(decode_with_limits(&encoded, &limits).unwrap(), restored);
        limits.decoded -= 1;
        assert_eq!(
            decode_with_limits(&encoded, &limits),
            Err(Error::LimitExceeded)
        );
    }
}

#[test]
fn public_configuration_and_defaults() {
    // Use exhaustive literals from a downstream crate. Adding a field would
    // break 0.1.x callers even if its value had a sensible default.
    let mib = 1024 * 1024;
    let limits = Limits {
        input: 256 * mib,
        decoded: 128 * mib,
        encoded: 512 * mib,
        intermediate: 256 * mib,
    };
    let options = EncodeOptions {
        quality: 11,
        limits,
    };
    let defaults = EncodeOptions::default();
    assert_eq!(defaults.quality, options.quality);
    assert_eq!(defaults.limits.input, limits.input);
    assert_eq!(defaults.limits.decoded, limits.decoded);
    assert_eq!(defaults.limits.encoded, limits.encoded);
    assert_eq!(defaults.limits.intermediate, limits.intermediate);
    let packed = woff2_rs::encode(TTF).unwrap();
    assert_eq!(packed, encode_with_options(TTF, &options).unwrap());
    assert_eq!(
        decode(&packed).unwrap(),
        decode_with_limits(&packed, &limits).unwrap()
    );
}
