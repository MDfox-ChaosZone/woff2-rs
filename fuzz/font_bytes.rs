#![no_main]
use libfuzzer_sys::fuzz_target;
use woff2_rs::{EncodeOptions, Limits, decode_with_limits, encode_with_options};

fuzz_target!(|bytes: &[u8]| {
    let limits = Limits {
        input: 128 << 10,
        decoded: 256 << 10,
        encoded: 256 << 10,
        intermediate: 256 << 10,
    };
    if bytes.starts_with(b"wOF2") {
        let _ = decode_with_limits(bytes, &limits);
    } else {
        let options = EncodeOptions { quality: 0, limits };
        let _ = encode_with_options(bytes, &options);
    }
});
