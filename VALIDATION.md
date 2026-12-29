# Release validation

The release corpus is specified by immutable upstream Git revisions in `qa/corpus.py` and SHA-256 digests in `qa/SHA256SUMS`. Abel, Source Code Pro, Recursive, Source Serif 4 and Noto Sans CJK use the SIL Open Font License. The two small fixtures and their license notices are in `tests/fixtures`. The Google-compressed Abel fixture uses the same license.

## Bundled fixture checks

`cargo test --locked` runs the bundled font checks with a test-only Rust reader and no Cargo development dependencies. It checks character mapping at the short `loca` boundary, compares horizontal metrics and decodes the simple TrueType outlines in the fixtures. It compares the complete CFF table byte for byte, including shared subroutines. The reader is scoped to these fixtures.

The separate `python qa/conformance.py` run also draws all glyphs of the original and restored Abel and Source Code Pro fonts with FontTools and compares their bounds. These checks run before the W3C cases and are separate from the case count.

## Local comparison on 2026-12-26

Compared the release example from `fa721ec` with the table streaming implementation on Windows x64 using Rust 1.101.0, Brotli quality 11 and the same five source files. The two builds produced **byte-identical WOFF2 files for all five fonts**. Decoding the same five Google files also gave byte-identical sfnt results. This is a corpus check, not a promise of binary stability across fonts, targets or Brotli versions.

The Rust suite passed on 1.85.0 and 1.101.0. The release library built for wasm32-unknown-unknown. Python 3.15.3 and FontTools 4.69.1 produced the same 473 passing checks as the baseline (472 W3C cases plus one regression), with 17 collection cases and one browser interaction excluded. Both cross-implementation directions passed. Chromium 161 and Firefox 162 loaded all five fonts and matched the sampled advance widths.

For timing, build each revision with `cargo build --release --locked --example convert` in separate directories. Use `qa/benchmark.py`'s `measure` with each executable, an input path and a distinct output path. Use the corpus originals for encoding and identical Google WOFF2 files for decoding. Warm up each executable once per direction, then alternate execution order. The table reports median wall time and median per-run peak working set over three encodes and nine decodes, including process startup and file I/O. Other builds and checks ran during the measurements. Treat timing differences as local observations.

| Font and operation | Baseline (ms) | Updated (ms) | Baseline (MiB) | Updated (MiB) |
|---|---:|---:|---:|---:|
| NotoSansCJKsc.otf decode | 191.6 | 145.2 | 61.0 | 46.3 |
| NotoSansCJKsc.otf encode | 32236.0 | 38815.4 | 121.9 | 106.3 |
| Recursive.ttf decode | 37.0 | 30.0 | 11.3 | 11.9 |
| Recursive.ttf encode | 3082.6 | 2821.1 | 45.6 | 43.4 |

The largest memory reduction was in the CJK font. Recursive decoding used slightly more memory. The Windows example binary grew from 1,508,864 to 1,580,032 bytes. The older Google comparison below used a different build and test session.

### CJK encoding follow-up

The initial sequential CJK timings above varied substantially. The baseline alone took 31.21, 32.24 and 49.12 seconds. To compare under changing system load, we ran `fa721ec` and `aacba77` concurrently in pairs, alternating launch order. One warm-up pair was discarded. The medians below cover four measured pairs on the same Windows host. CPU time is sampled from each process and excludes time waiting to run. These measurements compare two builds under contention and do not predict standalone throughput.

| Noto Sans CJK SC, quality 11 | Baseline | Updated |
|---|---:|---:|
| Elapsed seconds | 35.172 | 34.264 |
| CPU seconds | 30.820 | 30.484 |
| Peak working set (MiB) | 121.9 | 106.3 |
| WOFF2 bytes | 11,423,140 | 11,423,140 |

[Raw samples](https://github.com/MDfox-ChaosZone/woff2-rs/blob/main/qa/results/cjk-encode.json) include the four measured pairs and separate exploratory runs with other builds active. All baseline and updated outputs matched byte for byte. A smaller Brotli window increased the output by 376,684 bytes. Changing block sizes also changed the encoded bytes without a consistent elapsed-time improvement. The shipping build keeps the original window, default block size and quality.

To repeat the paired check, build each version using the release command above, then run the following from the newer checkout with the Python dependencies installed. Supply the path of the baseline example as the first argument. The script checks every output against the same SHA-256 digest and prints the individual measurements and medians.

```sh
python qa/corpus.py
python qa/compare_encode.py BASELINE_EXE target/release/examples/convert.exe target/corpus/NotoSansCJKsc.otf --runs 4
```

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

Run the following steps from a [repository checkout](https://github.com/MDfox-ChaosZone/woff2-rs). The crate archive includes the Rust tests and their fixtures. The larger corpus and Python scripts are kept in the repository.

1. Run `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo build --locked --release --example convert`.
2. Use Python 3.15 and install the Python dependencies with `python -m pip install -r qa/requirements.txt`. Run `python qa/corpus.py` and `python qa/conformance.py`. The latter builds the W3C authoring-tool, decoder and user-agent suites from pinned generators and records each expectation under `target/conformance/report.json`.
3. Build the original Font Converter CLI with Google WOFF2 at `7b67e12355fe7da148db5c19d4261f0a498a9537` and Brotli at `db24a98aed38a16de78cc05ca15cdd8dc2a0d92d`. Use `cargo build --locked --release -p font-converter-cli` in the application checkout with those submodules initialized.
4. Run `python qa/benchmark.py PATH_TO_GOOGLE_CLI`. It encodes five fonts at quality 11, decodes identical compressed inputs, warms up each implementation and alternates their measured runs. Durations include process startup and file I/O. Peak working set on Windows is collected per child process; other systems sample RSS. The sum of Rust output sizes must be at most 103% of the reference sum.
5. Run `python qa/cross.py PATH_TO_GOOGLE_CLI` to test both cross-implementation directions. The independent checks cover character maps, metrics, outlines, instructions, passthrough tables and sampled variable-font axis positions.
6. Install Playwright with `python -m pip install playwright==1.66.1`, then run `python -m playwright install chromium firefox` and `python qa/browser_fonts.py`. Run the native platform matrix and bounded libFuzzer job with the [CI workflow](https://github.com/MDfox-ChaosZone/woff2-rs/actions/workflows/check.yml).
