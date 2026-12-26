use super::*;
#[test]
fn brotli_block_boundaries_and_trailing_bytes() {
    for length in [0, 16383, 16384, 16385, 32768] {
        let data = vec![0x41; length];
        let mut compressed = Vec::new();
        let params = BrotliEncoderParams {
            quality: 0,
            ..Default::default()
        };
        brotli::BrotliCompress(&mut data.as_slice(), &mut compressed, &params).unwrap();
        assert_eq!(inflate(&compressed, length).unwrap().len(), length);
        assert!(inflate(&compressed, length + 1).is_err());
        compressed.push(0);
        assert!(inflate(&compressed, length).is_err());
    }
}

#[test]
fn table_stream_fills_across_empty_and_partial_tables() {
    let mut stream = TableStream(VecDeque::from([
        b"".as_slice(),
        b"a",
        b"",
        b"bcdef",
        b"g",
        b"",
    ]));
    let mut buf = [0; 3];
    assert_eq!(stream.read(&mut []).unwrap(), 0);
    for expected in [b"abc".as_slice(), b"def", b"g", b""] {
        let n = stream.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], expected);
    }
}

#[test]
fn transformed_hmtx_limit_uses_rebuilt_size() {
    let options = EncodeOptions {
        quality: 3,
        ..Default::default()
    };
    let mut font = encode(
        include_bytes!("../../tests/fixtures/Abel-Regular.ttf"),
        &options,
    )
    .unwrap();
    let restored = decode(&font, &Limits::default()).unwrap();
    let mut limits = Limits {
        decoded: restored.len(),
        ..Limits::default()
    };
    let mut dir = Reader(&font[48..]);
    for _ in 0..word_at(&font, 12).unwrap() {
        let start = font.len() - dir.0.len();
        let e = read_entry(&mut dir).unwrap();
        if &e.tag == b"hmtx" {
            assert!(e.transformed);
            assert_eq!(font[start], 0x43);
            let mut original = Vec::new();
            put128(&mut original, e.orig).unwrap();
            for delta in [4, -2] {
                let mut changed = Vec::new();
                put128(&mut changed, e.orig.checked_add_signed(delta).unwrap()).unwrap();
                assert_eq!(original.len(), changed.len());
                font[start + 1..start + 1 + changed.len()].copy_from_slice(&changed);
                if delta > 0 {
                    assert_eq!(decode(&font, &limits).unwrap(), restored);
                    limits.decoded -= 1;
                    assert_eq!(decode(&font, &limits), Err(Error::LimitExceeded));
                    limits.decoded += 1;
                } else {
                    assert_eq!(decode(&font, &limits), Err(Error::InvalidData));
                }
            }
            return;
        }
    }
    panic!("missing hmtx");
}
