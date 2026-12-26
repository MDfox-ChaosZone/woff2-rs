"""Measure both release programs in separate child processes on the frozen corpus.

Reference executable: Font Converter CLI built with its pinned Google submodules.
Includes file I/O and process startup. Compare decoders on identical Google WOFF2.
"""

import argparse
import json
import platform
import statistics
import subprocess
import sys
import time
from pathlib import Path

import psutil
from corpus import DATA, FONTS, ROOT, fetch


def measure(args, *, include_cpu=False):
    started = time.perf_counter()
    with psutil.Popen(
        [str(a) for a in args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE
    ) as proc:
        peak = 0
        cpu_seconds = 0.0
        while proc.poll() is None:
            try:
                if include_cpu:
                    cpu = proc.cpu_times()
                    cpu_seconds = cpu.user + cpu.system
                info = proc.memory_info()
                peak = max(peak, getattr(info, "peak_wset", info.rss))
            except psutil.NoSuchProcess:
                pass
            time.sleep(0.002)
        if proc.returncode:
            raise RuntimeError(proc.stderr.read().decode(errors="replace"))
    elapsed = time.perf_counter() - started
    if include_cpu:
        return {"seconds": elapsed, "cpu_seconds": cpu_seconds, "peak_bytes": peak}
    return [elapsed, peak]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("google", type=Path)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    fetch()
    binary = (
        ROOT
        / "target/release/examples"
        / ("convert.exe" if sys.platform == "win32" else "convert")
    )
    out = ROOT / "target/benchmark"
    out.mkdir(exist_ok=True)
    report = {
        "platform": platform.platform(),
        "cpu": platform.processor(),
        "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
        "quality": 11,
        "runs": args.runs,
        "google_woff2": "7b67e12355fe7da148db5c19d4261f0a498a9537",
        "google_brotli": "db24a98aed38a16de78cc05ca15cdd8dc2a0d92d",
        "samples": {},
    }
    for name in FONTS:
        source = DATA / name
        row = {}
        for direction in ("encode", "decode"):
            inp = (
                source
                if direction == "encode"
                else (out / "google-encode" / source.with_suffix(".woff2").name)
            )
            commands = {}
            for impl in ("google", "rust"):
                folder = out / (impl + "-" + direction)
                folder.mkdir(exist_ok=True)
                dst = folder / (
                    source.with_suffix(".woff2").name
                    if direction == "encode"
                    else source.name
                )
                command = (
                    [
                        args.google,
                        "--jobs",
                        "1",
                        "--existing",
                        "overwrite",
                        "-o",
                        folder,
                        inp,
                    ]
                    if impl == "google"
                    else [binary, inp, dst]
                )
                measure(command)
                commands[impl] = command
                if direction == "encode":
                    row[impl + "_bytes"] = dst.stat().st_size
            timings = {key: [] for key in commands}
            for i in range(args.runs):
                for impl in ("rust", "google") if i % 2 else ("google", "rust"):
                    timings[impl].append(measure(commands[impl]))
            for impl, values in timings.items():
                row[impl + "_" + direction] = {
                    "median_seconds": statistics.median(x[0] for x in values),
                    "peak_bytes": max(x[1] for x in values),
                    "runs": values,
                }
        report["samples"][name] = row
        (out / "report.json").write_text(json.dumps(report, indent=2))
        print(name, row["rust_bytes"], row["google_bytes"], flush=True)
    total = lambda impl: sum(row[impl + "_bytes"] for row in report["samples"].values())
    report["size_ratio"] = total("rust") / total("google")
    (out / "report.json").write_text(json.dumps(report, indent=2))
    if report["size_ratio"] > 1.03:
        raise SystemExit("size gate exceeded")


if __name__ == "__main__":
    main()
