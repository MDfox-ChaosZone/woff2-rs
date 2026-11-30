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
