# Release validation

The release corpus is specified by immutable upstream Git revisions in `qa/corpus.py` and SHA-256 digests in `qa/SHA256SUMS`. Abel, Source Code Pro, Recursive, Source Serif 4 and Noto Sans CJK use the SIL Open Font License. The two small fixtures and their license notices are in `tests/fixtures`. The Google-compressed Abel fixture uses the same license.

## Candidate results on 2026-11-30

On an AMD Ryzen 7 7700 running Windows, the five quality-11 outputs totaled **12,657,052 bytes** for Rust and **12,656,428 bytes** for Google. The aggregate ratio was **100.0049%** against a 103% release threshold. The size and process timings below were measured on codec revision `34e4450`. Later decoder boundary handling was tested with the same corpus. See the [raw repetitions and peak process memory](https://github.com/MDfox-ChaosZone/woff2-rs/blob/main/qa/results/windows-benchmark.json).

| Font | Rust bytes | Google bytes | Rust encode (s) | Google encode (s) | Rust decode (s) | Google decode (s) |
|---|---:|---:|---:|---:|---:|---:|
| Abel.ttf | 11,444 | 11,632 | 0.045 | 0.049 | 0.010 | 0.012 |
| SourceCodePro.otf | 76,060 | 76,040 | 0.173 | 0.319 | 0.009 | 0.012 |
| Recursive.ttf | 719,440 | 718,680 | 2.473 | 4.184 | 0.026 | 0.022 |
| SourceSerif.otf | 426,968 | 426,728 | 1.441 | 1.871 | 0.016 | 0.017 |
| NotoSansCJKsc.otf | 11,423,140 | 11,423,348 | 21.543 | 36.883 | 0.140 | 0.117 |

Peak working set on the Chinese font was 122.0 MiB (Rust) and 129.2 MiB (Google) for encoding, and 61.1 MiB and 52.1 MiB for decoding. These figures include the file-oriented harness. Other build and test processes ran on this machine during the benchmark. The five-run medians are local measurements.

Both cross-implementation directions passed for all five fonts. Chromium 159 and Firefox 159 loaded each encoded font using CSS, selected a character in its cmap, and matched the browser advance measured using the source font, including 中 for Noto Sans CJK SC. Both browsers also completed the Font Converter GUI file selection, Worker encode/decode, download, and font load checks. The Windows GPUI application converted Abel in both directions using its normal window; the CLI and workspace test suite passed.

The W3C suite passed 14 authoring-tool cases, 161 decoder cases, and 297 user-agent font data cases. The report lists 17 collection cases and one browser-installation behavior separately. For the alternate 255UInt16 case, the published WPT file passed. Regenerating it with FontTools 4.68.0 produces surplus hmtx bytes, which both FontTools and this decoder reject; the generated variant is an additional negative regression. See [per-case outcomes](https://github.com/MDfox-ChaosZone/woff2-rs/blob/main/qa/results/conformance.json) and the [upstream pinned fixture](https://github.com/web-platform-tests/wpt/blob/aa0e935e5389b71bea747de185b88f5a99c6d838/css/WOFF2/support/datatypes-alt-255uint16-001.woff2).

## Reproduce

1. Run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo build --locked --release --example convert`.
2. Install the Python dependencies in `qa/requirements.txt`. Run `python qa/corpus.py` and `python qa/conformance.py`. The latter builds the W3C authoring-tool, decoder and user-agent suites from pinned generators and records each expectation under `target/conformance/report.json`.
3. Build the original Font Converter CLI with Google WOFF2 at `7b67e12355fe7da148db5c19d4261f0a498a9537` and Brotli at `db24a98aed38a16de78cc05ca15cdd8dc2a0d92d`. Use `cargo build --locked --release -p font-converter-cli` in the application checkout with those submodules initialized.
4. Run `python qa/benchmark.py PATH_TO_GOOGLE_CLI`. It encodes five fonts at quality 11, decodes identical compressed inputs, warms up each implementation and alternates their measured runs. Durations include process startup and file I/O. Peak working set on Windows is collected per child process; other systems sample RSS. The sum of Rust output sizes must be at most 103% of the reference sum.
5. Run `python qa/cross.py PATH_TO_GOOGLE_CLI` to test both cross-implementation directions. The independent checks cover character maps, metrics, outlines, instructions, passthrough tables and sampled variable-font axis positions.


6. Install Playwright for Python, then run `python -m playwright install chromium firefox` and `python qa/browser_fonts.py`. Run the native platform matrix and bounded libFuzzer job with the [CI workflow](https://github.com/MDfox-ChaosZone/woff2-rs/actions/workflows/check.yml).
